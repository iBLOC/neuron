use std::io::Cursor;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioFormat {
    Wav,
    Mp3,
    Flac,
    OggVorbis,
    Unknown,
}

impl AudioFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::Flac => "flac",
            Self::OggVorbis => "ogg",
            Self::Unknown => "unknown",
        }
    }
}

pub fn detect_format(data: &[u8]) -> AudioFormat {
    if data.is_empty() {
        return AudioFormat::Unknown;
    }

    // Formats with 4-byte magic sequences
    if data.len() >= 4 {
        if &data[0..4] == b"RIFF" && data.len() >= 12 && &data[8..12] == b"WAVE" {
            return AudioFormat::Wav;
        }
        if &data[0..4] == b"fLaC" {
            return AudioFormat::Flac;
        }
        if &data[0..4] == b"OggS" {
            return AudioFormat::OggVorbis;
        }
    }

    // MP3: ID3v2 tag header (3 bytes) or sync word (2 bytes)
    if data.len() >= 3 && &data[0..3] == b"ID3" {
        return AudioFormat::Mp3;
    }
    if data.len() >= 2 {
        let sync = u16::from_be_bytes([data[0], data[1]]);
        if sync == 0xFFFB || sync == 0xFFFA || sync == 0xFFF3 || sync == 0xFFF2 {
            return AudioFormat::Mp3;
        }
    }

    AudioFormat::Unknown
}

/// ⚠️⚠️ **ASR 音频塔的目标采样率** —— Qwen3-ASR（以及 Whisper／SenseVoice
/// 那一族）都吃 **16 kHz 单声道** ⇒ ⇒ 那是这一族唯一的输出格式。
pub const TARGET_SAMPLE_RATE: u32 = 16000;

/// 最大公约数（rubato 的块大小规则要用它）。
fn gcd_u32(a: u32, b: u32) -> u32 {
    let (mut a, mut b) = (a, b);
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a.max(1)
}

/// ⚠️⚠️ **高质量重采样**（rubato 的 FFT 同步重采样器，带抗混叠滤波）。
///
/// ⚠️⚠️ **这里曾经有一个「静默错值」的缺陷（2026-12-07 实测）** ——
///
/// rubato 3.0 的签名是
/// `new(sample_rate_input, sample_rate_output, chunk_size, sub_chunks,
/// nbr_channels, fixed)` ⇒ ⇒ 旧写法把 **目标采样率递进了输入位、把源采样率
/// 递进了输出位**（⇒ ⇒ 方向反了：44.1 kHz 进去被当成 16 kHz 进来、16 kHz 出
/// ⇒ ⇒ 实际做的是**上采样**）**并且**把 `nbr_channels` 递成了 **2**
/// （⇒ ⇒ 声明两个声道、却喂单声道）⇒ ⇒ 结果是「音频被拉长 2.76 倍」
/// ⇒ ⇒ 转写**长得像成功、内容却全错**。
///
/// ⚠️ **还有第二道坑**：rubato 的 FFT 块大小由
/// `ceil(chunk_size / (from/gcd))` 推出来 ⇒ ⇒ 若 `chunk_size` 不是
/// 「输入最小块」的整数倍，`fft_size_in` 会大于 `chunk_size` ⇒ ⇒ 输出块
/// 被算成 **0** ⇒ ⇒ **整段音频被丢掉**（不是「差一点点」）。
/// ⇒ ⇒ 这里把 `chunk_size` 主动凑成「输入最小块」的整数倍。
pub fn rubato_resample(samples: &[f32], from_hz: u32, to_hz: u32) -> Result<Vec<f32>, String> {
    use rubato::audioadapter_buffers::direct::InterleavedSlice;
    use rubato::{Fft, FixedSync, Resampler};

    if from_hz == to_hz {
        return Ok(samples.to_vec());
    }
    if samples.is_empty() || from_hz == 0 || to_hz == 0 {
        return Ok(vec![]);
    }

    // ⚠️ 单声道（这一族只吃单声道）⇒ ⇒ 声明与喂法必须一致。
    let nbr_channels = 1usize;

    // ⚠️ chunk_size 必须是「输入最小块」的整数倍（见上面那道坑）。
    let gcd = gcd_u32(from_hz, to_hz);
    let min_chunk_in = (from_hz / gcd).max(1) as usize;
    let chunk_size: usize = min_chunk_in * (1024 / min_chunk_in).max(1);

    let mut resampler = Fft::<f32>::new(
        from_hz as usize, // ⚠️ **源**采样率（输入位）
        to_hz as usize,   // ⚠️ **目标**采样率（输出位）
        chunk_size,
        1,                // sub_chunks
        nbr_channels,     // nbr_channels（**必须与喂进去的一致**）
        FixedSync::Input,
    )
    .map_err(|e| format!("rubato Fft::new: {e}"))?;

    let nbr_input_frames = samples.len();
    let input_adapter = InterleavedSlice::new(samples, nbr_channels, nbr_input_frames)
        .map_err(|e| format!("rubato input adapter: {e}"))?;

    let output_len = resampler.process_all_needed_output_len(nbr_input_frames);
    let mut output_buf = vec![0.0f32; output_len * nbr_channels];
    let mut output_adapter = InterleavedSlice::new_mut(&mut output_buf, nbr_channels, output_len)
        .map_err(|e| format!("rubato output adapter: {e}"))?;

    let (_frames_read, frames_written) = resampler
        .process_all_into_buffer(&input_adapter, &mut output_adapter, nbr_input_frames, None)
        .map_err(|e| format!("rubato process_all: {e}"))?;

    output_buf.truncate(frames_written * nbr_channels);
    Ok(output_buf)
}

/// ⚠️⚠️ **解成 16 kHz 单声道 f32** —— 所有格式（WAV／MP3／FLAC／OGG）**同
/// 一条通路**。
///
/// # 契约（**只有这一个出处**）
///
/// 返回 **(16 kHz 单声道 f32 样本, 16000)** —— 那个 `u32` **永远是 16000**，
/// **不是源采样率**。
///
/// ⚠️⚠️ **这里曾经有一个「静默错值」的缺陷（2026-12-07 实测）**：WAV 分支
/// 以前走一份**手写**的 WAV 解码器，它把样本重采样到 16 kHz 却把**源采样率**
/// 一起返回 ⇒ ⇒ 调用方拿那个采样率去写 WAV 头 ⇒ ⇒ 44.1 kHz 的音频被标成
/// 44.1 kHz、却装着 16 kHz 的样本 ⇒ ⇒ 播放快 2.76 倍 ⇒ ⇒ 转写**长得像成功
/// 但内容全错**。
///
/// ⇒ ⇒ 现在 WAV 也走 symphonia ⇒ ⇒ 「解码 → 降混 → 重采样 → 返回 16000」
/// **只有一条实现** ⇒ ⇒ 契约不可能再被某一个分支单独破掉。
pub fn decode_to_pcm16k_mono(data: &[u8]) -> Result<(Vec<f32>, u32), String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let format = detect_format(data);
    let extension = match format {
        AudioFormat::Wav => "wav",
        AudioFormat::Mp3 => "mp3",
        AudioFormat::Flac => "flac",
        AudioFormat::OggVorbis => "ogg",
        AudioFormat::Unknown => return Err("unknown audio format".to_string()),
    };

    // Ownership transfer: symphonia's MediaSourceStream requires 'static data
    let cursor = Cursor::new(data.to_vec());
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());

    let mut hint = Hint::new();
    hint.with_extension(extension);

    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();
    let decoder_opts = DecoderOptions::default();

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &format_opts, &metadata_opts)
        .map_err(|e| format!("symphonia probe: {}", e))?;

    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or("no audio track found")?;

    let track_id = track.id;
    let codec_params = track.codec_params.clone();

    let sample_rate = codec_params.sample_rate.unwrap_or(TARGET_SAMPLE_RATE);
    let channels = codec_params.channels.map(|c| c.count()).unwrap_or(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &decoder_opts)
        .map_err(|e| format!("symphonia decoder: {}", e))?;

    let mut all_samples: Vec<f32> = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(_) => continue,
        };

        let spec = *decoded.spec();
        let duration = decoded.capacity() as u64;

        let mut sample_buf = SampleBuffer::<f32>::new(duration, spec);
        sample_buf.copy_interleaved_ref(decoded);

        let samples = sample_buf.samples();
        if channels > 1 {
            // ⚠️ 多声道一律**降混**（不是只对立体声特判）⇒ ⇒ 任何声道数都得到
            // 一条单声道轨。
            for frame in samples.chunks(channels) {
                let sum: f32 = frame.iter().sum();
                all_samples.push(sum / channels as f32);
            }
        } else {
            all_samples.extend_from_slice(samples);
        }
    }

    if all_samples.is_empty() {
        return Err("decoded zero audio samples".to_string());
    }

    let mono_16k = if sample_rate != TARGET_SAMPLE_RATE {
        rubato_resample(&all_samples, sample_rate, TARGET_SAMPLE_RATE)?
    } else {
        all_samples
    };

    // ⚠️⚠️ **契约**：那个采样率**永远是 16 kHz** —— 不是源采样率。
    Ok((mono_16k, TARGET_SAMPLE_RATE))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 合成一段**单声道 PCM16 WAV**（纯 Rust，零外部依赖）。
    fn synth_wav(sample_rate: u32, secs: f32, freq: f32) -> Vec<u8> {
        let n = (sample_rate as f32 * secs).round() as usize;
        let mut pcm: Vec<i16> = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / sample_rate as f32;
            let v = 0.5 * (2.0 * std::f32::consts::PI * freq * t).sin() * 32767.0;
            pcm.push(v as i16);
        }
        let data_len = pcm.len() * 2;
        let mut out: Vec<u8> = Vec::with_capacity(44 + data_len);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36u32 + data_len as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // 单声道
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        for s in pcm {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    /// 数**正过零**次数 ⇒ ⇒ 频率 ≈ 过零数 / 时长。
    ///
    /// ⚠️ **一个周期只有一次「正过零」**（负过零是另一次）⇒ ⇒ 频率 ＝
    /// 正过零次数 / 时长（**不除以 2**）。
    fn positive_crossings(samples: &[f32]) -> usize {
        let mut count = 0usize;
        let mut prev = samples[0];
        for s in &samples[1..] {
            if prev < 0.0 && *s >= 0.0 {
                count += 1;
            }
            prev = *s;
        }
        count
    }

    #[test]
    fn test_detect_format_wav() {
        let data = b"RIFF\x00\x00\x00\x00WAVE".to_vec();
        assert_eq!(detect_format(&data), AudioFormat::Wav);
    }

    #[test]
    fn test_detect_format_flac() {
        let data = b"fLaC".to_vec();
        assert_eq!(detect_format(&data), AudioFormat::Flac);
    }

    #[test]
    fn test_detect_format_ogg() {
        let data = b"OggS".to_vec();
        assert_eq!(detect_format(&data), AudioFormat::OggVorbis);
    }

    #[test]
    fn test_detect_format_mp3_id3() {
        let data = b"ID3".to_vec();
        assert_eq!(detect_format(&data), AudioFormat::Mp3);
    }

    #[test]
    fn test_detect_format_mp3_sync() {
        let data = vec![0xFF, 0xFB, 0x90];
        assert_eq!(detect_format(&data), AudioFormat::Mp3);
    }

    #[test]
    fn test_detect_format_unknown() {
        let data = b"hello world".to_vec();
        assert_eq!(detect_format(&data), AudioFormat::Unknown);
    }

    /// ⚠️⚠️ **承重那一格①**：重采样**不许改变时长**。
    ///
    /// ⚠️ 旧实现（rubato 参数位传反）把 44.1 kHz 变成 **2.76 倍长** ⇒ ⇒
    /// 这一格当场红。
    #[test]
    fn resampling_keeps_the_duration() {
        let input: Vec<f32> = (0..44100)
            .map(|i| (2.0 * std::f32::consts::PI * 100.0 * i as f32 / 44100.0).sin())
            .collect();
        let out = rubato_resample(&input, 44100, 16000).expect("resample");
        let expected = (input.len() as f64 * 16000.0 / 44100.0).round() as usize;
        assert!(
            out.len().abs_diff(expected) <= 64,
            "44.1k -> 16k must keep the duration: got {} samples, expected ~{}",
            out.len(),
            expected
        );
    }

    /// ⚠️⚠️ **承重那一格②**：重采样**不许拉伸音频**（拉伸 ⇒ ⇒ 音调变低）。
    ///
    /// ⚠️ 旧实现做的是 16 → 44.1 的**上采样** ⇒ ⇒ 100 Hz 变成 36 Hz ⇒ ⇒
    /// 这一格当场红。
    #[test]
    fn resampling_keeps_the_pitch() {
        let freq = 100.0f32;
        let input: Vec<f32> = (0..44100)
            .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / 44100.0).sin())
            .collect();
        let out = rubato_resample(&input, 44100, 16000).expect("resample");
        // 只数中间 80%（避开首尾的滤波边缘）。
        let skip = out.len() / 10;
        let end = out.len() - skip;
        let secs = (end - skip) as f32 / 16000.0;
        let measured = positive_crossings(&out[skip..end]) as f32 / secs;
        assert!(
            (measured - freq).abs() <= 2.0,
            "resampling must not stretch the audio: expected ~{freq} Hz, measured {measured} Hz"
        );
    }

    /// ⚠️⚠️ **承重那一格③**：**任何**输入采样率 ⇒ ⇒ 报出来的**永远是 16 kHz**。
    #[test]
    fn the_decoder_always_reports_16k_whatever_the_input_rate() {
        for rate in [8000u32, 22050, 44100, 48000] {
            let wav = synth_wav(rate, 1.0, 220.0);
            let (samples, reported) = decode_to_pcm16k_mono(&wav)
                .unwrap_or_else(|e| panic!("decode {rate} Hz wav: {e}"));
            assert_eq!(
                reported, TARGET_SAMPLE_RATE,
                "{rate} Hz input must still report 16 kHz"
            );
            let expected = (16000.0 * (1.0 - 0.02)) as usize;
            assert!(
                samples.len().abs_diff(expected) <= 320,
                "{rate} Hz input must decode to ~1 s of 16 kHz audio, got {} samples",
                samples.len()
            );
        }
    }

    /// ⚠️⚠️ **承重那一格④**：非 16 kHz 的 WAV 解完之后 ⇒ ⇒ **必须能过
    /// 16 kHz 那道门**（neuron 里那个严格的 `asr::wav::decode_wav`）。
    ///
    /// ⚠️ 旧实现把源采样率写进 WAV 头 ⇒ ⇒ 这一门**当场红**（它只收 16 kHz）。
    #[test]
    fn a_resampled_wav_passes_the_strict_16k_gate() {
        let wav = synth_wav(44100, 1.0, 220.0);
        let (samples, rate) = decode_to_pcm16k_mono(&wav).expect("decode");
        assert_eq!(rate, 16000);

        // 用 llamacpp 那条腿同款的封装重编码（44 字节头 ＋ PCM16 单声道）。
        let data_len = samples.len() * 2;
        let mut out: Vec<u8> = Vec::with_capacity(44 + data_len);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36u32 + data_len as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        for s in samples {
            let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            out.extend_from_slice(&v.to_le_bytes());
        }

        let (back, back_rate) = crate::asr::wav::decode_wav(&out)
            .expect("the strict 16 kHz gate must accept the resampled wav");
        assert_eq!(back_rate, 16000);
        assert_eq!(back.len(), out.len() / 2 - 22);
    }
}
