//! **骨骼提取能力（pose）** —— 从图片或帧序列输出人体骨骼，**必含头与双手各 21 点**。
//!
//! 落点：与 `vision` 平级的独立能力族（设计文档 1.1/1.2）。既有的 `/v1/vision/pose`
//! 是同一件事的 COCO-17 那一面，**本模块不动它**。
//!
//! ## 线格式
//!
//! 输出逐字是《骨骼数据结构规范 v1》（`neuron.skeleton/v1`）—— 见
//! [`schema`] 与 `docs/reference/skeleton-data-spec-v1.md`。
//!
//! ## 两条 HTTP 路由
//!
//! ```text
//! POST /v1/pose/detect   图片（PNG / JPEG）→ v1 单图载荷
//! POST /v1/pose/video    帧序列（multipart 里重复 file 字段）→ v1 视频载荷
//! ```
//!
//! ⚠️ **视频这一档目前吃的是帧序列，不是 MP4 容器**：本仓没有视频解码依赖，
//! 而这一刀的硬约束是**不新增第三方依赖** ⇒ ⇒ 容器解码（H.264/MP4）停在设计层。
//! 帧序列走的是同一条 v1 视频载荷（`video` ＋ `frames[]`），`fps` 由调用方给。
//!
//! ## 权重布局
//!
//! ```text
//! <model_root>/pose/<model-id>/
//!   model.onnx        姿态图（DWPose / RTMPose 全身，SimCC 输出）
//!   detector.onnx     人体检测图（可选；没有就整图一次过）
//!   config.json       可选：I/O 名、输入尺寸、阈值（缺了走默认口径）
//!   manifest.sha256   可选：放了就逐件核对（存在 ＋ sha256）
//! ```

pub mod keypoints;
pub mod preprocess;
pub mod registry;
pub mod required;
pub mod runtime;
pub mod schema;
pub mod sha256;
pub mod simcc;
pub mod yolox;

#[cfg(feature = "ort")]
pub mod ort_runtime;

pub use keypoints::{COCO_WHOLEBODY_KEYPOINT_COUNT, Group};
pub use registry::{PoseRuntimeRegistry, RegisteredPose};
pub use runtime::{
    GroupSelection, PoseImageRequest, PoseRuntime, PoseVideoRequest, build_person, sort_persons,
};
pub use schema::{
    CONFIDENCE_THRESHOLD, Frame, GroupPoints, ImageMeta, InferenceMeta, Person, Point, SCHEMA_V1,
    SkeletonImageResponse, SkeletonVideoResponse, Source, VideoMeta,
};

#[cfg(feature = "ort")]
pub use ort_runtime::{OrtPoseRuntime, PoseModelConfig};