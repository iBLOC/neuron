//! **llama.cpp 后端的进程级共享**（2026-12-12 新接 embedding 那两族时撞出来的）。
//!
//! ⚠️⚠️ **为什么必须共享** —— 绑定里的 `LlamaBackend::init()` 用的是
//! **进程级 AtomicBool**（`llama-cpp-2` 的 `llama_backend.rs`：`mark_init`
//! 用 compare_exchange）⇒ ⇒ **一个进程只能有一个后端** ⇒ ⇒ 谁先 init 谁拿到，
//! 后来的那一个直接吃 `BackendAlreadyInitialized`。
//!
//! ⚠️ **真机读数** —— 同一进程里先加载 `Qwen/Qwen3-Embedding-0.6B-GGUF`、
//! 再加载 `lainsoykaf/WeMM-Embedding-2B-GGUF` ⇒ ⇒ 第二个报
//! `llamacpp embedding backend init: BackendAlreadyInitialized`
//! ⇒ ⇒ 而错误信息还写着「后端坏了」⇒ ⇒ **真因出不了仓** ⇒ ⇒
//! 「第一个模型能用、第二个不行」⇒ ⇒ 而那正是「失败长得像成功」那一族。
//!
//! ⇒ ⇒ 这里给**全进程一份**后端（`OnceLock<Arc<LlamaBackend>>`）⇒ ⇒
//! LLM 腿与 embedding 腿**共用**它 ⇒ ⇒ 加载几个模型都行。

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use llama_cpp_2::llama_backend::LlamaBackend;

/// **进程里那唯一一份 llama.cpp 后端**。
static BACKEND: OnceLock<Arc<LlamaBackend>> = OnceLock::new();

/// **拿到那唯一一份后端**（进程级共享）—— 一次性初始化。
///
/// ⚠️ **并发下也不许把「已经有人 init 过了」当成失败** —— 那种情况下
/// `BACKEND` 里**已经有**那份了 ⇒ ⇒ 直接拿它 ⇒ ⇒ 而不是报错。
///
/// ⚠️⚠️ **竞态窗口（这条是补的）** —— 两个线程同时走到 `init()` ⇒ ⇒
/// 一个成功、另一个吃 `BackendAlreadyInitialized` ⇒ ⇒ 而**输的那个**
/// 若立刻去读 `BACKEND`，**赢家可能还没写进去** ⇒ ⇒ 就会把「别人抢先了」
/// 误报成「后端坏了」⇒ ⇒ 所以这里**等一小会儿**再读 `BACKEND`。
pub fn shared_backend() -> Result<Arc<LlamaBackend>, String> {
    // ⚠️ **先取已有的** —— 已经有人 init 过就直接拿（一条进程只能有一份）。
    if let Some(existing) = BACKEND.get() {
        return Ok(existing.clone());
    }
    match LlamaBackend::init() {
        Ok(backend) => {
            let shared = Arc::new(backend);
            // ⚠️ **竞态下可能已经被别人 set 过** ⇒ ⇒ 谁的都无所谓（都是同一份
            // 进程级后端）⇒ ⇒ 取回 `BACKEND` 里那份。
            let _ = BACKEND.set(shared.clone());
            Ok(BACKEND.get().cloned().unwrap_or(shared))
        }
        Err(e) => {
            // ⚠️ **「已经有人 init 过」不是失败** —— 等赢家把结果放进
            // `BACKEND`（有界等待）⇒ ⇒ 拿到那一份 ⇒ ⇒ 而不是报错。
            for _ in 0..200 {
                if let Some(existing) = BACKEND.get() {
                    return Ok(existing.clone());
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(format!("llama-cpp-2 backend init failed: {e}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **同进程连着两次拿后端 ⇒ ⇒ 拿到的是同一份**（而不是第二次 init
    /// 吃 `BackendAlreadyInitialized`）。
    ///
    /// ⚠️ **判据直指那次真机事故** —— 「第一个模型能用、第二个不行」
    /// ⇒ ⇒ 那个形状正是「失败长得像成功」那一族 ⇒ ⇒ 所以这条判据要
    /// 锁住「**第二把也是 Ok**，而且**就是同一把**」。
    #[test]
    fn test_shared_backend_hands_out_one_instance() {
        let a = shared_backend().expect("first shared_backend() must succeed");
        let b = shared_backend().expect("second shared_backend() must succeed too");
        assert!(
            Arc::ptr_eq(&a, &b),
            "shared_backend() must hand out the very same backend, not a second init"
        );
    }

    /// **并发去拿 ⇒ ⇒ 谁都不许失败**（不许把「别人抢先了」报成后端坏了）。
    ///
    /// ⚠️ **这条锁的是竞态窗口** —— 那个窗口在真机上表现为「偶发地第二个
    /// 模型起不来」⇒ ⇒ 而偶发 ⇒ ⇒ 就是最难查的那一族 ⇒ ⇒ 所以要有判据。
    #[test]
    fn test_shared_backend_survives_concurrent_callers() {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                std::thread::spawn(|| {
                    shared_backend().map(|backend| Arc::as_ptr(&backend) as usize)
                })
            })
            .collect();
        let mut ptrs = Vec::new();
        for h in handles {
            let p = h.join().expect("thread must not panic").expect("must not fail");
            ptrs.push(p);
        }
        assert!(
            ptrs.windows(2).all(|w| w[0] == w[1]),
            "every concurrent caller must get the same backend instance: {ptrs:?}"
        );
    }
}
