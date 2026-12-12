//! **依赖图面的判据** —— 钉住「安卓那一侧不许再有 OpenSSL」。
//!
//! # 这一格解决什么
//!
//! 安卓交叉编译曾经卡在 `openssl-sys` ⇒ ⇒ 真因是 `litert-lm` 0.1.0 的
//! reqwest 声明漏写 `default-features = false` ⇒ ⇒ 它把 `reqwest/default`
//! 拖进来 ⇒ ⇒ `default` 里带着 `default-tls` ⇒ ⇒ `native-tls` ⇒ ⇒
//! `openssl-sys` ⇒ ⇒ 而 Android 只有 BoringSSL、没有 OpenSSL。
//!
//! 上游 0.2.1 已经修好那一行 ⇒ ⇒ 升版即断。**但那一行是别人的声明** ⇒ ⇒
//! 明天有人把 `litert-lm` 降回 0.1，或者某个新 crate 又漏写
//! `default-features = false`，**这一堵墙就会悄悄回来** ⇒ ⇒
//! 门不响 ⇒ ⇒ 那就是「知道原因」的人走了、「不知道原因」的人接着撞。
//!
//! ⇒ ⇒ 所以这一格把那条依赖关系**钉在判据里**：
//!
//! · **每一条 reqwest 声明都不许带 default**（安卓那堵墙就在这一行）。
//! · **reqwest 的 feature 必须显式列全**（不许靠蹭别人的 feature 合并）。
//! · **本仓的 lock 里不许再有 openssl 那一族**（合并后的图也不许）。
//! · **`litert-lm` 的版本下限必须 ≥ 0.2**（0.1.x 那一行是漏的）。
//!
//! # 为什么读 `Cargo.lock` 而不是跑 `cargo tree`
//!
//! `cargo tree` 是**外部命令** ⇒ ⇒ 判据不该依赖它还在 PATH 上、还跑得动、
//! 还得联网 ⇒ ⇒ 而 lock 是**构建产物的事实**（它决定实际编出来的是什么）
//! ⇒ ⇒ 读它就够了 ⇒ ⇒ 而且它**离线可读** ⇒ ⇒ CI 与本机同口径。
//!
//! ⚠️ **lock 里有 `native-tls` 不一定就是安卓的问题** —— 桌面端**本来就该**
//! 有（schannel 那一族）⇒ ⇒ 所以这一格钉的是「**本仓自己那张合并后的图**」，
//! 而「安卓那张图」的读数是 `cargo tree --target`（**图级读数，不是判据**）
//! ⇒ ⇒ 两件事分开说。

use std::path::PathBuf;

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn manifest() -> String {
    let p: PathBuf = crate_root().join("Cargo.toml");
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

fn lock_text() -> String {
    let p: PathBuf = crate_root().join("Cargo.lock");
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

/// lock 里某个包**在不在** ⇒ ⇒ 查它那条条目头（`name = "x"`）。
fn lock_has_package(lock: &str, pkg: &str) -> bool {
    lock.lines().any(|l| l.trim() == format!("name = \"{pkg}\""))
}

/// 取出 manifest 里**所有** reqwest 声明行（顶层 ＋ 各个 target 段里的）。
fn reqwest_declarations(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| l.starts_with("reqwest") && l.contains('='))
        .map(str::to_string)
        .collect()
}

#[test]
fn every_reqwest_declaration_refuses_the_default_feature_set() {
    // 本仓的 reqwest 是**一行统一声明**（管所有 target）⇒ ⇒ 那一条
    // `default-features = false` 就是安卓那堵墙 ⇒ ⇒ 谁把它删了／改成 true，
    // 墙就回来 ⇒ ⇒ 门必须响。
    //
    // ⚠️ **不许只看顶层那一行** —— 将来若有人给安卓单开一段而**忘了**写
    // `default-features = false`，顶层那一行照样绿 ⇒ ⇒ 所以**每一条**声明都要查。
    let m = manifest();
    let decls = reqwest_declarations(&m);
    assert!(
        !decls.is_empty(),
        "manifest 里一条 reqwest 声明都没有 ⇒ ⇒ 那一格根本没被声明过 ⇒ ⇒ 禁"
    );

    for line in &decls {
        assert!(
            line.contains("default-features = false"),
            "每一条 reqwest 声明都必须写 `default-features = false` ⇒ ⇒ 否则 `default` \
             里的 `default-tls` 会把 native-tls／openssl-sys 拖进安卓图 ⇒ ⇒ 实测：\n{line}"
        );
        assert!(
            !line.contains("default-features = true"),
            "reqwest 声明不许写 `default-features = true` ⇒ ⇒ 同上：\n{line}"
        );
    }
}

#[test]
fn the_manifest_declares_no_android_only_reqwest_section() {
    // **这一格钉的是「不要分叉」** —— 本仓的 reqwest 一直是**一行统一声明**
    // （`default-features = false` ⇒ ⇒ 一刀切管住所有 target）。
    // ⇒ ⇒ 若有人给安卓单开一段而**漏写** `default-features = false`，
    // 上一条「每一条声明都要查」会抓到 ⇒ ⇒ 但那已经是「分叉之后」的补救。
    // ⇒ ⇒ 这一条钉的是**更前面那一格**：**别分叉** ⇒ ⇒ 统一一行最省事，
    // 也最不会漏。
    let m = manifest();
    let android_header = String::from("[target.'cfg(target_os = \"android\")'.dependencies]");
    assert!(
        !m.contains(&android_header),
        "本仓的 reqwest 是统一一行声明 ⇒ ⇒ 不要给安卓单开一段 ⇒ ⇒ \
         分叉之后多一条声明就多一个能漏掉 `default-features = false` 的地方"
    );
}

#[test]
fn the_reqwest_feature_set_is_written_out_in_full() {
    // `reqwest` 0.12 的默认 feature 集是
    //   ["default-tls", "charset", "http2", "system-proxy"]
    // 关掉默认集之后，**除 default-tls 外的那三格必须自己列全** ⇒ ⇒
    // 否则桌面端会静悄悄掉能力（HTTP/2 协商没了／环境变量代理探测没了）。
    let m = manifest();
    let line = m
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("reqwest = "))
        .expect("manifest 里没有顶层 reqwest 声明");

    for feature in ["json", "charset", "http2", "multipart", "rustls-tls", "stream", "system-proxy"] {
        assert!(
            line.contains(&format!("\"{feature}\"")),
            "顶层 reqwest 必须显式写 `{feature}` ⇒ ⇒ 不许靠蹭别人的 feature 合并 ⇒ ⇒ 实测：\n{line}"
        );
    }
}

#[test]
fn the_lock_carries_no_openssl_line() {
    // 这一条钉的是**本仓自己那张合并后的图**：本仓的 reqwest 已经
    // `default-features = false`，而桌面侧也不该再拖 openssl 进来。
    // ⚠️ 这一格是**本仓**的图 —— 兄弟仓（端脑／大脑）桌面侧**本来就该**有
    // native-tls（schannel 那一族）⇒ ⇒ 那边不适用这一条。
    let lock = lock_text();
    for pkg in ["openssl-sys", "openssl", "native-tls", "hyper-tls", "tokio-native-tls"] {
        assert!(
            !lock_has_package(&lock, pkg),
            "本仓的 Cargo.lock 里不该再有 `{pkg}` ⇒ ⇒ 说明有人又把 `reqwest/default` \
             拖回来了 ⇒ ⇒ 安卓那堵墙会悄悄回来"
        );
    }
}

#[test]
fn the_litert_lm_dependency_is_pinned_past_the_leaky_version() {
    // `litert-lm` 0.1.x 的 reqwest 漏写 `default-features = false` ⇒ ⇒
    // 0.2.0 起上游修好 ⇒ ⇒ 版本下限必须卡在 0.2。
    let m = manifest();
    let line = m
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("litert-lm = "))
        .expect("manifest 里没有 litert-lm 声明");
    assert!(
        line.contains("\"0.2\"") || line.contains("\"0.3\""),
        "litert-lm 的版本下限必须 ≥ 0.2 ⇒ ⇒ 0.1.x 的 reqwest 漏写 default-features ⇒ ⇒ \
         会把 native-tls／openssl-sys 拖回安卓图 ⇒ ⇒ 实测：\n{line}"
    );

    let lock = lock_text();
    assert!(
        lock_has_package(&lock, "litert-lm"),
        "lock 里连 litert-lm 都没有 ⇒ ⇒ 那一格根本没被测到"
    );
}
