//! `ort-sys` 的 `OrtStatusPtr` **形状**判据（2026-12-14 这一刀）。
//!
//! ⚠ **为什么要有这条**：上游 ort-sys 2.0.0-rc.13 把 `OrtStatusPtr` 从
//! 「裸指针别名」（`pub type OrtStatusPtr = *mut OrtStatus;`）改成 **newtype**
//! （`pub struct OrtStatusPtr(pub *mut OrtStatus);`）⇒ ⇒ 旧写法
//! `status.is_null()` 直接编不过（E0599「no method named `is_null` found for
//! struct `OrtStatusPtr`」）⇒ ⇒ `src/accel.rs` 的 ORT 可用 EP 探测改走
//! `status.0.is_null()`。
//!
//! ⚠ 这条判据**钉的是上游形状**：若上游再改一次 ⇒ ⇒ 本文件**编不过**
//! （响亮地红）⇒ ⇒ 那正是要重新对着上游改 `src/accel.rs` 的时刻，
//! 而不是悄悄编过。
#![cfg(feature = "ort")]

use ort::sys::OrtStatusPtr;

/// 空状态＝成功（ONNX Runtime 的约定：**返回非空状态即失败**）。
///
/// 这一条同时钉两件事：
///   ① `OrtStatusPtr` 是 newtype ⇒ ⇒ 裸指针上的 `is_null()` **不存在**；
///   ② 判空必须走 `.0`（本仓 `src/accel.rs` 的 EP 探测就是这么写的）。
#[test]
fn null_ort_status_means_success_and_lives_in_field_zero() {
    let status = OrtStatusPtr(std::ptr::null_mut());
    assert!(status.0.is_null(), "空状态＝成功（`.0` 必须仍是可判空的裸指针）");
}
