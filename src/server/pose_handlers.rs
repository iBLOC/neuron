//! **骨骼提取的两条 HTTP 路由**（设计文档 2.1）。
//!
//! ```text
//! POST /v1/pose/detect   图片  → 规范 v1 的单图载荷
//! POST /v1/pose/video    帧序列 → 规范 v1 的视频载荷
//! ```
//!
//! 响应体**就是 v1 载荷**：HTTP 层不额外加字段。
//!
//! ⚠️ 两处与设计文档 2.1 的表单表**故意不同**（按规范 v1 裁决）：
//! 1. `confidence`：规范 5 与 14 把 0.3 定死（改阈值会改变数组里装的是什么 ⇒ ⇒
//!    主版本）⇒ ⇒ 这里**拒绝**任何不等于 0.3 的值，而不是悄悄照做；
//! 2. `include_world`：本后端是 2D 的，没有 world landmark ⇒ ⇒ 要 true 就 400，
//!    不许把「没有」伪装成「有」（规范 3：2D 后端 world 整体省略）。

use std::sync::Arc;

use axum::Json;
use axum::extract::{Multipart, State};

use crate::llm::NeuronError;
use crate::pose::{
    GroupSelection, PoseImageRequest, PoseRuntime, PoseVideoRequest, SkeletonImageResponse,
    SkeletonVideoResponse,
};
use crate::server::error::ServerError;
use crate::server::state::ServerState;

/// `POST /v1/pose/detect` —— 单图 → 骨骼。
pub async fn pose_detect(
    State(state): State<ServerState>,
    mut multipart: Multipart,
) -> Result<Json<SkeletonImageResponse>, ServerError> {
    let mut file: Option<Vec<u8>> = None;
    let mut model: Option<String> = None;
    let mut include = GroupSelection::default();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ServerError::BadRequest(format!("multipart: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "file" => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| ServerError::BadRequest(format!("file read: {e}")))?;
                if looks_like_video_container(&bytes) {
                    return Err(ServerError::BadRequest(
                        "this route takes one image; use POST /v1/pose/video with one `file` per frame for a frame sequence"
                            .to_string(),
                    ));
                }
                file = Some(bytes.to_vec());
            }
            "model" => {
                model = Some(read_text(field).await?);
            }
            "include" => {
                include = parse_include(&read_text(field).await?)?;
            }
            "confidence" => {
                reject_confidence_override(&read_text(field).await?)?;
            }
            "include_world" => {
                reject_world_request(&read_text(field).await?)?;
            }
            _ => {}
        }
    }

    let image = file.ok_or_else(|| ServerError::BadRequest("file is required".to_string()))?;
    let runtime = resolve(&state, model.as_deref()).await?;
    runtime
        .detect_image(PoseImageRequest { image, include })
        .await
        .map(Json)
        .map_err(map_pose_error)
}

/// `POST /v1/pose/video` —— 帧序列 → 逐帧骨骼。
///
/// ⚠️ **本刀吃的是帧序列，不是 MP4 容器**（见 crate::pose 的模块文档）。
pub async fn pose_video(
    State(state): State<ServerState>,
    mut multipart: Multipart,
) -> Result<Json<SkeletonVideoResponse>, ServerError> {
    let mut frames: Vec<Vec<u8>> = Vec::new();
    let mut model: Option<String> = None;
    let mut include = GroupSelection::default();
    let mut fps = 30.0f64;
    let mut frame_stride = 1u32;
    let mut max_frames = 0u32;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ServerError::BadRequest(format!("multipart: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "file" => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| ServerError::BadRequest(format!("file read: {e}")))?;
                if looks_like_video_container(&bytes) {
                    return Err(ServerError::BadRequest(
                        "video container decoding is not wired in this build (no decoder dependency); send the frames instead — repeat the `file` field once per frame, in order"
                            .to_string(),
                    ));
                }
                frames.push(bytes.to_vec());
            }
            "model" => model = Some(read_text(field).await?),
            "include" => include = parse_include(&read_text(field).await?)?,
            "confidence" => reject_confidence_override(&read_text(field).await?)?,
            "include_world" => reject_world_request(&read_text(field).await?)?,
            "fps" => {
                let text = read_text(field).await?;
                fps = text
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| ServerError::BadRequest(format!("fps is not a number: {text}")))?;
            }
            "frame_stride" => {
                let text = read_text(field).await?;
                frame_stride = text.trim().parse::<u32>().map_err(|_| {
                    ServerError::BadRequest(format!("frame_stride is not a positive integer: {text}"))
                })?;
                if frame_stride == 0 {
                    return Err(ServerError::BadRequest(
                        "frame_stride must be >= 1".to_string(),
                    ));
                }
            }
            "max_frames" => {
                let text = read_text(field).await?;
                max_frames = text.trim().parse::<u32>().map_err(|_| {
                    ServerError::BadRequest(format!("max_frames is not an integer: {text}"))
                })?;
            }
            _ => {}
        }
    }

    if frames.is_empty() {
        return Err(ServerError::BadRequest(
            "at least one `file` frame is required".to_string(),
        ));
    }
    let runtime = resolve(&state, model.as_deref()).await?;
    runtime
        .detect_video(PoseVideoRequest {
            frames,
            fps,
            frame_stride,
            max_frames,
            include,
        })
        .await
        .map(Json)
        .map_err(map_pose_error)
}

async fn read_text(field: axum::extract::multipart::Field<'_>) -> Result<String, ServerError> {
    field
        .text()
        .await
        .map_err(|e| ServerError::BadRequest(format!("field read: {e}")))
}

async fn resolve(
    state: &ServerState,
    model: Option<&str>,
) -> Result<Arc<dyn PoseRuntime>, ServerError> {
    match model.map(str::trim).filter(|m| !m.is_empty()) {
        Some(id) => state.pose_registry.runtime_for(id).await,
        None => state.pose_registry.runtime_for_default().await,
    }
    .map_err(map_pose_error)
}

fn parse_include(text: &str) -> Result<GroupSelection, ServerError> {
    GroupSelection::from_csv(text).map_err(ServerError::BadRequest)
}

/// 规范 v1 把阈值钉死在 0.3 —— 别的值一律拒绝（不悄悄照做）。
fn reject_confidence_override(text: &str) -> Result<(), ServerError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let value: f32 = trimmed
        .parse()
        .map_err(|_| ServerError::BadRequest(format!("confidence is not a number: {text}")))?;
    if (value - crate::pose::CONFIDENCE_THRESHOLD).abs() > 1e-6 {
        return Err(ServerError::BadRequest(format!(
            "neuron.skeleton/v1 pins the missing-point threshold at {}; a different value changes what the arrays contain (a major version). Drop the field, or pass {}",
            crate::pose::CONFIDENCE_THRESHOLD,
            crate::pose::CONFIDENCE_THRESHOLD
        )));
    }
    Ok(())
}

/// 2D 后端没有 world landmark —— 要它就 400（不许把「没有」说成「有」）。
fn reject_world_request(text: &str) -> Result<(), ServerError> {
    let trimmed = text.trim().to_ascii_lowercase();
    if trimmed == "true" || trimmed == "1" || trimmed == "yes" {
        return Err(ServerError::BadRequest(
            "this backend is 2D: it emits no world landmarks (wx/wy/wz are omitted per neuron.skeleton/v1 §3), so include_world=true cannot be honoured".to_string(),
        ));
    }
    Ok(())
}

/// 认得出这是视频容器（MP4 / MOV 的 `ftyp`、AVI 的 `RIFF....AVI `）。
pub(crate) fn looks_like_video_container(bytes: &[u8]) -> bool {
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        return true;
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"AVI " {
        return true;
    }
    if bytes.len() >= 8 && &bytes[0..4] == b"\x1aE\xdf\xa3" {
        // Matroska / WebM
        return true;
    }
    false
}

fn map_pose_error(e: NeuronError) -> ServerError {
    match e.error_type.as_str() {
        "invalid_request_error" | "model_not_registered" => ServerError::BadRequest(e.message),
        "not_implemented" | "not_initialized" => ServerError::NotImplemented(e.message),
        _ => ServerError::Internal(e.message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 阈值只认 0.3（规范 5 / 14）。
    #[test]
    fn confidence_is_pinned_to_the_spec_threshold() {
        assert!(reject_confidence_override("").is_ok());
        assert!(reject_confidence_override("0.3").is_ok());
        let err = reject_confidence_override("0.5").unwrap_err();
        assert!(format!("{err}").contains("0.3"), "{err}");
        assert!(reject_confidence_override("abc").is_err());
    }

    /// 2D 后端要 world ⇒ 400。
    #[test]
    fn world_landmarks_cannot_be_requested() {
        assert!(reject_world_request("false").is_ok());
        assert!(reject_world_request("").is_ok());
        assert!(reject_world_request("true").is_err());
        assert!(reject_world_request("1").is_err());
    }

    /// 容器认得出来（MP4 / AVI / MKV），好给一句人话而不是「解码失败」。
    #[test]
    fn containers_are_recognised() {
        assert!(looks_like_video_container(b"\0\0\0\x20ftypisom\0\0\0\0"));
        assert!(looks_like_video_container(b"RIFF\0\0\0\0AVI LIST"));
        assert!(looks_like_video_container(b"\x1aE\xdf\xa3\x01\0\0\0"));
        assert!(!looks_like_video_container(b"\x89PNG\r\n\x1a\n"));
        assert!(!looks_like_video_container(b"\xff\xd8\xff\xe0"));
        assert!(!looks_like_video_container(b"short"));
    }

    /// include 的解析错误必须回到 400。
    #[test]
    fn include_errors_are_bad_requests() {
        assert!(parse_include("head,feet").is_ok());
        assert!(parse_include("hands").is_err());
    }
}