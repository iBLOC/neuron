use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::mpsc::UnboundedSender;

/// ⚠️ **取消旗**（一次 pull 一面）—— `Puller::cancel` 把它竖起来，
/// 下载循环（`fetch_file_resumable` 的分块处 ＋ 源的文件间隙）看着它
/// 停手。此前 `cancel` 只改了任务状态、**没人读** ⇒ 后台把整个仓
/// 拉完才罢休 ⇒ 取消是装样子的（真机读数：取消后模型「下载完成」）。
///
/// `Clone` ＝ 同一面旗发到整条链（trait 参数用**拥有值**，免去
/// `async_trait` 的生命周期牵扯）。
#[derive(Debug, Clone, Default)]
pub struct DownloadCtl(Arc<AtomicBool>);

impl DownloadCtl {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    /// 竖旗（幂等）。
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// 旗竖起来了吗。
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone)]
pub struct ParsedReference {
    pub model_id: String,
    pub revision: Option<String>,
}

/// ⚠️ **下载到了哪一步**（2026-12-17「进度语义要跨端一致」那一刀）——
///
/// ⚠️ **为什么要有这一格** —— 「校验中」这个状态**判不出来**就没法给客户端
/// 一个统一的状态机 ⇒ ⇒ 而校验**确实占时间**（1.5 GB 的 sha256 ≈ 几秒）
/// ⇒ ⇒ 不报这一格 ⇒ ⇒ 客户端只能看到「下载中 → 突然就完成了」⇒ ⇒
/// ⇒ 进度条会在末尾**卡住不动**（像死了）⇒ ⇒ ⇒ 这一格把「正在校验」说清楚。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadPhase {
    /// 正在拉字节。
    Downloading,
    /// 字节已收齐，正在做 sha256 校验（**校验不过 ⇒ ⇒ 坏字节不许落盘**）。
    Verifying,
}

#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub current_file: String,
    /// 这一份文件的 sha256（源给了才有 ⇒ ⇒ 「下完但没校验」要能说清）。
    pub file_sha256: Option<String>,
    /// 这一拍在**下载**还是在**校验**（见 [DownloadPhase]）。
    pub phase: DownloadPhase,
}

#[async_trait]
pub trait Source: Send + Sync {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    /// Optional base URL / endpoint of the source. Used by the
    /// `Catalog` to surface the resolved endpoint on `/v1/models`
    /// entries, and by `HuggingFaceSource` to redirect downloads
    /// to a mirror via the `HF_ENDPOINT` env var. Sources that
    /// don't have a configurable endpoint return `None`.
    fn base_url(&self) -> Option<&str> {
        None
    }
    fn parse_reference(&self, reference: &str) -> Result<ParsedReference, String>;
    /// ⚠️ `cancel` 是**取消旗**（见 [`DownloadCtl`]）—— 分块循环看着它停手。
    async fn download(
        &self,
        reference: &ParsedReference,
        dest_dir: &Path,
        progress_tx: UnboundedSender<DownloadProgress>,
        cancel: DownloadCtl,
    ) -> Result<(), String>;

    /// ⚠️ **这个源能不能服务这个仓**（探针）—— 2026-12-17「源选择 ＋ 回退」。
    ///
    /// ⚠️ **默认实现＝「能」** ⇒ ⇒ 替身源（测试里的）**一行不用改** ⇒ ⇒
    /// ⇒ 回退只发生在**真的探到不可达**的源上 ⇒ ⇒ 不会把「不知道」误当成
    /// 「不可达」（把「不知道」当「不可达」＝把「换个源试试」变成「全都换」）。
    async fn probe(&self, _reference: &ParsedReference) -> Result<(), String> {
        Ok(())
    }

    /// ⚠️ **这个源上这一枚仓的落盘清单**（含每个文件的 sha256）——
    /// 2026-12-17「源选择：逐条带各自的 sha256」那一刀。
    ///
    /// ⚠️ **摘要住在源那边**（魔搭的 Sha256／HF 的 lfs.oid）⇒ ⇒ ⇒ 不触网就
    /// ⇒ ⇒ 拿不到 ⇒ ⇒ ⇒ 所以这一面是**活的**（要触网）⇒ ⇒ ⇒ 而静态目录
    /// ⇒ ⇒ ⇒ 里**不该**抄一份会过期的摘要。
    ///
    /// ⚠️ **默认实现＝「列不出来」** ⇒ ⇒ 替身源（测试里的）**一行不用改**。
    async fn plan_preview(
        &self,
        _reference: &ParsedReference,
        _preferred_weights: &[&str],
    ) -> Result<super::plan::DownloadPlan, String> {
        Err("this source cannot list its files".to_string())
    }

    /// 拉**这个引擎要的那套权重**（默认实现 = 全拉；真正的源覆写它）。
    ///
    /// ⚠️ **为什么要有这一格**（2026-11-26 真机读数，MIX4 arm64）：设备上
    /// 真跑一次 `hf-mirror:openai/whisper-tiny` ⇒ ⇒ 它**正在下**
    /// `flax_model.msgpack`（85 MB）⇒ ⇒ **candle 根本用不了** ⇒ ⇒ 同一
    /// 个仓里的另外两套（`pytorch_model.bin` 151 MB／`tf_model.h5`
    /// 290 MB）也一样 ⇒ ⇒ ≈ 680 MB 里**只有 151 MB 是要的**。
    ///
    /// ⚠️ **默认实现是「全拉」** ⇒ ⇒ 别的源（与测试里的替身）**一行不用
    /// 改** ⇒ ⇒ 行为不突变 ⇒ ⇒ 覆写是**逐个源自愿**的。
    async fn download_filtered(
        &self,
        reference: &ParsedReference,
        dest_dir: &Path,
        progress_tx: UnboundedSender<DownloadProgress>,
        preferred_weights: &[&str],
        cancel: DownloadCtl,
    ) -> Result<(), String> {
        let _ = preferred_weights;
        self.download(reference, dest_dir, progress_tx, cancel).await
    }
}

/// 引擎**要哪套权重格式**（拉的时候只留那套）。
///
/// ⚠️ **口径**：这是**引擎族**的粗口径 ⇒ ⇒ 真正的判定仍由装载面说了算
/// （装不上 ⇒ ⇒ 报「装不下」那一句真话）⇒ ⇒ 这里只管**别把三套格式
/// 都拖下来**。
pub fn preferred_weight_extensions(
    engine: crate::models::registry::EngineType,
) -> &'static [&'static str] {
    use crate::models::registry::EngineType;
    match engine {
        EngineType::Llm
        | EngineType::Tts
        | EngineType::Embedding
        | EngineType::Rerank
        | EngineType::Vision
        | EngineType::ImageGen
        // ⚠️ 音乐那一族也是 safetensors（ACE-Step 官方仓就是分组件 safetensors）
        | EngineType::Music => &["safetensors"],
        // ⚠️ ASR 有**三族**：candle 那族吃 safetensors、sherpa/tract 那族吃
        // onnx、**llamacpp 那族吃 gguf**（Qwen3-ASR 成对 GGUF）⇒ ⇒ 三个都
        // 留着（真仓里只有其中一套）。
        EngineType::Asr => &["safetensors", "onnx", "gguf"],
        EngineType::Ocr => &["onnx"],
        // ⚠️ **VAD 那一族吃 onnx**（Silero VAD 的图就是 `silero_vad.onnx`）
        // ⇒ ⇒ 扩展名口径对它成立（白名单另见 `required_files_for_model`）。
        EngineType::Vad => &["onnx"],
        // ⚠️ **KWS 那一族吃 onnx**（zipformer 的 encoder/decoder/joiner 三件）
        // ⇒ ⇒ 白名单另见 `required_files_for_model`（那一族还要 tokens.txt
        // ＋ keywords.txt ⇒ ⇒ **清单优先于扩展名口径**）。
        EngineType::Kws => &["onnx"],
        EngineType::Decision => &[],
    }
}

/// ⚠️⚠️ **同一个仓里往往同时躺着多套权重格式** —— `openai/whisper-tiny`
/// 那一档同时有 `model.safetensors`（151 MB）／`pytorch_model.bin`
/// （151 MB）／`tf_model.h5`（290 MB）／`flax_model.msgpack`（85 MB）
/// ⇒ ⇒ **全拉下来 ≈ 680 MB**，而 candle **只吃 safetensors**
/// ⇒ ⇒ **4.5 倍的带宽**（真机读数：设备上真的在拖那个 85 MB 的 msgpack）。
///
/// ⚠️ **口径**（三句话，每句都有一格判据）：
///   ❶ 仓里**有**引擎要的那套 ⇒ ⇒ **只留那套**，把**同权重的替代格式**
///      剔掉（`pytorch_model*`／`tf_model*`／`flax_model*`）
///      ⇒ ⇒ **别的 `.bin`／`.pth` 不误伤**（例：`audiovae.pth` 是
///      TTS 那条腿自己要用的）；
///   ❷ 仓里**没有**那套 ⇒ ⇒ **全留**（不许把仓拉成空目录 ⇒ ⇒ 那比多下
///      几倍更糟：用户看到「下载完成」却什么也没有）；
///   ❸ `preferred` 为空 ⇒ ⇒ **全留**（这一族没有偏好 ⇒ ⇒ 不猜）。
pub fn filter_weight_files(paths: &[String], preferred: &[&str]) -> Vec<String> {
    if preferred.is_empty() {
        return paths.to_vec();
    }
    let has_preferred = paths.iter().any(|p| {
        let ext = Path::new(p)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        preferred.iter().any(|w| *w == ext)
    });
    if !has_preferred {
        return paths.to_vec();
    }
    paths
        .iter()
        .filter(|p| !is_alternate_weight_file(p))
        .cloned()
        .collect()
}

/// 那几份**同权重的替代格式**（HF 老仓三件套）—— **只认这几个文件名**。
///
/// ⚠️ **为什么按文件名而不按扩展名**：TTS 那条腿的 `audiovae.pth`、
/// 某些仓的 `model.bin` 都是**自己要用的** ⇒ ⇒ 按扩展名一刀切会误伤
/// ⇒ ⇒ 误伤的后果是「引擎注册上了、权重找不到」⇒ ⇒ 只剔**那几份**
/// **同权重替代品**。
fn is_alternate_weight_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    const ALT_EXTS: &[&str] = &["bin", "h5", "msgpack", "ot", "pb"];
    if !ALT_EXTS.contains(&ext.as_str()) {
        return false;
    }
    const ALT_STEMS: &[&str] = &["pytorch_model", "tf_model", "flax_model"];
    let stem = name.split('.').next().unwrap_or(name);
    ALT_STEMS.iter().any(|s| stem.starts_with(s))
}

/// ⚠️⚠️ **按模型声明的「必需文件」** —— 扩展名口径**分不出来**的那一族。
///
/// ## 为什么要有这一层（2026-12-06「sherpa TTS 43 MB 兜底档」那一刀）
///
/// ⚠️ **扩展名口径对 VITS 仓不成立**：`csukuangfj/vits-zh-aishell3` 仓里躺着
/// —— `vits-aishell3.onnx`（fp32，**121,383,104 B**）／
/// `vits-aishell3.int8.onnx`（**39,870,124 B**）／
/// `lexicon.txt`（2,042,943 B）／`tokens.txt`／四个 `.fst` 规则文件／
/// **`G_AISHELL.pth`（477,726,001 B）**／**`rule.far`（180,717,014 B）**。
///
/// ⇒ ⇒ **两个大件都不是引擎要的**（`.pth` 是上游训练产物、`.far` 是它那套
/// 正规化规则档案），而 **`.onnx` 那一族里 fp32 与 int8 差 81 MB**
/// ⇒ ⇒ **扩展名分不出这两者**（都是 `.onnx`）⇒ ⇒ 「只要 onnx」会把
/// fp32 那份也拖下来 ⇒ ⇒ 「43 MB」当场不成立（变成 164 MB）。
///
/// ⚠️ **而 `preferred_weight_extensions` 对 TTS 族给的是 `["safetensors"]`**
/// ⇒ ⇒ VITS 仓里**没有** safetensors ⇒ ⇒ 走「仓里没有引擎要的那套 ⇒ ⇒
/// **全留**」那一格（`filter_weight_files` 的 ❷）⇒ ⇒ **657 MB 大件全下**
/// ⇒ ⇒ 与 ASR 那条腿「同仓多套格式」一族**同形但更隐蔽**：那边是
/// 「多下 4.5 倍」，这边是「多下 15 倍」。
///
/// ## 口径：**点名**要哪几个文件（不是「要哪类扩展名」）
///
/// ⚠️ **清单式 ⇒ 不是「排除式」** —— 排除式（「不要 `.pth`／不要 `.far`」）
/// 会漏掉新出现的大件 ⇒ ⇒ 清单式是**白名单**：仓里没列的一律不下。
/// ⇒ ⇒ 代价：**仓里若改名 ⇒ 下载缺件 ⇒ 加载面报「缺哪个」**（响亮失败，
/// 不是静悄悄少一个文件）。
///
/// ⚠️ **返回 `None` ＝ 不管**（这一族没有清单 ⇒ ⇒ 走扩展名口径 ⇒ ⇒
/// 行为不变 ⇒ ⇒ **别的源一行不用改**）。
pub fn required_files_for_model(model_id: &str) -> Option<&'static [&'static str]> {
    // ⚠️ **仓 id 的最后一段也算**（`csukuangfj/vits-zh-aishell3` ⇒ ⇒
    // `vits-zh-aishell3`）⇒ ⇒ 下载链传下来的正是**仓 id**（带组织前缀）
    // ⇒ ⇒ 不做这一步 ⇒ ⇒ 清单**一条都匹配不上** ⇒ ⇒ 白名单退化成
    // 「一个都不下」⇒ ⇒ 下载必然空。
    let tail = model_id.rsplit('/').next().unwrap_or(model_id);
    match tail {
        // ⚠️ **VITS 中文**（aishell3）—— int8 那一份 ＋ 词表 ＋ 规则 FST。
        // ⚠️ **不列 `rule.far`**（180 MB：上游那套 far 正规化档案）⇒ ⇒
        // 引擎侧 `rule_fars` 留空即可（中文 VITS 的日期/数字规则由四个
        // `.fst` 承担）。
        // ⚠️ **不列 fp32 的 `vits-aishell3.onnx`**（121 MB）⇒ ⇒ 只下 int8
        // 那一份（39.8 MB）⇒ ⇒ 「43 MB」这一格才成立。
        "vits-zh-aishell3" => Some(&[
            "vits-aishell3.int8.onnx",
            "lexicon.txt",
            "tokens.txt",
            "date.fst",
            "number.fst",
            "phone.fst",
            "new_heteronym.fst",

        ]),
        // ⚠️⚠️ **melo-tts（中英双语）** —— int8 那一份 53,517,430 B ＋
        // 词表 6,837,671 B ＋ 四个规则 FST ⇒ ⇒ **≈ 60.6 MB**。
        // ⚠️ **不列 fp32 的 `model.onnx`**（170,429,550 B）⇒ ⇒ 不下。
        "vits-melo-tts-zh_en" => Some(&[
            "model.int8.onnx",
            "lexicon.txt",
            "tokens.txt",
            "date.fst",
            "number.fst",
            "phone.fst",
            "new_heteronym.fst",
        ]),
        // ⚠️ **fanchen-C（187 说话人）** —— **只有 fp32 那一份**
        // （`vits-zh-hf-fanchen-C.onnx` 121,266,652 B）⇒ ⇒ ≈ 124 MB。
        "vits-zh-hf-fanchen-C" => Some(&[
            "vits-zh-hf-fanchen-C.onnx",
            "lexicon.txt",
            "tokens.txt",
            "date.fst",
            "number.fst",
            "phone.fst",
            "new_heteronym.fst",
        ]),
        // ⚠️⚠️ **Silero VAD** —— **仓 id 的尾巴就叫 `vad`**
        // （`csukuangfj/vad`）⇒ ⇒ 这个键很宽 ⇒ ⇒ 它只列**引擎要的那一件**
        // （`silero_vad.onnx` 1,807,522 B）⇒ ⇒ 同仓那 **1.15 GB** 的测试
        // 媒体（`Obama.mov` 564 MB／`lei-jun.mov` 412 MB…）**一个都不下**。
        // ⚠️⚠️ **Ming-3.0-tts-0.5B（dense 0.5B）** —— 官方只发 safetensors ＋
        // Python 参考实现 ⇒ ⇒ 仓里**没有** onnx 主模型 ⇒ ⇒ 白名单点名四件：
        // `config.json`（模型形状）／`tokenizer.json`（文本 tokenizer）／
        // `model.safetensors`（背骨＋AudioVAE＋DiT 头＋aggregator 合一，
        // 2,959,055,504 B）／`campplus.onnx`（28,303,423 B —— 说话人嵌入
        // 提取器，**克隆腿**要它）。
        // ⚠️ **两个仓名的尾巴大小写不同**（ModelScope `…-0.5b`／HF `…-0.5B`）
        // ⇒ ⇒ 两个键都要在 ⇒ ⇒ 否则其中一条地址的白名单退化成「全留」
        // ⇒ ⇒ 那个 390 KB 的 PDF ＋ figures ＋ README 全跟着下来。
        // ⚠️ **`.json` 在扩展名粗口径里活不下来**（TTS 那族的粗口径是
        // `["safetensors"]`）⇒ ⇒ 这一族**必须**有清单 ⇒ ⇒ 且清单必须
        // **优先**（见 `plan.rs::apply_engine_filters`）。
        "Ming-3.0-tts-0.5b" | "Ming-3.0-tts-0.5B" => Some(&[
            "config.json",
            "tokenizer.json",
            "model.safetensors",
            "campplus.onnx",
        ]),
        "vad" => Some(&["silero_vad.onnx"]),
        // ⚠️⚠️ **sherpa-onnx 的 zipformer KWS（gigaspeech 那一支）** ——
        // 白名单**点名六件**：encoder／decoder／joiner 的 **int8** 那一套
        // （≈ 5.25 MB）＋ `tokens.txt`（建模单元词表）＋ `keywords.txt`
        //（**唤醒词表** —— 运行时输入，不在权重里）＋ `bpe.model`（BPE
        // 建模单元那一支的词表）⇒ ⇒ 仓里那套 fp32（≈ 13.8 MB）与
        // `keywords_raw.txt`／`README.md`／`test_wavs/` **一个都不下**。
        //
        // ⚠️ **仓 id 的尾巴就是这个**（`pkufool/sherpa-onnx-kws-zipformer-
        // gigaspeech-3.3M-2024-01-01` ⇒ ⇒ 尾巴取最后一段）。
        "sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01" => Some(&[
            "encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
            "decoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
            "joiner-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
            "tokens.txt",
            "keywords.txt",
            "bpe.model",
        ]),
        // ⚠️⚠️ **Qwen3-ASR 的 GGUF 仓** —— **成对**（2026-12-07 刀）。
        // ⚠️ 仓里躺着**四份** GGUF：BF16 的文本（1,509,343,456 B）＋ BF16 的
        // 投影器（378,575,584 B）＋ **Q8_0 的文本（804,749,536 B）** ＋
        // **Q8_0 的投影器（214,392,544 B）** ⇒ ⇒ 只下 Q8_0 那一对
        // ⇒ ⇒ ≈ 1.02 GB（不下 BF16 ⇒ ⇒ 省 1.89 GB）。
        // ⚠️ **清单式（白名单）** ⇒ ⇒ 仓里没列的一律不下 ⇒ ⇒ 仓若改名 ⇒ ⇒
        // 下载缺件 ⇒ ⇒ 加载面报「缺哪个」（响亮失败，不是静悄悄少一个）。
        "Qwen3-ASR-0.6B-GGUF" => Some(&[
            "Qwen3-ASR-0.6B-Q8_0.gguf",
            "mmproj-Qwen3-ASR-0.6B-Q8_0.gguf",
        ]),
        // ⚠️ **WeMM-Embedding-2B 的 GGUF 仓** —— **成对**（2026-12-13 刀）。
        // ⚠️ 仓里躺着**两份主权重**（Q4_K_M 1,559,772,096 B ＋
        // Q8_0 2,551,300,032 B）＋ **一份投影器**（f16 668,227,392 B）
        // ⇒ ⇒ 白名单**只取 Q4_K_M 那一对** ⇒ ⇒ ≈ 2.08 GiB（不下 Q8_0 ⇒
        // 省 1.99 GB）。
        // ⚠️ **投影器与主权重必须同址** —— llama.cpp 的 mmproj 约定就是同目录。
        "WeMM-Embedding-2B-GGUF" => Some(&[
            "WeMM-Embedding-2B-Q4_K_M.gguf",
            "mmproj-WeMM-Embedding-2B-f16.gguf",
        ]),
        _ => None,
    }
}

/// ⚠️ **按「必需文件」清单筛**（白名单）—— [`required_files_for_model`]
/// 的配套过滤。
///
/// ⚠️ **清单里没写但仓里有 ⇒ 不下**（白名单语义）⇒ ⇒ 「43 MB」这一格
/// 才成立（`.pth` 477 MB ＋ `.far` 180 MB ＋ fp32 `.onnx` 121 MB 三个都
/// 不在清单里 ⇒ ⇒ 一个都不下）。
///
/// ⚠️ **清单里的文件仓里没有 ⇒ 保留它**（⇒ ⇒ 下落时报「404／缺件」⇒ ⇒
/// 响亮失败）⇒ ⇒ **不许悄悄把清单缩成「仓里有的那些」** ⇒ ⇒ 那正是
/// 「失败长得像成功」的一族。
pub fn filter_to_required_files(paths: &[String], required: &[&str]) -> Vec<String> {
    if required.is_empty() {
        return paths.to_vec();
    }
    paths
        .iter()
        .filter(|p| {
            let name = p.rsplit('/').next().unwrap_or(p);
            required.iter().any(|r| *r == name || r == p)
        })
        .cloned()
        .collect()
}

pub struct SourceRegistry {
    sources: HashMap<String, Arc<dyn Source>>,
}

impl SourceRegistry {
    pub fn new() -> Self {
        Self {
            sources: HashMap::new(),
        }
    }

    pub fn with_defaults() -> Self {
        Self::with_endpoints(&std::collections::HashMap::new())
    }

    /// Build a `SourceRegistry` with the default HuggingFace and ModelScope
    /// sources, optionally configured with per-source base URL maps.
    ///
    /// Three HF-family sources are registered so the UI can offer a
    /// China-friendly mirror out of the box:
    /// - `huggingface`  → https://huggingface.co (default)
    /// - `hf-mirror`    → https://hf-mirror.com (China-friendly CDN)
    /// - `modelscope`   → https://modelscope.cn (Chinese repo)
    pub fn with_endpoints(endpoints: &std::collections::HashMap<String, String>) -> Self {
        let mut r = Self::new();

        // Primary HuggingFace — `https://huggingface.co` by default,
        // override via `endpoints["huggingface"]`.
        let hf_endpoint = endpoints.get("huggingface").cloned();
        r.register(Arc::new(
            super::huggingface::HuggingFaceSource::with_endpoint(
                std::path::PathBuf::from("huggingface-cli"),
                hf_endpoint,
            ),
        ));

        // HF mirror at hf-mirror.com — same protocol as HF, just a
        // CDN-fronted endpoint. Falls back to the user-supplied
        // override if present.
        let mirror_endpoint = endpoints
            .get("hf-mirror")
            .cloned()
            .or_else(|| Some("https://hf-mirror.com".to_string()));
        r.register(Arc::new(
            super::huggingface::HuggingFaceSource::with_identity(
                std::path::PathBuf::from("huggingface-cli"),
                mirror_endpoint,
                "hf-mirror",
                "HF Mirror",
            ),
        ));

        // ModelScope — Chinese alternative.
        let ms_endpoint = endpoints.get("modelscope").cloned();
        r.register(Arc::new(
            super::modelscope::ModelScopeSource::with_endpoint(
                std::path::PathBuf::from("modelscope-cli"),
                ms_endpoint,
            ),
        ));
        r
    }

    pub fn register(&mut self, source: Arc<dyn Source>) {
        self.sources.insert(source.id().to_string(), source);
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn Source>> {
        self.sources.get(id).cloned()
    }

    pub fn list(&self) -> Vec<Arc<dyn Source>> {
        self.sources.values().cloned().collect()
    }

    /// Return `(id, base_url)` for every registered source, sorted
    /// by id. Sources without a `base_url` carry `None`. Used by
    /// the planned `/v1/catalog/sources` endpoint and by tests that
    /// need to assert endpoint wiring (e.g. `with_endpoints`
    /// passing a HuggingFace mirror to the HuggingFaceSource).
    pub fn list_endpoints(&self) -> Vec<(String, Option<String>)> {
        let mut out: Vec<(String, Option<String>)> = self
            .sources
            .iter()
            .map(|(id, src)| (id.clone(), src.base_url().map(String::from)))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    pub fn parse_reference(
        &self,
        ref_str: &str,
    ) -> Result<(Arc<dyn Source>, ParsedReference), String> {
        let (source_id, rest) = if let Some((src, rest)) = ref_str.split_once(':') {
            (src, rest)
        } else {
            // Default source: ModelScope (Alibaba's open model hub).
            // Users behind the GFW can override with a `hf-mirror:`
            // or `huggingface:` prefix.
            ("modelscope", ref_str)
        };

        let source = self
            .get(source_id)
            .ok_or_else(|| format!("unknown source: {source_id}"))?;

        let parsed = source.parse_reference(rest)?;
        Ok((source, parsed))
    }

    /// Resolve which source a pull request should use, given a
    /// `CatalogConfig`. Lookup order: per-model > per-engine >
    /// default. Returns an error if the resolved source id is not
    /// registered in this registry.
    pub fn resolve_for(
        &self,
        engine: crate::models::EngineType,
        model_id: &str,
        config: &crate::models::catalog::CatalogConfig,
    ) -> Result<Arc<dyn Source>, String> {
        let id = config.resolve_source_id(engine, model_id);
        self.get(&id)
            .ok_or_else(|| format!("source not registered: {id}"))
    }
}

impl Default for SourceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    struct DummySource {
        id: String,
    }

    #[async_trait]
    impl Source for DummySource {
        fn id(&self) -> &str {
            &self.id
        }
        fn name(&self) -> &str {
            &self.id
        }
        fn parse_reference(&self, r: &str) -> Result<ParsedReference, String> {
            Ok(ParsedReference {
                model_id: r.to_string(),
                revision: None,
            })
        }
        async fn download(
            &self,
            _r: &ParsedReference,
            _d: &Path,
            _p: UnboundedSender<DownloadProgress>,
            _cancel: DownloadCtl,
        ) -> Result<(), String> {
            Ok(())
        }
    }

    fn dummy(id: &str) -> Arc<dyn Source> {
        Arc::new(DummySource { id: id.to_string() })
    }

    #[test]
    fn test_source_registry_register_and_get() {
        let mut r = SourceRegistry::new();
        r.register(dummy("test"));
        assert!(r.get("test").is_some());
        assert!(r.get("nonexistent").is_none());
    }

    #[test]
    fn test_source_registry_list() {
        let mut r = SourceRegistry::new();
        r.register(dummy("a"));
        r.register(dummy("b"));
        let ids: Vec<String> = r.list().iter().map(|s| s.id().to_string()).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"a".to_string()));
        assert!(ids.contains(&"b".to_string()));
    }

    #[test]
    fn test_source_registry_default_includes_huggingface() {
        let r = SourceRegistry::with_defaults();
        assert!(r.get("huggingface").is_some());
    }

    #[test]
    fn test_parse_reference_defaults_to_modelscope() {
        let r = SourceRegistry::new();
        let mut r = r;
        r.register(dummy("modelscope"));
        let (src, _parsed) = r.parse_reference("Qwen/X").unwrap();
        assert_eq!(src.id(), "modelscope");
    }

    #[test]
    fn test_parse_reference_with_source_prefix() {
        let mut r = SourceRegistry::new();
        r.register(dummy("huggingface"));
        r.register(dummy("modelscope"));
        let (src, _) = r.parse_reference("modelscope:Qwen/X").unwrap();
        assert_eq!(src.id(), "modelscope");
    }

    #[test]
    fn test_parse_reference_unknown_source_returns_error() {
        let r = SourceRegistry::new();
        let result = r.parse_reference("unknown:Qwen/X");
        assert!(result.is_err());
        assert!(result.err().unwrap().contains("unknown source"));
    }

    #[test]
    fn test_resolve_for_returns_engine_override() {
        use crate::models::EngineType;
        use crate::models::catalog::CatalogConfig;
        use std::collections::HashMap;

        let mut r = SourceRegistry::new();
        r.register(dummy("huggingface"));
        r.register(dummy("modelscope"));
        let mut per_engine = HashMap::new();
        per_engine.insert(EngineType::Llm, "modelscope".to_string());
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            per_engine_source: per_engine,
            per_model_source: HashMap::new(),
        };
        let s = r.resolve_for(EngineType::Llm, "x", &cfg).unwrap();
        assert_eq!(s.id(), "modelscope");
    }

    #[test]
    fn test_resolve_for_returns_err_for_missing_source() {
        use crate::models::EngineType;
        use crate::models::catalog::CatalogConfig;
        use std::collections::HashMap;

        let r = SourceRegistry::new();
        let cfg = CatalogConfig {
            default_source_id: "nonexistent".to_string(),
            per_engine_source: HashMap::new(),
            per_model_source: HashMap::new(),
        };
        let err = match r.resolve_for(EngineType::Llm, "x", &cfg) {
            Ok(_) => panic!("expected error"),
            Err(e) => e,
        };
        assert!(err.contains("not registered"));
    }

    #[test]
    fn test_with_endpoints_passes_hf_endpoint_to_registered_source() {
        use std::collections::HashMap;
        let mut endpoints = HashMap::new();
        endpoints.insert(
            "huggingface".to_string(),
            "https://hf-mirror.com".to_string(),
        );
        let r = SourceRegistry::with_endpoints(&endpoints);
        let endpoints_listed = r.list_endpoints();
        // Three sources: huggingface, hf-mirror (always has a default
        // URL), and modelscope.
        assert_eq!(endpoints_listed.len(), 3);
        // huggingface should carry the custom endpoint.
        let hf = endpoints_listed
            .iter()
            .find(|(id, _)| id == "huggingface")
            .unwrap();
        assert_eq!(hf.1.as_deref(), Some("https://hf-mirror.com"));
        // hf-mirror always has a default URL.
        let mirror = endpoints_listed
            .iter()
            .find(|(id, _)| id == "hf-mirror")
            .unwrap();
        assert_eq!(mirror.1.as_deref(), Some("https://hf-mirror.com"));
        // modelscope has no custom endpoint → None.
        let ms = endpoints_listed
            .iter()
            .find(|(id, _)| id == "modelscope")
            .unwrap();
        assert_eq!(ms.1, None);
    }

    #[test]
    fn test_list_endpoints_returns_none_for_sources_without_base_url() {
        // `DummySource` (defined in this module) does not override
        // `base_url`, so it should appear with `None`.
        let mut r = SourceRegistry::new();
        r.register(dummy("nosrc"));
        let endpoints = r.list_endpoints();
        assert_eq!(endpoints, vec![("nosrc".to_string(), None)]);
    }

    #[test]
    fn test_list_endpoints_is_sorted_by_id() {
        let mut r = SourceRegistry::new();
        r.register(dummy("zzz"));
        r.register(dummy("aaa"));
        r.register(dummy("mmm"));
        let ids: Vec<String> = r.list_endpoints().into_iter().map(|(id, _)| id).collect();
        assert_eq!(
            ids,
            vec!["aaa".to_string(), "mmm".to_string(), "zzz".to_string()]
        );
    }

    /// ⚠️⚠️ **同一个仓里的多套权重格式 ⇒ ⇒ 只留引擎要的那套**（2026-11-26）
    /// —— 判据 F2-a／b／c。
    ///
    /// ⚠️ **真机读数**（MIX4，arm64 Android 13）：真跑一次
    /// `hf-mirror:openai/whisper-tiny` ⇒ ⇒ 它**正在下**
    /// `flax_model.msgpack`（85 MB）⇒ ⇒ **candle 根本用不了** ⇒ ⇒ 同一
    /// 个仓里 ≈ 680 MB，**只有 151 MB 是要的**。
    #[test]
    fn the_weight_filter_keeps_only_the_format_the_engine_loads() {
        let whisper_repo: Vec<String> = [
            "README.md",
            "added_tokens.json",
            "config.json",
            "flax_model.msgpack",
            "generation_config.json",
            "model.safetensors",
            "preprocessor_config.json",
            "pytorch_model.bin",
            "tf_model.h5",
            "tokenizer.json",
            "tokenizer_config.json",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();

        let kept = filter_weight_files(&whisper_repo, &["safetensors"]);
        // ⚠️ **那三份替代格式必须没了**（它们是**同一份权重**的别的格式）。
        for gone in ["flax_model.msgpack", "pytorch_model.bin", "tf_model.h5"] {
            assert!(
                !kept.iter().any(|k| k == gone),
                "{gone} 是同一份权重的替代格式 ⇒ ⇒ 不该被拖下来；kept={kept:?}"
            );
        }
        // ⚠️ **要用的那份与杂项都得留着**（少一个都装不上）。
        for wanted in [
            "model.safetensors",
            "config.json",
            "tokenizer.json",
            "preprocessor_config.json",
        ] {
            assert!(
                kept.iter().any(|k| k == wanted),
                "{wanted} 必须留下；kept={kept:?}"
            );
        }

        // ⚠️ **仓里没有引擎要的那套 ⇒ ⇒ 全留**（不许把仓拉成空目录 ⇒ ⇒
        // 那比多下几倍更糟：用户看到「下载完成」却什么也没有）。
        let pytorch_only: Vec<String> = ["pytorch_model.bin", "config.json"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let kept = filter_weight_files(&pytorch_only, &["safetensors"]);
        assert_eq!(
            kept, pytorch_only,
            "仓里没有引擎要的那套 ⇒ ⇒ 必须全拉（不许下成空目录）"
        );

        // ⚠️ **别的 .bin／.pth 不误伤**（TTS 那条腿的 audiovae.pth 是
        // 要用的；按扩展名一刀切会把它砍掉 ⇒ ⇒ 「引擎注册上了、权重找不到」）。
        let mixed: Vec<String> = ["model.safetensors", "audiovae.pth", "pytorch_model.bin"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let kept = filter_weight_files(&mixed, &["safetensors"]);
        assert!(
            kept.iter().any(|k| k == "audiovae.pth"),
            "audiovae.pth 不是替代格式 ⇒ ⇒ 不许被砍；kept={kept:?}"
        );
        assert!(
            !kept.iter().any(|k| k == "pytorch_model.bin"),
            "pytorch_model.bin 是替代格式 ⇒ ⇒ 该被砍；kept={kept:?}"
        );

        // ⚠️ **没有偏好 ⇒ ⇒ 全留**（这一族没有偏好 ⇒ ⇒ 不猜）。
        let kept = filter_weight_files(&whisper_repo, &[]);
        assert_eq!(kept.len(), whisper_repo.len());
    }

    /// ⚠️ **每个引擎族要哪套权重格式**（2026-11-26）—— 判据 F2-d。
    #[test]
    fn every_engine_family_declares_the_weight_format_it_loads() {
        use crate::models::registry::EngineType;
        assert_eq!(
            preferred_weight_extensions(EngineType::Llm),
            &["safetensors"]
        );
        // ⚠️ ASR 有**三族**（2026-12-07 加了 llamacpp 那族）：candle 吃
        // safetensors、sherpa/tract 吃 onnx、**llamacpp 吃 gguf**（Qwen3-ASR
        // 成对 GGUF）⇒ ⇒ 三个都要留（真仓里只有其中一套）。
        let asr = preferred_weight_extensions(EngineType::Asr);
        assert!(
            asr.contains(&"safetensors") && asr.contains(&"onnx") && asr.contains(&"gguf"),
            "ASR 的偏好必须同时容下三族：{asr:?}"
        );
        assert_eq!(preferred_weight_extensions(EngineType::Ocr), &["onnx"]);
    }

    /// ⚠️⚠️ **Qwen3-ASR 的 GGUF 仓只下「成对的 Q8_0」**（2026-12-07 刀）——
    /// 判据：下载面那一格。
    ///
    /// ⚠️ **仓里真实躺着八份东西**（实测 HF API
    /// `ggml-org/Qwen3-ASR-0.6B-GGUF/tree/main` 的逐字清单）⇒ ⇒ 白名单
    /// 之外的一个都不许下 ⇒ ⇒ BF16 那一对（1,887,919,040 B）省掉。
    #[test]
    fn the_qwen3_asr_gguf_repo_pulls_only_the_q8_0_pair() {
        let required = required_files_for_model("ggml-org/Qwen3-ASR-0.6B-GGUF")
            .expect("the Qwen3-ASR GGUF repo must have a required-files whitelist");
        assert_eq!(
            required,
            &["Qwen3-ASR-0.6B-Q8_0.gguf", "mmproj-Qwen3-ASR-0.6B-Q8_0.gguf"]
        );

        // ⚠️ **上游仓的逐字清单**（HF API 实测，2026-12-07）。
        let repo: Vec<String> = [
            ".gitattributes",
            ".src_sha",
            "Qwen3-ASR-0.6B-BF16.gguf",
            "Qwen3-ASR-0.6B-Q8_0.gguf",
            "README.md",
            "convert.log",
            "mmproj-Qwen3-ASR-0.6B-BF16.gguf",
            "mmproj-Qwen3-ASR-0.6B-Q8_0.gguf",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();

        let kept = filter_to_required_files(&repo, required);
        assert_eq!(
            kept,
            vec![
                "Qwen3-ASR-0.6B-Q8_0.gguf".to_string(),
                "mmproj-Qwen3-ASR-0.6B-Q8_0.gguf".to_string(),
            ],
            "只下成对的 Q8_0；BF16 那一对不该被拖下来"
        );
        // ⚠️ **两个半都必须在里面**（少一半就起不来：文本模型不带音频塔）。
        assert_eq!(kept.len(), 2);
    }
}
