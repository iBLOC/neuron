//! **ort 后端的骨骼运行时** —— DWPose / RTMPose 全身 ONNX。
//!
//! 流水线（两段式；没有 detector.onnx 时退化成「整图一次过」）：
//!
//! ```text
//! 图片 → (检测器 letterbox BGR 640) → 人的框
//!      → 每个框：center/scale(padding 1.25) → 修宽高比 → 仿射裁片 288×384
//!      → RGB 归一化 → 姿态图 → SimCC 解码 → 逆仿射回原图 → v1 的人
//! ```
//!
//! ⚠️ **口径三处不是抄来的，是量出来的**（2026-12-12，本机同一张图）：
//! ① 姿态图喂 **RGB**（平均置信度 0.83；喂 BGR 只有 0.50 —— rtmlib 与 DWPose
//!    那份 ONNX 推理代码都是 BGR 直喂 + RGB 的 mean/std）；
//! ② 检测图喂 **BGR**（0.967 vs RGB 0.958）；
//! ③ SimCC 分数取 **min(max_x, max_y)**（MMPose 真源；rtmlib 用均值）。

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use async_trait::async_trait;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;

use crate::llm::NeuronError;

use super::keypoints::COCO_WHOLEBODY_KEYPOINT_COUNT;
use super::preprocess::{
    Affine, RgbImage, bbox_xywh_to_center_scale, fix_aspect_ratio, letterbox_bgr_chw,
    normalize_rgb_to_chw, warp_affine_rgb,
};
use super::required::pick_pose_model;
use super::runtime::{
    GroupSelection, PoseImageRequest, PoseRuntime, PoseVideoRequest, build_person, sort_persons,
};
use super::schema::{
    ImageMeta, InferenceMeta, SCHEMA_V1, SkeletonImageResponse, SkeletonVideoResponse, Source,
    VideoMeta, Frame,
};
use super::sha256::sha256_file;
use super::{simcc, yolox};

/// 权重目录里的 config.json —— **全字段可选**，缺了走默认口径。
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
pub struct PoseModelConfig {
    /// 模型族（写进 source.model_family）。
    pub family: String,
    /// 显式指定姿态图文件名（设计文档 3.3 的第一顺位）。
    pub pose_model: Option<String>,
    /// 显式指定检测器图文件名。
    pub detector_model: Option<String>,
    pub pose_input_name: String,
    pub pose_output_names: [String; 2],
    pub detector_input_name: String,
    pub detector_output_name: String,
    /// 姿态图输入 [宽, 高]。
    pub input_size: [u32; 2],
    pub detector_input_size: u32,
    pub simcc_split_ratio: f32,
    pub bbox_padding: f32,
    pub detector_score_threshold: f32,
    pub detector_nms_threshold: f32,
    /// RGB 序的 mean / std（MMPose 的 data_preprocessor）。
    pub mean: [f32; 3],
    pub std: [f32; 3],
}

impl Default for PoseModelConfig {
    fn default() -> Self {
        Self {
            family: "dwpose".to_string(),
            pose_model: None,
            detector_model: None,
            pose_input_name: "input".to_string(),
            pose_output_names: ["simcc_x".to_string(), "simcc_y".to_string()],
            detector_input_name: "images".to_string(),
            detector_output_name: "output".to_string(),
            input_size: [288, 384],
            detector_input_size: 640,
            simcc_split_ratio: 2.0,
            bbox_padding: 1.25,
            detector_score_threshold: 0.5,
            detector_nms_threshold: 0.45,
            mean: [123.675, 116.28, 103.53],
            std: [58.395, 57.12, 57.375],
        }
    }
}

struct Inner {
    model_id: String,
    cfg: PoseModelConfig,
    pose_session: Mutex<Session>,
    detector_session: Option<Mutex<Session>>,
    pose_sha256: String,
    detector_sha256: Option<String>,
    load_ms: f64,
    backend_version: Option<String>,
}

/// 骨骼运行时（ort）。Clone 只克隆 Arc —— 会话是共享的。
#[derive(Clone)]
pub struct OrtPoseRuntime {
    inner: Arc<Inner>,
}

/// 一帧的读数。
struct FrameOutcome {
    persons: Vec<super::schema::Person>,
    detect_ms: f64,
    pose_ms: f64,
}

impl OrtPoseRuntime {
    /// 打开一个权重目录。
    pub fn load(model_id: &str, dir: &Path) -> Result<Self, NeuronError> {
        let started = Instant::now();
        let cfg = read_config(dir)?;
        verify_manifest(dir)?;

        let pose_path = pick_pose_model(dir, cfg.pose_model.as_deref()).ok_or_else(|| {
            NeuronError::new(format!(
                "pose weights not found under {} (expected model.onnx / model.fp16.onnx)",
                dir.display()
            ))
        })?;
        let detector_path = match cfg.detector_model.as_deref() {
            Some(name) => {
                let candidate = dir.join(name);
                candidate.is_file().then_some(candidate)
            }
            None => {
                let candidate = dir.join("detector.onnx");
                candidate.is_file().then_some(candidate)
            }
        };

        let pose_sha256 = sha256_file(&pose_path).map_err(|e| {
            NeuronError::new(format!("hash {}: {e}", pose_path.display()))
        })?;
        let detector_sha256 = detector_path
            .as_ref()
            .map(|p| sha256_file(p).map_err(|e| NeuronError::new(format!("hash {}: {e}", p.display()))))
            .transpose()?;

        let pose_session = open_session(&pose_path)?;
        let detector_session = detector_path.as_ref().map(|p| open_session(p)).transpose()?;

        let load_ms = started.elapsed().as_secs_f64() * 1000.0;
        tracing::info!(
            model = %model_id,
            dir = %dir.display(),
            detector = detector_session.is_some(),
            load_ms = load_ms,
            "pose: loaded"
        );

        Ok(Self {
            inner: Arc::new(Inner {
                model_id: model_id.to_string(),
                cfg,
                pose_session: Mutex::new(pose_session),
                detector_session: detector_session.map(Mutex::new),
                pose_sha256,
                detector_sha256,
                load_ms,
                backend_version: runtime_version(),
            }),
        })
    }

    /// 这一枚的检测器权重 sha256（**只进日志与 bench**，不进线格式 ——
    /// 规范 v1 的 source.weights_sha256 只承载姿态图那一份）。
    pub fn detector_sha256(&self) -> Option<&str> {
        self.inner.detector_sha256.as_deref()
    }

    /// 有没有走两段式（有检测器）。
    pub fn has_detector(&self) -> bool {
        self.inner.detector_session.is_some()
    }

    /// 单帧推理。
    fn run_frame(&self, image: &RgbImage, include: GroupSelection) -> Result<FrameOutcome, NeuronError> {
        let cfg = &self.inner.cfg;

        let detect_started = Instant::now();
        let boxes = match &self.inner.detector_session {
            Some(session) => {
                let (chw, ratio) = letterbox_bgr_chw(image, cfg.detector_input_size, 114);
                let (raw, rows, cols) = run_detector(session, chw, cfg)?;
                yolox::decode_person_boxes(
                    &raw,
                    rows,
                    cols,
                    cfg.detector_input_size,
                    ratio,
                    cfg.detector_score_threshold,
                    cfg.detector_nms_threshold,
                )
                .map_err(NeuronError::new)?
            }
            // 没有检测器 ⇒ ⇒ 整图一次过（设计文档风险表第 5 条的另一档）。
            None => vec![yolox::PersonBox {
                x1: 0.0,
                y1: 0.0,
                x2: image.width as f32,
                y2: image.height as f32,
                score: 1.0,
            }],
        };
        let detect_ms = detect_started.elapsed().as_secs_f64() * 1000.0;

        let pose_started = Instant::now();
        let (dst_w, dst_h) = (cfg.input_size[0], cfg.input_size[1]);
        let mut persons = Vec::with_capacity(boxes.len());
        for person_box in &boxes {
            let bbox = person_box.to_xywh();
            let (center, scale) = bbox_xywh_to_center_scale(bbox, cfg.bbox_padding);
            let scale = fix_aspect_ratio(scale, (dst_w, dst_h));
            let mat = Affine::from_center_scale(center, scale, (dst_w, dst_h));
            let crop = warp_affine_rgb(image, &mat, dst_w, dst_h);
            let chw = normalize_rgb_to_chw(&crop, dst_w, dst_h, cfg.mean, cfg.std)
                .map_err(NeuronError::new)?;
            let (simcc_x, wx, simcc_y, wy) = run_pose(&self.inner.pose_session, chw, dst_w, dst_h, cfg)?;
            // ⚠️ **图与配置对不上必须响亮失败**：SimCC 的轴长 = 输入边长 × split_ratio。
            let expect_w = (dst_w as f32 * cfg.simcc_split_ratio) as usize;
            let expect_h = (dst_h as f32 * cfg.simcc_split_ratio) as usize;
            if wx != expect_w || wy != expect_h {
                return Err(NeuronError::new(format!(
                    "simcc axes ({wx}, {wy}) do not match input {dst_w}x{dst_h} x split {} — config.json is wrong for this graph",
                    cfg.simcc_split_ratio
                )));
            }
            let decoded = simcc::decode(&simcc_x, &simcc_y, COCO_WHOLEBODY_KEYPOINT_COUNT, cfg.simcc_split_ratio)
                .map_err(NeuronError::new)?;
            persons.push(build_person(
                &decoded,
                &mat.inverse(),
                image.width,
                image.height,
                Some(bbox),
                include,
            ));
        }
        sort_persons(&mut persons);
        let pose_ms = pose_started.elapsed().as_secs_f64() * 1000.0;

        Ok(FrameOutcome {
            persons,
            detect_ms,
            pose_ms,
        })
    }

    fn run_image_blocking(
        &self,
        bytes: &[u8],
        include: GroupSelection,
    ) -> Result<SkeletonImageResponse, NeuronError> {
        let started = Instant::now();
        let image = decode_image(bytes)?;
        let outcome = self.run_frame(&image, include)?;
        let total_ms = started.elapsed().as_secs_f64() * 1000.0;
        Ok(SkeletonImageResponse {
            schema: SCHEMA_V1.to_string(),
            source: self.source(),
            image: ImageMeta {
                width: image.width,
                height: image.height,
            },
            inference: InferenceMeta {
                load_ms: round_ms(self.inner.load_ms),
                total_ms: round_ms(total_ms),
                detect_ms: self.inner.detector_session.is_some().then(|| round_ms(outcome.detect_ms)),
                pose_ms: Some(round_ms(outcome.pose_ms)),
            },
            persons: outcome.persons,
        })
    }

    fn run_video_blocking(
        &self,
        req: &PoseVideoRequest,
    ) -> Result<SkeletonVideoResponse, NeuronError> {
        let started = Instant::now();
        if req.frames.is_empty() {
            return Err(NeuronError::invalid_input(
                "no frames: repeat the `file` field once per frame",
            ));
        }
        if !(req.fps.is_finite() && req.fps > 0.0) {
            return Err(NeuronError::invalid_input(format!(
                "fps must be a positive number, got {}",
                req.fps
            )));
        }
        let stride = req.frame_stride.max(1) as usize;
        let mut frames = Vec::new();
        let mut detect_ms = 0.0f64;
        let mut pose_ms = 0.0f64;
        let mut width = 0u32;
        let mut height = 0u32;

        for (source_index, bytes) in req.frames.iter().enumerate().step_by(stride) {
            if req.max_frames > 0 && frames.len() >= req.max_frames as usize {
                break;
            }
            let image = decode_image(bytes)?;
            if frames.is_empty() {
                width = image.width;
                height = image.height;
            }
            let outcome = self.run_frame(&image, req.include)?;
            detect_ms += outcome.detect_ms;
            pose_ms += outcome.pose_ms;
            frames.push(Frame {
                frame_index: source_index as u32,
                timestamp_ms: round_ms(source_index as f64 * 1000.0 / req.fps),
                persons: outcome.persons,
            });
        }

        let total_ms = started.elapsed().as_secs_f64() * 1000.0;
        Ok(SkeletonVideoResponse {
            schema: SCHEMA_V1.to_string(),
            source: self.source(),
            video: VideoMeta {
                frame_count: frames.len() as u32,
                fps: req.fps,
                width,
                height,
            },
            inference: InferenceMeta {
                load_ms: round_ms(self.inner.load_ms),
                total_ms: round_ms(total_ms),
                detect_ms: self.inner.detector_session.is_some().then(|| round_ms(detect_ms)),
                pose_ms: Some(round_ms(pose_ms)),
            },
            frames,
        })
    }
}

#[async_trait]
impl PoseRuntime for OrtPoseRuntime {
    fn name(&self) -> &'static str {
        "ort"
    }

    fn source(&self) -> Source {
        let mut source = Source::coco_wholebody(
            &self.inner.model_id,
            &self.inner.pose_sha256,
            "ort",
            self.inner.backend_version.clone(),
            "cpu",
            self.inner.cfg.input_size[0],
            self.inner.cfg.input_size[1],
        );
        source.model_family = self.inner.cfg.family.clone();
        source
    }

    fn load_ms(&self) -> f64 {
        self.inner.load_ms
    }

    async fn detect_image(
        &self,
        req: PoseImageRequest,
    ) -> Result<SkeletonImageResponse, NeuronError> {
        let this = self.clone();
        // ⚠️ 推理是同步的（ort 的 Session::run 要 &mut self）⇒ ⇒ 放进 blocking 池，
        // 不许堵住 tokio 的 worker。
        tokio::task::spawn_blocking(move || this.run_image_blocking(&req.image, req.include))
            .await
            .map_err(|e| NeuronError::new(format!("pose worker panicked: {e}")))?
    }

    async fn detect_video(
        &self,
        req: PoseVideoRequest,
    ) -> Result<SkeletonVideoResponse, NeuronError> {
        let this = self.clone();
        tokio::task::spawn_blocking(move || this.run_video_blocking(&req))
            .await
            .map_err(|e| NeuronError::new(format!("pose worker panicked: {e}")))?
    }
}

fn open_session(path: &Path) -> Result<Session, NeuronError> {
    Session::builder()
        .map_err(|e| {
            NeuronError::new(format!(
                "ort builder for {} (is ORT_DYLIB_PATH pointing at onnxruntime.dll?): {e}",
                path.display()
            ))
        })?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| NeuronError::new(format!("ort optimization level: {e}")))?
        .commit_from_file(path)
        .map_err(|e| NeuronError::new(format!("ort load {}: {e}", path.display())))
}

fn read_config(dir: &Path) -> Result<PoseModelConfig, NeuronError> {
    let path = dir.join("config.json");
    if !path.is_file() {
        return Ok(PoseModelConfig::default());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| NeuronError::new(format!("read {}: {e}", path.display())))?;
    serde_json::from_str(&text)
        .map_err(|e| NeuronError::new(format!("parse {}: {e}", path.display())))
}

/// 目录里放了 manifest.sha256 就**逐件核对**（存在 ＋ sha256）—— 对不上就拒载。
/// 没放就跳过：仓里目前没有 manifest 生成器（见交付说明里的「请求＋最小改法」）。
fn verify_manifest(dir: &Path) -> Result<(), NeuronError> {
    let path = dir.join("manifest.sha256");
    if !path.is_file() {
        return Ok(());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| NeuronError::new(format!("read {}: {e}", path.display())))?;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(expected) = parts.next() else {
            continue;
        };
        let name = parts.next().unwrap_or("").trim_start_matches('*');
        if name.is_empty() {
            return Err(NeuronError::new(format!(
                "manifest {} has a line without a file name: {line}",
                path.display()
            )));
        }
        let file = dir.join(name);
        if !file.is_file() {
            return Err(NeuronError::new(format!(
                "manifest lists {name} but {} does not exist",
                dir.display()
            )));
        }
        let actual = sha256_file(&file)
            .map_err(|e| NeuronError::new(format!("hash {}: {e}", file.display())))?;
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(NeuronError::new(format!(
                "sha256 mismatch for {name}: manifest {expected}, on disk {actual}"
            )));
        }
    }
    Ok(())
}

fn run_pose(
    session: &Mutex<Session>,
    chw: Vec<f32>,
    width: u32,
    height: u32,
    cfg: &PoseModelConfig,
) -> Result<(Vec<f32>, usize, Vec<f32>, usize), NeuronError> {
    let mut session = session
        .lock()
        .map_err(|_| NeuronError::new("pose session mutex poisoned"))?;
    let input = Tensor::from_array((vec![1i64, 3, height as i64, width as i64], chw))
        .map_err(|e| NeuronError::new(format!("ort pose input tensor: {e}")))?;
    let outputs = session
        .run(ort::inputs![cfg.pose_input_name.as_str() => input])
        .map_err(|e| NeuronError::new(format!("ort pose run: {e}")))?;
    let (x_shape, x_data) = outputs[cfg.pose_output_names[0].as_str()]
        .try_extract_tensor::<f32>()
        .map_err(|e| {
            NeuronError::new(format!(
                "ort pose output {}: {e} (an fp16 export would fail here — only fp32 has been measured)",
                cfg.pose_output_names[0]
            ))
        })?;
    let (y_shape, y_data) = outputs[cfg.pose_output_names[1].as_str()]
        .try_extract_tensor::<f32>()
        .map_err(|e| NeuronError::new(format!("ort pose output {}: {e}", cfg.pose_output_names[1])))?;
    let x_dims: Vec<i64> = x_shape.iter().copied().collect();
    let y_dims: Vec<i64> = y_shape.iter().copied().collect();
    if x_dims.len() != 3 || y_dims.len() != 3 {
        return Err(NeuronError::new(format!(
            "pose outputs must be [1, K, axis]; got {x_dims:?} and {y_dims:?}"
        )));
    }
    let (k_x, wx) = (x_dims[1] as usize, x_dims[2] as usize);
    let (k_y, wy) = (y_dims[1] as usize, y_dims[2] as usize);
    if k_x != COCO_WHOLEBODY_KEYPOINT_COUNT || k_y != COCO_WHOLEBODY_KEYPOINT_COUNT {
        return Err(NeuronError::new(format!(
            "pose graph emits {k_x}/{k_y} keypoints; this runtime maps the COCO-WholeBody {COCO_WHOLEBODY_KEYPOINT_COUNT}-point layout"
        )));
    }
    Ok((
        x_data[..k_x * wx].to_vec(),
        wx,
        y_data[..k_y * wy].to_vec(),
        wy,
    ))
}

fn run_detector(
    session: &Mutex<Session>,
    chw: Vec<f32>,
    cfg: &PoseModelConfig,
) -> Result<(Vec<f32>, usize, usize), NeuronError> {
    let size = cfg.detector_input_size;
    let mut session = session
        .lock()
        .map_err(|_| NeuronError::new("detector session mutex poisoned"))?;
    let input = Tensor::from_array((vec![1i64, 3, size as i64, size as i64], chw))
        .map_err(|e| NeuronError::new(format!("ort detector input tensor: {e}")))?;
    let outputs = session
        .run(ort::inputs![cfg.detector_input_name.as_str() => input])
        .map_err(|e| NeuronError::new(format!("ort detector run: {e}")))?;
    let (shape, data) = outputs[cfg.detector_output_name.as_str()]
        .try_extract_tensor::<f32>()
        .map_err(|e| NeuronError::new(format!("ort detector output: {e}")))?;
    let dims: Vec<i64> = shape.iter().copied().collect();
    if dims.len() != 3 {
        return Err(NeuronError::new(format!(
            "detector output must be [1, anchors, 4+1+classes]; got {dims:?}"
        )));
    }
    let (rows, cols) = (dims[1] as usize, dims[2] as usize);
    Ok((data[..rows * cols].to_vec(), rows, cols))
}

/// 图片字节 → RGB。**只认 PNG / JPEG**（仓里 image crate 只开了这两个 feature）。
fn decode_image(bytes: &[u8]) -> Result<RgbImage, NeuronError> {
    let decoded = image::load_from_memory(bytes).map_err(|e| {
        NeuronError::invalid_input(format!(
            "image decode failed (this build decodes PNG and JPEG only): {e}"
        ))
    })?;
    let rgb = decoded.to_rgb8();
    let (width, height) = rgb.dimensions();
    RgbImage::new(width, height, rgb.into_raw()).map_err(NeuronError::invalid_input)
}

/// onnxruntime 的运行时版本（从 ort::info() 里抠 git-branch=rel-x.y.z）。
fn runtime_version() -> Option<String> {
    let info = ort::info();
    for part in info.split(',') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("git-branch=rel-") {
            return Some(format!("onnxruntime {rest}"));
        }
    }
    None
}

fn round_ms(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// manifest 的逐件核对：缺件、对不上、齐了 —— 三种都要判。
    #[test]
    fn manifest_is_verified_when_present() {
        let dir = std::env::temp_dir().join(format!("neuron-pose-manifest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("model.onnx"), b"weights").unwrap();
        let sha = sha256_file(&dir.join("model.onnx")).unwrap();

        // 缺 manifest ⇒ ⇒ 跳过（不要求它存在）。
        assert!(verify_manifest(&dir).is_ok());

        // 对得上 ⇒ 过。
        std::fs::write(dir.join("manifest.sha256"), format!("{sha}  model.onnx\n")).unwrap();
        assert!(verify_manifest(&dir).is_ok());

        // 改一个字节 ⇒ 拒载。
        std::fs::write(dir.join("model.onnx"), b"weightS").unwrap();
        let err = verify_manifest(&dir).unwrap_err();
        assert!(err.message.contains("sha256 mismatch"), "{}", err.message);

        // 清单里列了、盘上没有 ⇒ 拒载。
        std::fs::write(
            dir.join("manifest.sha256"),
            format!("{sha}  detector.onnx\n"),
        )
        .unwrap();
        let err = verify_manifest(&dir).unwrap_err();
        assert!(err.message.contains("does not exist"), "{}", err.message);

        std::fs::remove_file(dir.join("manifest.sha256")).ok();
        std::fs::remove_file(dir.join("model.onnx")).ok();
    }

    /// config.json 缺了就走默认；写坏了必须响亮失败（不许静默用默认值）。
    #[test]
    fn config_is_optional_but_must_parse() {
        let dir = std::env::temp_dir().join(format!("neuron-pose-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = read_config(&dir).unwrap();
        assert_eq!(cfg.input_size, [288, 384]);
        assert_eq!(cfg.simcc_split_ratio, 2.0);
        std::fs::write(dir.join("config.json"), "{ not json").unwrap();
        assert!(read_config(&dir).is_err());
        std::fs::write(dir.join("config.json"), r#"{"input_size":[192,256]}"#).unwrap();
        let cfg = read_config(&dir).unwrap();
        assert_eq!(cfg.input_size, [192, 256]);
        // 没写的字段仍走默认。
        assert_eq!(cfg.detector_input_size, 640);
        std::fs::remove_file(dir.join("config.json")).ok();
    }

    /// 解码：非图片必须响亮失败，且说清只认 PNG/JPEG。
    #[test]
    fn non_image_bytes_fail_loudly() {
        let err = decode_image(b"not an image at all").unwrap_err();
        assert!(err.message.contains("PNG and JPEG"), "{}", err.message);
    }

    /// 读数保留两位小数（线格式里是数，不是字符串）。
    #[test]
    fn milliseconds_are_rounded() {
        assert_eq!(round_ms(1.23456), 1.23);
        assert_eq!(round_ms(10.0), 10.0);
    }
}