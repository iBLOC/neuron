//! 「**下载计划**」—— 一份文件清单（路径 ＋ 字节数）＋ **落盘口径**的
//! 唯一实现。
//!
//! ## 为什么要有这一层（2026-12-05「下载要百分比／后台下载／断点续传」那一刀）
//!
//! ⚠️ **「进度条能不能算出百分比」的真问题不是前端，是「服务端知不知道总量」**。
//! 此前两个源各写各的：
//!
//! · **ModelScope 腿**：文件清单带 `Size` ⇒ 总量算得出 ⇒ 百分比算得出，
//!   也有「整文件跳过」（重试不重下）。
//! · **HuggingFace 腿**：清单只收 `path`、**把 `size` 丢了** ⇒ 总量恒
//!   `None` ⇒ **百分比永远算不出来**（界面只能显示「已收字节」）；
//!   也没有「整文件跳过」⇒ 一次重试把**整个仓**重下 ⇒ ⇒ 「断点续传」在
//!   这条腿上只成立在「同一个文件内部」，**跨文件不成立**。
//!
//! ⇒ ⇒ 同一套规则两份实现 ⇒ ⇒ 一条腿改了另一条腿没改 ⇒ ⇒ 界面上的
//! 百分比「有的源有、有的源没有」⇒ ⇒ 用户看到的现象是「有时候有进度、
//! 有时候只有字节数」。
//!
//! ## 这一层把三条口径收成**一处**
//!
//! ❶ **总量**：计划里各文件字节数之和（**过滤之后**算 ⇒ ⇒ 百分比的分母
//!    是「真要下的那些字节」，不是「仓里所有字节」）。
//! ❷ **完成度**：**盘上已有的字节**（整文件 ＋ 半截 `.part`）算作已完成
//!    ⇒ ⇒ 续传时进度**从断点接着长**，不归零。
//! ❸ **跳过**：盘上已有**同尺寸**的整文件 ⇒ 不再请求（省带宽 ＋ 不重下）。
//!
//! ## ⚠️ **过滤后的总量才作数**
//!
//! 引擎只要 `safetensors` 那一套 ⇒ ⇒ 同仓的 `pytorch_model.bin`／
//! `tf_model.h5`／`flax_model.msgpack` 不下 ⇒ ⇒ 总量**必须**按过滤后
//! 的集合算 ⇒ ⇒ 否则进度条在说假话（分母比真要下的多 4 倍 ⇒ ⇒ 永远到不了
//! 100%）。
//!
//! ## ⚠️ **远端没报 size 的文件**
//!
//! 清单里可能有一份文件**远端没给字节数**（size = 0）⇒ ⇒ 它仍然要下，
//! 但**不计入总量**（不然分母被凭空撑大）⇒ ⇒ 百分比的最后一小段可能停在
//! 99% 直到收尾那一拍跳到 100%。

use std::path::Path;

use tokio::sync::mpsc::UnboundedSender;

use super::source::{DownloadCtl, DownloadProgress};

/// 计划里的一份文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFile {
    /// 仓内相对路径（用 `/` 分隔，落地时按平台转）。
    pub path: String,
    /// 远端字节数；`0` = 远端没报（不计入总量，但仍然要下）。
    pub size: u64,
    /// **远端报来的 sha256**（小写 hex）—— `None` = 远端没报 ⇒ ⇒ 这一份
    /// **下完不校验**（但**不许**假装校验过）。
    ///
    /// ⚠️ **出处**：ModelScope 的文件清单给 `Sha256`；HuggingFace 的 tree
    /// API 给 `lfs.oid`（LFS 文件的 oid **就是** sha256）⇒ ⇒ 两腿同一
    /// 个算法、同一份语义 ⇒ ⇒ 校验面不按源分叉。
    pub sha256: Option<String>,
}

/// 一份下载计划 —— 文件清单 ＋ 总量。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadPlan {
    pub files: Vec<PlannedFile>,
}

impl DownloadPlan {
    pub fn new(mut files: Vec<PlannedFile>) -> Self {
        // 排序 ⇒ ⇒ 计划是**确定的**（重试时同一份计划 ⇒ 跳过/续传的判定
        // 逐文件一致 ⇒ ⇒ 「上次下到哪个文件」这件事在两次运行之间可比）。
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Self { files }
    }

    /// **总量**（过滤后的）—— 百分数的分母。
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// 计划里各文件的**仓内相对路径** —— 交给 CLI 时逐个传（CLI 的
    /// 位置参数就是文件列表）⇒ ⇒ CLI 也**只拉这一份计划里的东西**
    /// ⇒ ⇒ 与 HTTP 腿**同形**（此前 CLI 腿拉整个仓 ⇒ 多下 4.5 倍带宽）。
    pub fn paths(&self) -> Vec<&str> {
        self.files.iter().map(|f| f.path.as_str()).collect()
    }

    /// 按引擎偏好过滤（见 `source::filter_weight_files` 的口径）⇒ ⇒
    /// **总量按过滤后的集合重算**。
    pub fn filter_preferred(&self, preferred: &[&str]) -> DownloadPlan {
        if preferred.is_empty() {
            return self.clone();
        }
        let kept_paths = super::source::filter_weight_files(
            &self.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
            preferred,
        );
        let kept: std::collections::HashSet<String> = kept_paths.into_iter().collect();
        DownloadPlan::new(
            self.files
                .iter()
                .filter(|f| kept.contains(&f.path))
                .cloned()
                .collect(),
        )
    }

    /// ⚠️⚠️ **按「必需文件」清单过滤**（白名单）⇒ ⇒ **「43 MB」这一格
    /// 才成立**。
    ///
    /// ⚠️ **为什么在扩展名口径之后**：扩展名口径是**引擎族**的粗口径 ⇒ ⇒
    /// 对 VITS 仓**完全失效**（仓里没有 safetensors ⇒ ⇒ 走「全留」分支
    /// ⇒ ⇒ 657 MB 大件全下）⇒ ⇒ 必须有**点名**的这一层兜住。
    ///
    /// ⚠️ **两条腿共用这一处**（HTTP 腿与 CLI 腿都走
    /// [`DownloadPlan`]）⇒ ⇒ **不可能分叉** ⇒ ⇒ 进度条的分母
    /// （`total_bytes`）自动是过滤后的总量。
    ///
    /// ⚠️ **清单里没写但仓里有 ⇒ 不下**（白名单）⇒ ⇒ `.pth` 477 MB／
    /// `.far` 180 MB／fp32 `.onnx` 121 MB 三个都拉不到。
    ///
    /// ⚠️ **`None` ＝ 这一族没有清单 ⇒ ⇒ 不动**（行为不变 ⇒ ⇒ 别的模型
    /// 一行不受影响）。
    pub fn filter_required_files(&self, model_id: &str) -> DownloadPlan {
        let Some(required) = super::source::required_files_for_model(model_id) else {
            return self.clone();
        };

        let kept_paths = super::source::filter_to_required_files(
            &self.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
            required,
        );
        let kept: std::collections::HashSet<String> = kept_paths.into_iter().collect();
        DownloadPlan::new(
            self.files
                .iter()
                .filter(|f| kept.contains(&f.path))
                .cloned()
                .collect(),
        )
    }

    /// **引擎口径的两道过滤，按「清单优先」这一次序**。
    ///
    /// ⚠️ **两道过滤各管什么**（2026-12-13 Ming-3.0 那一刀**读源码核过**：
    /// 扩展名那一道的真实语义是「**剔掉同权重的替代格式**」，**不是**
    /// 「只留那套扩展名」—— 仓里没有那套时它**全留**）：
    /// · **扩展名粗口径**（`filter_weight_files`）＝ 剔掉 `pytorch_model*.bin`／
    ///   `tf_model*.h5`／`flax_model*.msgpack` 那一类**同权重替代品**；
    /// · **必需文件清单**（白名单）＝ **逐字点名要哪几件** ⇒ ⇒ 仓里没列的
    ///   **一个都不下**（Ming 那个 390 KB 的 PDF ＋ figures ＋ README 就是
    ///   这么被挡住的）。
    ///
    /// ⚠️ **为什么清单优先**：清单是**唯一**逐字点名的那一层 ⇒ ⇒ 它说了
    /// 就算 ⇒ ⇒ 这一族有清单 ⇒ ⇒ **不再过扩展名粗口径**（粗口径按**文件名**
    /// 剔替代品 ⇒ ⇒ 万一清单里有一件正叫那个名字，它会被误剔）。
    ///
    /// ⚠️ **别的族一行行为不变**：现有那几族（VITS／VAD／Qwen3-ASR／WeMM）
    /// 的白名单里**没有**替代格式那种文件名 ⇒ ⇒ 两道过滤的先后对它们
    /// **无差别**；**没有**清单的族（voxcpm 族）⇒ ⇒ 仍然只走扩展名粗口径。
    pub fn apply_engine_filters(&self, model_id: &str, preferred: &[&str]) -> DownloadPlan {
        if super::source::required_files_for_model(model_id).is_some() {
            return self.filter_required_files(model_id);
        }
        self.filter_preferred(preferred)
    }
}

/// ⚠️ **校验一份文件的 sha256**（2026-12-17 那一刀）。
///
/// ⚠️ **为什么下载链要带校验** —— 跨端下载（手机 4G／桌面宽带）中途被
/// 截断／被中间设备改过 ⇒ ⇒ 「字节数对得上」**不等于**「内容对」⇒ ⇒
/// 只有 sha256 能说清「这一份就是上游那一份」。
///
/// ⚠️ **返回 `Ok(false)` = 校验不过**（不是错误）⇒ ⇒ 调用方决定是删掉
/// 重下还是直接失败 ⇒ ⇒ **不许**把「校验不过」悄悄当成「校验通过」。
pub async fn verify_sha256(path: &std::path::Path, expected: &str) -> Result<bool, String> {
    let actual = sha256_file_off_runtime(path).await?;
    Ok(actual.eq_ignore_ascii_case(expected))
}

/// ⚠️⚠️ **摘要不许占着运行时的工作线程**（2026-12-19「桌面端看不到进度」
/// 那一刀实测出来的）——
///
/// ⚠️ **症状**：1.4 GB 的权重在下完那一刻，客户端的百分比**冻在 99.06%**
/// ⇒ ⇒ 整整 **196 秒**（真机读数，调试档）那一格里**什么都不动** ⇒ ⇒
/// ⇒ 而「校验中」那一档**客户端又没画** ⇒ ⇒ ⇒ 用户看到的是「进度条卡死」
/// ⇒ ⇒ ⇒ 而服务端那一刻**正占着运行时的一个工作线程**算 sha256 ⇒ ⇒ ⇒
/// ⇒ 那一格里 HTTP 面与进度消费者都排在它后面 ⇒ ⇒ ⇒ 「进度面被卡住」
/// ⇒ ⇒ ⇒ 不只是慢，是**整张面停摆**。
///
/// ⚠️ **实测**：sha256 是**同步阻塞**的算术（本仓自己实现的那一份）⇒ ⇒
/// ⇒ 调试档 ~7 MB/s ⇒ ⇒ 1.4 GB ≈ 200 s ⇒ ⇒ ⇒ 那一档整台 neuron's
/// ⇒ ⇒ 运行时都被它占住 ⇒ ⇒ ⇒ **挪到阻塞线程池上**（`spawn_blocking`）
/// ⇒ ⇒ ⇒ 运行时**不被占住** ⇒ ⇒ ⇒ 进度面照常答、进度事件照常落表。
///
/// ⚠️ **不许改摘要算法** —— 挪的是**跑它的地方**，不是**怎么算** ⇒ ⇒
/// ⇒ 校验结论一个字节都不许变。
pub async fn sha256_file_off_runtime(path: &std::path::Path) -> Result<String, String> {
    let p = path.to_path_buf();
    tokio::task::spawn_blocking(move || crate::runtime_artifacts::hash::sha256_file(&p))
        .await
        .map_err(|e| format!("failed to hash {}: {e}", path.display()))?
        .map_err(|e| format!("failed to hash {}: {e}", path.display()))
}

/// 落盘口径 —— 三个判定共用一份实现。
pub mod disk {
    use super::super::resumable::part_path_for;
    use std::path::Path;

    /// 盘上已有**同尺寸的整文件**？⇒ ⇒ 这一份不用再下了。
    ///
    /// ⚠️ `size == 0`（远端没报尺寸）⇒ ⇒ **不判**（判不了就是判不了 ⇒
    /// ⇒ 宁可重下一次，也不要把「半个文件」当「完整的」）。
    pub async fn is_complete(dest: &Path, size: u64) -> bool {
        if size == 0 {
            return false;
        }
        match tokio::fs::metadata(dest).await {
            Ok(meta) => meta.len() == size,
            Err(_) => false,
        }
    }

    /// 半截（`.part`）的字节数 —— **续传的起点**。
    pub async fn partial_bytes(dest: &Path) -> u64 {
        match tokio::fs::metadata(part_path_for(dest)).await {
            Ok(meta) => meta.len(),
            Err(_) => 0,
        }
    }

    /// **CLI 那条腿的「盘上字节」**（分子）—— 返回 (已落字节, 半截字节)。
    ///
    /// ⚠️ **一次遍历算两段**（完整文件 ＋ 半截）⇒ ⇒ 不为每个文件重扫盘。
    ///
    /// ⚠️ **完整文件按清单尺寸封顶** ⇒ ⇒ 分子**永不超过分母**。
    ///
    /// ⚠️ **尾部匹配** ⇒ ⇒ CLI 可能把仓名也带进目录
    /// （`<dest>/<repo>/<path>`）⇒ ⇒ 只认相对路径的尾部。
    ///
    /// ⚠️ **半截按 `.incomplete` 后缀收** —— CLI 把半截写成
    /// `<dest>/.cache/huggingface/download/<hash>.<etag>.incomplete`
    /// ⇒ ⇒ 名字里**没有**原路径 ⇒ ⇒ 只能按后缀收。
    ///
    /// ⚠️ **半截的基线相减**（`baseline`）⇒ ⇒ 上一次失败留下的半截
    /// **不算**这一次的进度 ⇒ ⇒ 分子只涨不跌。
    pub async fn cli_on_disk_bytes(
        plan: &super::DownloadPlan,
        dest_dir: &Path,
        baseline: u64,
    ) -> (u64, u64) {
        let mut files: Vec<(String, u64)> = Vec::new();
        collect_files(dest_dir, "", &mut files, 0).await;

        let mut done: u64 = 0;
        let mut partial: u64 = 0;
        for file in &plan.files {
            if file.size == 0 {
                continue;
            }
            let want = file.path.replace('\\', "/");
            let mut best: u64 = 0;
            for (rel, len) in &files {
                let rl = rel.replace('\\', "/");
                if rl == want || rl.ends_with(&format!("/{want}")) {
                    best = best.max(*len);
                }
            }
            done += best.min(file.size);
        }
        for (rel, len) in &files {
            if rel.ends_with(".incomplete") {
                partial += *len;
            }
        }
        (done, partial.saturating_sub(baseline))
    }
    /// **盘上半截的字节（当下值）** —— CLI 那条腿的**基线**。
    ///
    /// ⚠️ **为什么要有基线** —— 上一次失败留下的 `.incomplete` 还在盘上
    /// ⇒ ⇒ 若不先记下当下值，那份半截会被算成「这一次下的」⇒ ⇒
    /// 分子会**凭空跳一段** ⇒ ⇒ 百分比说假话。
    /// **目录里现在有多少字节**（递归）—— 空间判据的「旧件」输入。
    ///
    /// ⚠️ **为什么要单列一个** —— 空间判据要问的是「盘上**已经**躺着多少」
    /// ⇒ ⇒ ⇒ 那个数决定「峰值要一份还是两份」（旧件在盘上 ⇒ ⇒ 新旧并存
    /// ⇒ ⇒ ⇒ 那段要两份）⇒ ⇒ ⇒ 所以它必须与「这一次的进度」**分开**算。
    pub async fn dir_bytes_now(dest_dir: &Path) -> u64 {
        let mut files: Vec<(String, u64)> = Vec::new();
        collect_files(dest_dir, "", &mut files, 0).await;
        files.iter().map(|(_, len)| *len).sum()
    }

    /// **计划里的那一份在盘上落在哪儿**（CLI 那条腿用）—— 计划路径是仓内
    /// 相对路径，CLI 可能把它放在子目录里 ⇒ ⇒ ⇒ 按**后缀**找
    /// ⇒ ⇒ ⇒ 与 `cli_on_disk_bytes` 同一把尺子 ⇒ ⇒ ⇒ 两处不会各找各的。
    pub async fn locate_plan_file(
        dest_dir: &Path,
        plan_path: &str,
    ) -> Option<std::path::PathBuf> {
        let mut files: Vec<(String, u64)> = Vec::new();
        collect_files(dest_dir, "", &mut files, 0).await;
        let want = plan_path.replace('\\', "/");
        for (rel, _) in &files {
            let rl = rel.replace('\\', "/");
            if rl == want || rl.ends_with(&format!("/{want}")) {
                return Some(dest_dir.join(rel));
            }
        }
        None
    }

    pub async fn incomplete_bytes_now(dest_dir: &Path) -> u64 {
        let mut files: Vec<(String, u64)> = Vec::new();
        collect_files(dest_dir, "", &mut files, 0).await;
        files
            .iter()
            .filter(|(rel, _)| rel.ends_with(".incomplete"))
            .map(|(_, len)| *len)
            .sum()
    }
    /// 递归列盘上文件（相对路径 ＋ 字节数）—— 深度有上限（防跑飞）。
    async fn collect_files(
        root: &Path,
        rel: &str,
        out: &mut Vec<(String, u64)>,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Ok(mut rd) = tokio::fs::read_dir(root).await else {
            return;
        };
        while let Ok(Some(entry)) = rd.next_entry().await {
            let Ok(ft) = entry.file_type().await else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".git" {
                continue;
            }
            let child_rel = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if ft.is_dir() {
                Box::pin(collect_files(&entry.path(), &child_rel, out, depth + 1)).await;
            } else if ft.is_file()
                && let Ok(meta) = entry.metadata().await
            {
                out.push((child_rel, meta.len()));
            }
        }
    }

}

/// 按计划把文件拉下来 —— **两个源共用这一份**。
///
/// ⚠️ **进度口径**（百分数的分子）：
/// `bytes_downloaded` = **盘上已经有的字节**（整文件 ＋ 半截）⇒ ⇒ 续传
/// 时进度从断点接着长 ⇒ ⇒ 界面上百分比**不归零**。
///
/// 返回值：计划里的总字节（收尾时 `bytes_downloaded == total_bytes`）。
pub async fn execute_plan<F>(
    client: &reqwest::Client,
    plan: &DownloadPlan,
    dest_dir: &Path,
    url_for: F,
    progress_tx: &UnboundedSender<DownloadProgress>,
    log_tag: &str,
    cancel: &DownloadCtl,
) -> Result<u64, String>
where
    F: Fn(&str) -> String,
{
    // ⚠️ **全名调用**（不 import）⇒ ⇒ 「续传只有一处实现」这件事在闸里
    // 能被**一个词元**钉住（`super::resumable::fetch_file_resumable(`）。

    let total = plan.total_bytes();
    let mut done: u64 = 0;

    // 开局一拍：百分比的分母先亮出来（界面不必等第一个字节）。
    let _ = progress_tx.send(DownloadProgress {
        phase: super::source::DownloadPhase::Downloading,
        file_sha256: None,
        bytes_downloaded: 0,
        total_bytes: Some(total),
        current_file: String::new(),
    });

    for file in &plan.files {
        // ⚠️ **文件间隙也看旗** —— 仓里还有没开拉的文件就别开了。
        if cancel.is_cancelled() {
            return Err(format!("download cancelled: {}", file.path));
        }

        let dest_path = dest_dir.join(&file.path);
        if let Some(parent) = dest_path.parent()
            && !parent.as_os_str().is_empty()
        {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("failed to create parent dir: {e}"))?;
        }

        // ⚠️ **整文件跳过** —— 盘上已有同尺寸的成品 ⇒ 不再请求。
        // （这一格就是「续传跨重试成立」的那一半：上一轮下完的文件不必再下。）
        //
        // ⚠️⚠️ **但「同尺寸」不等于「同一份」**（2026-12-17 那一刀）——
        // ⇒ ⇒ **跳过之前先校验 sha256** ⇒ ⇒ 校验不过 ⇒ ⇒ **删掉重下**
        // （不删 ⇒ ⇒ 下一次重试又会把它当「完整的」跳过 ⇒ ⇒ 坏文件永远
        // 赖在盘上 ⇒ ⇒ 加载面才会报「权重读不出来」⇒ ⇒ 失败长得像别的
        // 毛病）。
        if disk::is_complete(&dest_path, file.size).await {
            let mut skip = true;
            // ⚠️ **这一拍是「校验中」**（2026-12-17「进度语义要跨端一致」）——
            // 字节已在盘上，但**摘要还没验** ⇒ ⇒ 客户端那一格必须显示
            // 「校验中」而不是「下载中」⇒ ⇒ ⇒ 阶段先报出去。
            let _ = progress_tx.send(DownloadProgress {
                file_sha256: None,
                bytes_downloaded: done,
                total_bytes: Some(total),
                current_file: file.path.clone(),
                phase: super::source::DownloadPhase::Verifying,
            });
            if let Some(expected) = &file.sha256 {
                match verify_sha256(&dest_path, expected).await {
                    Ok(true) => {}
                    Ok(false) => {
                        let _ = tokio::fs::remove_file(&dest_path).await;
                        skip = false;
                    }
                    Err(e) => return Err(e),
                }
            }
            if skip {
                done += file.size;
                // ⚠️ **这一拍把摘要报出去**（2026-12-17 补）—— 上面刚验过
                // （没有摘要 ⇒ 这一份**没校验** ⇒ ⇒ ⇒ 传 None）⇒ ⇒ ⇒ 客户端
                // 的「落盘清单」才有一行能说「这一份校验了没有」⇒ ⇒ ⇒
                // ⚠️ **只在验过之后报** ⇒ ⇒ ⇒ 摘要对不上时**不报** ⇒ ⇒ ⇒
                // 那一份永远是「没校验」⇒ ⇒ ⇒ 不会把「没验过」说成「验过」。
                let _ = progress_tx.send(DownloadProgress {
                    phase: super::source::DownloadPhase::Downloading,
                    file_sha256: file.sha256.clone(),
                    bytes_downloaded: done,
                    total_bytes: Some(total),
                    current_file: file.path.clone(),
                });
                continue;
            }
        }

        // 半截续传 —— `fetch_file_resumable` 自己从 `.part` 播种游标。
        let written = super::resumable::fetch_file_resumable(
            client,
            &url_for(&file.path),
            &dest_path,
            &file.path,
            done,
            Some(total),
            progress_tx,
            log_tag,
            cancel,
        )
        .await?;
        done += written;

        // ⚠️⚠️ **下完立刻校验**（2026-12-17 那一刀）—— sha256 对不上 ⇒ ⇒
        // 这一份**不是上游那一份** ⇒ ⇒ 删掉（留着会让下一次重试把它当
        // 「完整的」跳过）⇒ ⇒ **响亮失败**，不把坏权重交给加载面。
        // ⚠️ **这一拍也是「校验中」** —— 字节下完了 ⇒ ⇒ 要对摘要 ⇒ ⇒
        // ⇒ 校验不过 ⇒ ⇒ **坏字节不许留在盘上**（删掉 ＋ 响亮失败）。
        let _ = progress_tx.send(DownloadProgress {
            file_sha256: None,
            bytes_downloaded: done,
            total_bytes: Some(total),
            current_file: file.path.clone(),
            phase: super::source::DownloadPhase::Verifying,
        });
        if let Some(expected) = &file.sha256 {
            // ⚠️ **摘要挪到阻塞线程池**（见 `sha256_file_off_runtime` 的注释）
            // ⇒ ⇒ 那一刻运行时不被占住 ⇒ ⇒ 进度面照常答、进度事件照常落表。
            let actual = sha256_file_off_runtime(&dest_path)
                .await
                .map_err(|e| format!("failed to hash {}: {e}", file.path))?;
            if !actual.eq_ignore_ascii_case(expected) {
                let _ = tokio::fs::remove_file(&dest_path).await;
                return Err(format!(
                    "checksum mismatch for {}: expected sha256 {expected}, got {actual}",
                    file.path
                ));
            }
        }
        // ⚠️ **验过之后才把摘要报出去**（2026-12-17 补）—— 这一拍之前，
        // 摘要对不上就已经 return Err 了 ⇒ ⇒ ⇒ **走到这里就是验过了**
        // ⇒ ⇒ ⇒ 客户端的「落盘清单」里这一行才敢写 verified: true
        // ⇒ ⇒ ⇒ 没有摘要的那一份传 None ⇒ ⇒ ⇒ 明说「没校验」。
        let _ = progress_tx.send(DownloadProgress {
            phase: super::source::DownloadPhase::Downloading,
            file_sha256: file.sha256.clone(),
            bytes_downloaded: done,
            total_bytes: Some(total),
            current_file: file.path.clone(),
        });
    }

    let _ = progress_tx.send(DownloadProgress {
        phase: super::source::DownloadPhase::Downloading,
        file_sha256: None,
        bytes_downloaded: done,
        total_bytes: Some(total),
        current_file: "done".to_string(),
    });

    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::mpsc;

    /// 一个只认「直来直去」的本地 HTTP 源：记录每次请求的 `Range` 头，
    /// 按请求给字节。用来把「跳过」「续传」「百分比」三格都钉住。
    struct Probe {
        addr: std::net::SocketAddr,
        hits: Arc<std::sync::atomic::AtomicUsize>,
        ranges: Arc<std::sync::Mutex<Vec<String>>>,
    }

    impl Probe {
        /// `body` = 完整内容；服务端支持 Range（回 206 ＋ 剩余字节）。
        async fn serve(body: &'static [u8]) -> Probe {
            use std::sync::atomic::{AtomicUsize, Ordering};
            use std::sync::{Arc, Mutex};

            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let hits = Arc::new(AtomicUsize::new(0));
            let ranges = Arc::new(Mutex::new(Vec::new()));
            let hits_task = hits.clone();
            let ranges_task = ranges.clone();
            tokio::spawn(async move {
                loop {
                    let Ok((mut sock, _)) = listener.accept().await else {
                        return;
                    };
                    hits_task.fetch_add(1, Ordering::SeqCst);
                    let mut buf = vec![0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    // ⚠️ **头名大小写不敏感**（reqwest 发的是小写 `range:`）
                    // ⇒ ⇒ 探针不许只认 `Range:` ⇒ ⇒ 否则「没收到 Range」
                    // 这一格会**假红**（真机读数与探针读数不是一回事）。
                    let range = req
                        .lines()
                        .find_map(|l| {
                            let (name, value) = l.split_once(':')?;
                            if name.trim().eq_ignore_ascii_case("range") {
                                Some(value.trim().to_string())
                            } else {
                                None
                            }
                        })
                        .unwrap_or_default();
                    ranges_task.lock().unwrap().push(range.clone());
                    let start: usize = range
                        .strip_prefix("bytes=")
                        .and_then(|s| s.strip_suffix('-'))
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                    let slice = &body[start.min(body.len())..];
                    let head = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                        slice.len(),
                        start,
                        start + slice.len().saturating_sub(1),
                        body.len()
                    );
                    let _ = sock.write_all(head.as_bytes()).await;
                    let _ = sock.write_all(slice).await;
                    let _ = sock.shutdown().await;
                }
            });
            Probe { addr, hits, ranges }
        }

        fn url(&self, path: &str) -> String {
            format!("http://{}/{path}", self.addr)
        }
    }

    use std::sync::Arc;

    fn plan_of(entries: &[(&str, u64)]) -> DownloadPlan {
        DownloadPlan::new(
            entries
                .iter()
                .map(|(p, s)| PlannedFile {
                    path: (*p).to_string(),
                    size: *s,
                    sha256: None,
                })
                .collect(),
        )
    }

    /// ⚠️⚠️⚠️ **「43 MB 兜底档」这一格是可证的**（2026-12-06 sherpa TTS）
    ///
    /// ⚠️ **为什么必须钉这一条**：扩展名口径对 VITS 仓**完全失效**
    /// （仓里没有 safetensors ⇒ ⇒ 走「全留」分支）⇒ ⇒ 不加这一层 ⇒ ⇒
    /// 657 MB 大件全下 ⇒ ⇒ 「43 MB」只是嘴上说说。
    ///
    /// ⚠️ **数字取自上游仓的真实字节数**（HF API 实测，不是估的）。
    #[test]
    fn the_vits_fallback_downloads_only_what_the_engine_loads() {
        // ⚠️ **上游仓里真实躺着的东西**（字节数＝HF API 实测）。
        let plan = plan_of(&[
            ("vits-aishell3.int8.onnx", 39_870_124),
            ("vits-aishell3.onnx", 121_383_104),
            ("lexicon.txt", 2_042_943),
            ("tokens.txt", 1_671),
            ("date.fst", 59_154),
            ("number.fst", 64_482),
            ("phone.fst", 88_630),
            ("new_heteronym.fst", 21_974),
            ("G_AISHELL.pth", 477_726_001),
            ("rule.far", 180_717_014),
            ("README.md", 502),
        ]);
        // ⚠️ **扩展名口径先跑**（TTS 族给的是 safetensors）⇒ ⇒ 仓里没有
        // ⇒ ⇒ 走「全留」分支 ⇒ ⇒ 657 MB —— **这正是要修的那一格**。
        let after_ext = plan.filter_preferred(&["safetensors"]);
        assert_eq!(
            after_ext.total_bytes(),
            821_975_599,
            "扩展名口径对 VITS 仓失效（仓里没有 safetensors ⇒ 全留）—— 这一格是本刀要修的病，不是本刀的读数"
        );
        // ⚠️ **再按「必需文件」清单筛** ⇒ ⇒ 只剩引擎真要的那几件。
        let filtered = after_ext.filter_required_files("csukuangfj/vits-zh-aishell3");
        let total = filtered.total_bytes();
        // ⚠️⚠️ **这就是「43 MB」那一格**（42,148,978 B ≈ 40.2 MiB ≈ 42.1 MB
        // 十进制）—— 三个大件（fp32 onnx 121 MB／.pth 477 MB／.far 180 MB）
        // **一个都没被拖下来**。
        assert_eq!(
            total,
            42_148_978,
            "只有 int8 onnx ＋ 词表 ＋ 规则 FST 该下"
        );
        assert!(
            total < 45_000_000,
            "43 MB 这一格破了：{total} B —— 有大件被拖下来了"
        );
        for banned in ["G_AISHELL.pth", "rule.far", "vits-aishell3.onnx"] {
            assert!(
                !filtered.files.iter().any(|f| f.path == banned),
                "{banned} 不该被拖下来"
            );
        }
        // ⚠️ **要的那几件一件不少**。
        for wanted in [
            "vits-aishell3.int8.onnx",
            "lexicon.txt",
            "tokens.txt",
            "date.fst",
            "number.fst",
            "phone.fst",
            "new_heteronym.fst",
        ] {
            assert!(
                filtered.files.iter().any(|f| f.path == wanted),
                "{wanted} 该在计划里"
            );
        }
    }
    /// ⚠️⚠️ **sherpa 那三族扩容之后，每一族的下载量仍然可证**（2026-12-07）
    ///
    /// ⚠️ **为什么必须逐族钉**：melo 的图叫 `model.int8.onnx`（通用名）⇒ ⇒
    /// 与 aishell3 那一族**共用过一张平表** ⇒ ⇒ 「aishell3 齐了吗」会被 melo 的
    /// 图骗过。白名单按**仓 id 尾段**匹配 ⇒ ⇒ 三族各有各的清单 ⇒ ⇒ 这一条
    /// 就是那件事的承重判据。
    ///
    /// ⚠️ **数字取自上游仓的真实字节数**（HF tree API 实测，不是估的）。
    #[test]
    fn each_new_sherpa_family_downloads_only_what_its_engine_loads() {
        // ---- melo-tts（中英双语）—— 只拉 int8，fp32 的 170 MB 不下 ----
        let melo = plan_of(&[
            ("model.int8.onnx", 53_517_430),
            ("model.onnx", 170_429_550),
            ("lexicon.txt", 6_837_671),
            ("tokens.txt", 655),
            ("date.fst", 59_154),
            ("number.fst", 64_482),
            ("phone.fst", 88_630),
            ("new_heteronym.fst", 21_974),
            ("dict/jieba.dict.utf8", 5_071_204),
            ("dict/idf.utf8", 5_998_717),
            ("README.md", 257),
        ])
        .filter_required_files("csukuangfj/vits-melo-tts-zh_en");
        assert_eq!(
            melo.total_bytes(),
            60_589_996,
            "melo 只该下 int8 图 ＋ 词表 ＋ 四个规则 FST"
        );
        for banned in ["model.onnx", "dict/jieba.dict.utf8", "dict/idf.utf8"] {
            assert!(
                !melo.files.iter().any(|f| f.path == banned),
                "{banned} 不该被拖下来（melo 那一族只吃 int8）"
            );
        }

        // ---- fanchen-C（187 说话人）—— 只有 fp32 那一份，照下 ----
        let fanchen = plan_of(&[
            ("vits-zh-hf-fanchen-C.onnx", 121_266_652),
            ("lexicon.txt", 2_457_843),
            ("tokens.txt", 331),
            ("date.fst", 59_154),
            ("number.fst", 64_482),
            ("phone.fst", 88_630),
            ("new_heteronym.fst", 21_974),
            ("dict/jieba.dict.utf8", 5_071_204),
            ("G_C.json", 5_373),
        ])
        .filter_required_files("csukuangfj/vits-zh-hf-fanchen-C");
        assert_eq!(
            fanchen.total_bytes(),
            123_959_066,
            "fanchen-C 的图 ＋ 词表 ＋ 规则 FST"
        );
        assert!(
            !fanchen.files.iter().any(|f| f.path == "dict/jieba.dict.utf8"),
            "词典树不是引擎要的（那是离线分词的素材，不进这一档）"
        );

        // ---- Silero VAD —— 只拉那一件，同仓 1.15 GB 测试媒体一个不下 ----
        let vad = plan_of(&[
            ("silero_vad.onnx", 1_807_522),
            ("silero_vad_v5.onnx", 2_313_101),
            ("Obama.mov", 564_542_082),
            ("lei-jun.mov", 411_987_432),
            ("Obama.wav", 10_695_582),
            ("jobs-at-stanford.mp4", 37_355_614),
        ])
        .filter_required_files("csukuangfj/vad");
        assert_eq!(
            vad.total_bytes(),
            1_807_522,
            "VAD 那一档只有一张图（v5 是手放时的备选，不在下载清单里）"
        );
        for banned in ["Obama.mov", "lei-jun.mov", "silero_vad_v5.onnx"] {
            assert!(
                !vad.files.iter().any(|f| f.path == banned),
                "{banned} 不该被拖下来"
            );
        }
    }

    /// ⚠️ **清单里的文件仓里没有 ⇒ 保留它**（响亮失败，不是静悄悄少一个）。
    #[test]
    fn a_manifest_file_missing_from_the_repo_is_kept_so_the_pull_fails_loudly() {
        let plan = plan_of(&[("lexicon.txt", 10)]);
        let filtered = plan.filter_required_files("csukuangfj/vits-zh-aishell3");
        assert_eq!(
            filtered.files.len(),
            1,
            "清单里的文件仓里没有 ⇒ 仍留在计划里 ⇒ ⇒ 落盘时报「缺件」而不是静悄悄少一个文件"
        );
    }
    /// ⚠️ **没有清单的模型不受影响**（行为不变 ⇒ ⇒ 别的模型一行不改）。
    #[test]
    fn models_without_a_file_manifest_are_untouched() {
        let plan = plan_of(&[("model.safetensors", 100), ("pytorch_model.bin", 250)]);
        let filtered = plan.filter_required_files("qwen3-0.6b");
        assert_eq!(filtered.total_bytes(), 350);
        assert_eq!(filtered.files.len(), 2);
    }
    /// ⚠️⚠️ **百分比要能算出来** —— 总量必须是「过滤后的计划之和」，
    /// 进度事件里 `total_bytes` 恒为它 ⇒ ⇒ 界面那格算得出百分比。
    #[tokio::test]
    async fn the_plan_carries_a_total_so_percent_is_computable() {
        let plan = plan_of(&[
            ("model.safetensors", 100),
            ("pytorch_model.bin", 250),
        ]);
        assert_eq!(plan.total_bytes(), 350);
        // 过滤后总量**重算** —— 分母不是「仓里所有字节」（否则进度条在说假话：
        // 分母比真要下的多 1.5 倍 ⇒ ⇒ 永远到不了 100%）。
        let filtered = plan.filter_preferred(&["safetensors"]);
        assert_eq!(
            filtered.total_bytes(),
            100,
            "分母必须是「过滤后真要下的那些字节」"
        );
        assert_eq!(filtered.files.len(), 1);
        assert_eq!(filtered.files[0].path, "model.safetensors");
        // ⚠️ **仓里没有引擎要的那套 ⇒ ⇒ 全留**（不许把仓拉成空目录）。
        let no_safetensors = plan_of(&[("pytorch_model.bin", 250)]);
        assert_eq!(no_safetensors.filter_preferred(&["safetensors"]).total_bytes(), 250);
    }

    /// ⚠️ **整文件跳过** —— 盘上已有同尺寸的成品 ⇒ 那一份**不再请求**
    /// ⇒ ⇒ 「续传跨重试成立」（上一轮下完的不重下）。
    #[tokio::test]
    async fn a_file_already_on_disk_is_not_requested_again() {
        static BODY: &[u8] = b"0123456789";
        let probe = Probe::serve(BODY).await;
        let dir = tempfile::TempDir::new().unwrap();
        // 盘上已有**同尺寸**的成品。
        tokio::fs::write(dir.path().join("a.bin"), BODY).await.unwrap();

        let plan = plan_of(&[("a.bin", BODY.len() as u64)]);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = probe.url("a.bin");

        let done = execute_plan(
            &client,
            &plan,
            dir.path(),
            |_| url.clone(),
            &tx,
            "neuron/test",
            &DownloadCtl::new(),
        )
        .await
        .unwrap();

        assert_eq!(done, 10, "跳过的文件也算在完成度里");
        assert_eq!(
            probe.hits.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "已完成的文件不许再发请求（否则重试＝整个仓重下）"
        );
        // 进度事件：总量恒定、分子＝盘上已有字节。
        let mut last = None;
        while let Ok(p) = rx.try_recv() {
            last = Some(p);
        }
        let p = last.expect("进度事件至少有一拍");
        assert_eq!(p.total_bytes, Some(10));
        assert_eq!(p.bytes_downloaded, 10);
    }

    /// ⚠️⚠️ **断点续传** —— 盘上有半截 `.part` ⇒ ⇒ 请求带 `Range`
    /// ⇒ ⇒ 服务端只给剩余字节 ⇒ ⇒ 落盘是**完整**内容（不是拼接坏的）。
    #[tokio::test]
    async fn a_partial_file_resumes_with_a_range_request() {
        static BODY: &[u8] = b"0123456789";
        let probe = Probe::serve(BODY).await;
        let dir = tempfile::TempDir::new().unwrap();
        // 半截：前 4 字节。
        let part = dir.path().join("a.bin.part");
        tokio::fs::write(&part, &BODY[..4]).await.unwrap();

        let plan = plan_of(&[("a.bin", BODY.len() as u64)]);
        let (tx, _rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = probe.url("a.bin");

        execute_plan(
            &client,
            &plan,
            dir.path(),
            |_| url.clone(),
            &tx,
            "neuron/test",
            &DownloadCtl::new(),
        )
        .await
        .unwrap();

        let ranges = probe.ranges.lock().unwrap().clone();
        assert_eq!(
            ranges.first().map(|s| s.as_str()),
            Some("bytes=4-"),
            "半截必须用 Range 续（否则每次重试都从头来）"
        );
        let on_disk = tokio::fs::read(dir.path().join("a.bin")).await.unwrap();
        assert_eq!(on_disk, BODY, "续传之后必须是完整内容");
    }

    /// ⚠️ **百分比单调 + 分母恒定** —— 进度事件的 `total_bytes` 全程
    /// 不变（续传时也不许变）⇒ ⇒ 界面上的百分比不会跳。
    #[tokio::test]
    async fn progress_events_keep_one_total_and_never_go_backwards() {
        static BODY: &[u8] = b"0123456789";
        let probe = Probe::serve(BODY).await;
        let dir = tempfile::TempDir::new().unwrap();
        let plan = plan_of(&[("a.bin", 10), ("b.bin", 10)]);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let client = reqwest::Client::new();
        let url = probe.url("x.bin");

        execute_plan(
            &client,
            &plan,
            dir.path(),
            |_| url.clone(),
            &tx,
            "neuron/test",
            &DownloadCtl::new(),
        )
        .await
        .unwrap();

        let mut last_bytes = 0u64;
        let mut totals = std::collections::HashSet::new();
        while let Ok(p) = rx.try_recv() {
            assert_eq!(p.total_bytes, Some(20), "分母全程恒定");
            totals.insert(p.total_bytes);
            assert!(
                p.bytes_downloaded >= last_bytes,
                "分子不许回退（回退＝进度条倒退）"
            );
            last_bytes = p.bytes_downloaded;
        }
        assert_eq!(totals.len(), 1);
        assert_eq!(last_bytes, 20, "收尾时分子＝分母");
    }

    // ── CLI 那条腿（2026-12-06「CLI 腿接计划层」那一刀）────────────
    //
    // ⚠️ **为什么 CLI 腿要单独钉** —— CLI 自报的那行进度是
    // `Fetching 10 files: 100%|██| 10/10` ⇒ ⇒ 那个 `10` 是**文件数**
    // 不是字节数 ⇒ ⇒ 旧解析把它当分母 ⇒ ⇒ **桌面端的百分比是假数据**
    // （要么 0% 要么 100%）⇒ ⇒ 所以 CLI 腿的分子/分母**不许**再来自
    // CLI 自己 ⇒ ⇒ 分母＝计划总量，分子＝**盘上事实**（这一组判据）。

    /// ⚠️ **分子＝盘上事实，且只数计划里的文件** —— 计划外的文件（CLI
    /// 整仓拉时拖下来的替代格式）**不许**进分子 ⇒ ⇒ 否则分子会超过分母。
    #[tokio::test]
    async fn cli_disk_accounting_counts_plan_files_only() {
        let dir = tempfile::TempDir::new().unwrap();
        // 计划内的完整文件 10 字节 ＋ **计划外**的文件 999 字节。
        tokio::fs::write(dir.path().join("a.bin"), vec![0u8; 10]).await.unwrap();
        tokio::fs::write(dir.path().join("extra.bin"), vec![0u8; 999]).await.unwrap();

        let plan = plan_of(&[("a.bin", 10)]);
        let (done, partial) = disk::cli_on_disk_bytes(&plan, dir.path(), 0).await;
        assert_eq!(done, 10, "计划内的完整文件算完成");
        assert_eq!(partial, 0, "没有半截就是没有");
        // ⚠️ **分子永不超过分母** —— 盘上那份比清单大（脏数据）⇒ ⇒ 封顶。
        let dir2 = tempfile::TempDir::new().unwrap();
        tokio::fs::write(dir2.path().join("b.bin"), vec![0u8; 100]).await.unwrap();
        let plan2 = plan_of(&[("b.bin", 40)]);
        let (done2, _) = disk::cli_on_disk_bytes(&plan2, dir2.path(), 0).await;
        assert_eq!(done2, 40, "分子不许超过分母（进度条不许画爆）");
    }

    /// ⚠️ **CLI 可能把仓名带进目录**（`<dest>/<repo>/<path>`）⇒ ⇒
    /// 尾匹配 ⇒ ⇒ 否则 CLI 腿的分子恒为 0 ⇒ ⇒ 百分比恒 0%。
    #[tokio::test]
    async fn cli_disk_accounting_matches_the_repo_prefixed_layout() {
        let dir = tempfile::TempDir::new().unwrap();
        let nested = dir.path().join("Qwen").join("Qwen3-0.6B");
        tokio::fs::create_dir_all(&nested).await.unwrap();
        tokio::fs::write(nested.join("model.safetensors"), vec![0u8; 20])
            .await
            .unwrap();

        let plan = plan_of(&[("model.safetensors", 20)]);
        let (done, _) = disk::cli_on_disk_bytes(&plan, dir.path(), 0).await;
        assert_eq!(done, 20, "仓名带进目录 ⇒ ⇒ 也要认（尾部匹配）");
    }

    /// ⚠️⚠️ **半截的基线相减** —— 上一次失败留下的 `.incomplete` 还在
    /// 盘上 ⇒ ⇒ 若不先记下当下值，那份半截会被算成「这一次下的」⇒ ⇒
    /// 分子会**凭空跳一段** ⇒ ⇒ 百分比说假话。
    #[tokio::test]
    async fn the_incomplete_baseline_is_subtracted_so_the_numerator_only_grows() {
        let dir = tempfile::TempDir::new().unwrap();
        let cache = dir.path().join(".cache").join("huggingface").join("download");
        tokio::fs::create_dir_all(&cache).await.unwrap();
        let half = cache.join("abc.123.incomplete");
        tokio::fs::write(&half, vec![0u8; 50]).await.unwrap();

        let plan = plan_of(&[("model.safetensors", 100)]);
        let baseline = disk::incomplete_bytes_now(dir.path()).await;
        assert_eq!(baseline, 50, "半截基线＝盘上半截的当下值");

        let (done, partial) = disk::cli_on_disk_bytes(&plan, dir.path(), baseline).await;
        assert_eq!(done, 0);
        assert_eq!(partial, 0, "上一次留下的半截不算这一次的进度");

        // 半截涨到 80 ⇒ ⇒ 分子**只涨** 30（不许跳、不许跌）。
        tokio::fs::write(&half, vec![0u8; 80]).await.unwrap();
        let (_, partial2) = disk::cli_on_disk_bytes(&plan, dir.path(), baseline).await;
        assert_eq!(partial2, 30, "分子只涨不跌");
    }

    /// ⚠️ **CLI 的位置参数＝计划里的文件** —— 逐个传 ⇒ ⇒ CLI 也只拉
    /// 引擎要的那套 ⇒ ⇒ 不再拖 4.5 倍带宽（同仓的替代权重格式）。
    #[test]
    fn the_plan_paths_are_exactly_what_the_cli_is_asked_to_fetch() {
        let plan = plan_of(&[("b.bin", 1), ("a.bin", 2)]);
        assert_eq!(
            plan.paths(),
            vec!["a.bin", "b.bin"],
            "计划是确定的（排序过）⇒ ⇒ 重试时传给 CLI 的清单一致"
        );
        // ⚠️ **过滤后**才交清单 —— 交的是「真要下的那些」。
        let filtered = plan.filter_preferred(&["safetensors"]);
        assert_eq!(filtered.paths().len(), filtered.files.len());
    }
}
