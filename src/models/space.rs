//! **落位卷的可用空间** —— 下载前的硬判据（2026-12-17 追加要求三）。
//!
//! ## 为什么要有这一层
//!
//! ⚠️ **下载写满卷 ⇒ ⇒ 系统与别的应用一起遭殃**（Windows 上 C 盘写满 ⇒ ⇒
//! ⇒ 页面文件、临时目录、别的 App 全炸）⇒ ⇒ ⇒ 所以「能不能下」第一问
//! ⇒ ⇒ **不是**「网络通不通」，而是「**目标卷还剩多少**」⇒ ⇒ ⇒ 空间不够 ⇒
//! ⇒ ⇒ **拒绝发起**（并把「需要多少／现在多少／缺多少」说清楚）⇒ ⇒ ⇒ 客户端
//! ⇒ ⇒ 据此提示用户「清理磁盘」或「换个位置」。
//!
//! ## 口径（跨端一致 —— 两端取的是**同一个语义**）
//!
//! ⚠️ **Windows 有三个数**：总量／卷上总量／**给调用方可用**
//! （GetDiskFreeSpaceExW 的 lpFreeBytesAvailableToCaller）⇒ ⇒ 我们取
//! ⇒ ⇒ **第三个**（不含系统保留）。
//!
//! ⚠️ **Android/Linux 也有三个数**：f_blocks／f_bfree／**f_bavail**
//! （statvfs）⇒ ⇒ 我们取 ⇒ ⇒ **第三个**（**给非特权调用方可用**：不含
//! ⇒ ⇒ root 保留块）⇒ ⇒ ⇒
//!
//! ⇒ ⇒ **两端取的都是「普通用户还能写多少」** ⇒ ⇒ ⇒ 客户端**不用**做平台
//! ⇒ ⇒ 换算 ⇒ ⇒ ⇒ 同一个数字口径跨两端成立。
//!
//! ## 卷＝**目标路径所在的那个卷**
//!
//! ⚠️ **不是「随便哪个卷」** ⇒ ⇒ ⇒ 查的是**实际落位路径**（含客户端自选
//! ⇒ ⇒ 目录的情形）⇒ ⇒ ⇒ 手机上落在 /storage/emulated/0 与落在 /data
//! ⇒ ⇒ ⇒ 是**两个卷** ⇒ ⇒ ⇒ 数字不同 ⇒ ⇒ ⇒ 所以必须按**实际选定目录**算。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// ⚠️ **安全余量**（常量 —— 不许散落成魔法数）—— **512 MiB**。
///
/// ⚠️ **为什么要有** —— 写满卷会拖垮系统与别的应用 ⇒ ⇒ ⇒ 留一份余量 ⇒ ⇒
/// ⇒ 判据是「**剩余 ≥ 需要 + 余量**」⇒ ⇒ ⇒ 余量口径只此一处 ⇒ ⇒ ⇒ 契约面
/// ⇒ ⇒ 把这一格报出来 ⇒ ⇒ ⇒ 客户端也读得到。
pub const DISK_SAFETY_MARGIN_BYTES: u64 = 512 * 1024 * 1024;

/// ⚠️ **两份**（最坏情形）—— 落盘是「先写 <最终名>.part，走完再改名」⇒ ⇒
/// 暂存件与成品**同目录同卷** ⇒ ⇒ 改名**不占第二份**；⇒ ⇒ **但**「上一轮
/// 的成品还在盘上」时 ⇒ ⇒ 新旧**并存**一段 ⇒ ⇒ ⇒ 那段要**两份** ⇒ ⇒ ⇒
/// ⇒ 所以倍数**看盘上有没有旧件**（有 ⇒ 2，无 ⇒ 1）⇒ ⇒ ⇒ 不许一律按一份算。
pub const COEXISTING_COPY_FACTOR: u64 = 2;

/// 判定结论 —— **「判不了」不许当成「够」**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceVerdict {
    /// 够（剩余 ≥ 需要 ＋ 余量）。
    Sufficient,
    /// **不够** —— 缺口在 SpaceReport::gap_bytes 里。
    Insufficient,
    /// **判不了**（拿不到可用空间）—— 不许当成「够」，也不许当成「不够」。
    Unknown,
}

/// 一次空间判定的**完整报告**（客户端据此提示用户）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceReport {
    /// 查的是**哪个路径**（＝实际落位路径）。
    pub checked_path: String,
    /// 目标卷的名字（Windows 上是「C:\」那种；Unix 上是挂载点）。
    pub volume: Option<String>,
    /// 这一枚模型**要写**的字节（计划总量 ＋ 实测推荐值，取大者）。
    pub needed_bytes: u64,
    /// **同时存在几份**（1 ＝ 盘上没有旧件；2 ＝ 有旧件，新旧并存一段）。
    pub copies: u64,
    /// 安全余量（见 DISK_SAFETY_MARGIN_BYTES）。
    pub margin_bytes: u64,
    /// **需要多少**（＝ 判据的分母）。
    pub required_bytes: u64,
    /// **现在多少**（目标卷给调用方可用的字节；None ＝ 判不了）。
    pub free_bytes: Option<u64>,
    /// **缺多少**（required − free；够的时候是 0；判不了时是 None）。
    pub gap_bytes: Option<u64>,
    /// 判定结论。
    pub verdict: SpaceVerdict,
    /// 这一枚模型的**实测推荐磁盘占用**（来自资源表；None ＝ 这一枚还没测）。
    pub recommended_disk_bytes: Option<u64>,
    /// 推荐值的**出处**（None ⇒ 那一格没测 ⇒ ⇒ 空间判据退到「计划总量」）。
    pub recommended_source: Option<String>,
}

impl SpaceReport {
    /// **够不够** —— 只有 Sufficient 算够。
    pub fn is_enough(&self) -> bool {
        self.verdict == SpaceVerdict::Sufficient
    }

    /// **缺多少**（判不了时是 None）。
    pub fn gap(&self) -> Option<u64> {
        self.gap_bytes
    }

    /// ⚠️ **一句话说清**（客户端直接显示）—— 「需要多少／现在多少／缺多少」。
    pub fn describe(&self) -> String {
        let need = self.required_bytes;
        match (self.free_bytes, self.gap_bytes) {
            (Some(free), Some(gap)) if self.verdict == SpaceVerdict::Insufficient => format!(
                "insufficient disk space: need {need} B ({} B for the download + {} B safety margin), free {free} B on {}, short by {gap} B",
                self.needed_bytes.saturating_mul(self.copies),
                self.margin_bytes,
                self.volume.as_deref().unwrap_or("the target volume"),
            ),
            (Some(free), _) => format!(
                "disk space ok: need {need} B, free {free} B on {}",
                self.volume.as_deref().unwrap_or("the target volume")
            ),
            _ => format!(
                "disk space unknown: need {need} B, free space of {} could not be read",
                self.checked_path
            ),
        }
    }
}

/// **需要多少**（判据的分母）—— 计划总量 × 同时存在的份数 ＋ 安全余量。
///
/// ⚠️ **纯函数** —— 闸与单测都读这一份 ⇒ ⇒ 不许在别处再算一遍。
pub fn required_bytes(needed: u64, copies: u64) -> u64 {
    needed
        .saturating_mul(copies.max(1))
        .saturating_add(DISK_SAFETY_MARGIN_BYTES)
}

/// **判定**（纯函数）—— 返回 (结论, 需要多少, 缺多少)。
///
/// ⚠️ **判不了（free 是 None）⇒ ⇒ 结论是 Unknown** ⇒ ⇒ **不许**
/// ⇒ ⇒ 当成「够」⇒ ⇒ 也不许当成「不够」。
pub fn judge(free: Option<u64>, needed: u64, copies: u64) -> (SpaceVerdict, u64, Option<u64>) {
    let required = required_bytes(needed, copies);
    match free {
        None => (SpaceVerdict::Unknown, required, None),
        Some(free) if free < required => {
            (SpaceVerdict::Insufficient, required, Some(required - free))
        }
        Some(_) => (SpaceVerdict::Sufficient, required, Some(0)),
    }
}

/// **盘上已有多少字节**（目标目录里现在躺着的东西）—— 「旧件」判据的输入。
pub async fn existing_bytes(dest_dir: &Path) -> u64 {
    super::plan::disk::dir_bytes_now(dest_dir).await
}

/// ⚠️ **同时存在几份** —— 盘上已有旧件 ⇒ ⇒ 新旧并存一段 ⇒ ⇒ **两份**。
pub fn copies_for(existing: u64) -> u64 {
    if existing > 0 {
        COEXISTING_COPY_FACTOR
    } else {
        1
    }
}

/// **一次完整的空间判定**（下载前用）—— 输入都在这儿，判定在 judge。
///
/// ⚠️ **needed_bytes 取「计划总量」与「实测推荐值」的**大者** ⇒ ⇒ 两个
/// ⇒ ⇒ 口径都不许被绕过 ⇒ ⇒ 计划大（源上真要下的那些）就按计划算，推荐大
/// ⇒ ⇒ （实测落盘比源清单还大）就按推荐算。
pub fn assess(
    dest_dir: &Path,
    plan_total: Option<u64>,
    recommended_disk: Option<u64>,
    recommended_source: Option<String>,
    existing: u64,
    free: Option<u64>,
) -> SpaceReport {
    let needed = match (plan_total, recommended_disk) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => 0,
    };
    let copies = copies_for(existing);
    let (verdict, required, gap) = judge(free, needed, copies);
    SpaceReport {
        checked_path: dest_dir.to_string_lossy().to_string(),
        volume: volume_of(dest_dir),
        needed_bytes: needed,
        copies,
        margin_bytes: DISK_SAFETY_MARGIN_BYTES,
        required_bytes: required,
        free_bytes: free,
        gap_bytes: gap,
        verdict,
        recommended_disk_bytes: recommended_disk,
        recommended_source,
    }
}

/// **目标卷的名字** —— Windows 上是盘符；Unix 上是挂载点。
pub fn volume_of(path: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        let bytes = s.as_bytes();
        if bytes.len() >= 2 && bytes[1] == b':' {
            return Some(s[..2].to_uppercase());
        }
        // ⚠️ **卷 GUID 路径**（\\?\\Volume{…}）⇒ ⇒ 报「Volume{GUID}」这一格
        // ⇒ ⇒ 而不是空 ⇒ ⇒（客户端据此知道那是**哪个卷**）。
        if let Some(rest) = s.strip_prefix("\\\\?\\Volume{") {
            if let Some(close) = rest.find('}') {
                return Some(format!("Volume{{{}}}", &rest[..close]));
            }
        }
        return None;
    }
    #[cfg(unix)]
    {
        // ⚠️ **挂载点** —— Android/Linux 上「同一个盘」= 同一个挂载点 ⇒ ⇒
        // ⇒ 逐条读 /proc/self/mountinfo ⇒ ⇒ 取**最长**的那个前缀。
        let target = path.to_string_lossy().to_string();
        let Ok(raw) = std::fs::read_to_string("/proc/self/mountinfo") else {
            return None;
        };
        let mut best: Option<String> = None;
        for line in raw.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let Some(mount) = fields.get(5) else { continue };
            if mount.is_empty() {
                continue;
            }
            if target.starts_with(mount)
                && best.as_ref().map(|b| b.len() < mount.len()).unwrap_or(true)
            {
                best = Some(mount.to_string());
            }
        }
        return best;
    }
    #[allow(unreachable_code)]
    None
}

/// **目标路径所在卷的可用空间**（**给调用方可用**的口径 —— 见模块注释）。
///
/// ⚠️ **路径可能还不存在**（要下模型的目录还没建）⇒ ⇒ ⇒ 逐级回退到**最近
/// ⇒ ⇒ 一个存在的祖先**⇒ ⇒ ⇒ 否则 Windows 那条 API 会直接失败。
pub fn free_bytes_at(path: &Path) -> Option<u64> {
    let mut cur: Option<&Path> = Some(path);
    while let Some(p) = cur {
        if let Some(free) = free_bytes_at_existing(p) {
            return Some(free);
        }
        cur = p.parent();
    }
    None
}

/// **Windows** —— GetDiskFreeSpaceExW（取**给调用方可用**那一个）。
#[cfg(windows)]
fn free_bytes_at_existing(path: &Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let raw = path.to_string_lossy().to_string();
    // ⚠️ **\\?\\ 前缀那条路** —— 卷 GUID 路径（\\?\\Volume{…}）有时候不被
    // ⇒ ⇒ 这条 API 认 ⇒ ⇒ ⇒ 认不出来就**去掉前缀再试一次**（同一个卷）⇒ ⇒
    // ⇒ ⇒ 别因为「路径写法」就报「判不了」。
    let mut candidates: Vec<String> = Vec::new();
    if let Some(stripped) = raw.strip_prefix("\\\\?\\") {
        candidates.push(stripped.to_string());
    }
    candidates.push(raw.clone());
    for candidate in candidates {
        let mut wide: Vec<u16> = candidate.encode_utf16().collect();
        wide.push(0);
        let mut free_to_caller: u64 = 0;
        let mut total: u64 = 0;
        let mut total_free: u64 = 0;
        // ⚠️ **返回值是 BOOL**（0 ＝ 失败）⇒ ⇒ 不用把它当 bool。
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_to_caller,
                &mut total,
                &mut total_free,
            )
        };
        if ok != 0 {
            return Some(free_to_caller);
        }
    }
    None
}

/// **Unix（Linux/Android/macOS）** —— statvfs 的 f_bavail（**给非特权
/// 调用方可用**，与 Windows 的「给调用方可用」**同一语义**）。
#[cfg(unix)]
fn free_bytes_at_existing(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let bytes = path.as_os_str().as_bytes();
    let c = CString::new(bytes).ok()?;
    let mut vfs: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut vfs) };
    if rc != 0 {
        return None;
    }
    if vfs.f_frsize == 0 {
        return None;
    }
    // ⚠️ **f_bavail** ＝ 给非特权用户可用的块数 ⇒ ⇒ **不含** root 保留块
    // ⇒ ⇒ ⇒ 与 Windows 的 lpFreeBytesAvailableToCaller 同一语义。
    Some(vfs.f_bavail as u64 * vfs.f_frsize as u64)
}

#[cfg(not(any(windows, unix)))]
fn free_bytes_at_existing(_path: &Path) -> Option<u64> {
    None
}

/// **落位路径的父目录**（自选落位根时的实际目录）—— 只为测试与文档用。
pub fn parent_of(path: &Path) -> Option<PathBuf> {
    path.parent().map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **够 / 不够 / 判不了** 三格（纯函数 —— 不碰真机）。
    #[test]
    fn the_verdict_separates_enough_short_and_unknown() {
        let (v, required, gap) = judge(Some(DISK_SAFETY_MARGIN_BYTES + 1_000), 1_000, 1);
        assert_eq!(v, SpaceVerdict::Sufficient);
        assert_eq!(required, 1_000 + DISK_SAFETY_MARGIN_BYTES);
        assert_eq!(gap, Some(0));

        // ⚠️ **余量本身就要占位**（2026-12-17 实跑后补）—— 空闲 10 KB 而需要
        // 1 KB ⇒ ⇒ ⇒ 也是**不够** ⇒ ⇒ ⇒（卷只剩 10 KB 时写进去 ⇒ ⇒ ⇒
        // ⇒ ⇒ 页面文件、临时目录、别的 App 全炸）⇒ ⇒ ⇒ 余量不许被当成
        // ⇒ ⇒ ⇒ 「够」的门槛被绕过去。
        let (v, _, gap) = judge(Some(10_000), 1_000, 1);
        assert_eq!(v, SpaceVerdict::Insufficient);
        assert!(gap.is_some(), "缺口必须报出来");

        let (v, required, gap) = judge(Some(1_000), 10_000, 1);
        assert_eq!(v, SpaceVerdict::Insufficient);
        assert_eq!(gap, Some(required - 1_000));
        assert!(required > 10_000, "余量必须算进分母");

        // ⚠️ **判不了不许当成「够」**。
        let (v, _, gap) = judge(None, 10_000, 1);
        assert_eq!(v, SpaceVerdict::Unknown);
        assert_eq!(gap, None);
    }

    /// ⚠️ **两份**（旧件在盘上 ⇒ ⇒ 峰值要两份）。
    #[test]
    fn the_peak_accounts_for_a_coexisting_old_copy() {
        assert_eq!(copies_for(0), 1);
        assert_eq!(copies_for(1), COEXISTING_COPY_FACTOR);
        let one = required_bytes(1_000, 1);
        let two = required_bytes(1_000, COEXISTING_COPY_FACTOR);
        assert!(two > one, "旧件在盘上 ⇒ ⇒ 分母更大");
    }

    /// ⚠️ **缺口数字必须报出来**（客户端据此提示「清理磁盘」）。
    #[test]
    fn the_gap_is_reported_with_the_three_numbers() {
        let report = assess(
            Path::new("/models/llm/x"),
            Some(2_000_000_000),
            Some(3_000_000_000),
            Some("docs/reference/resource-measurements.md#x".to_string()),
            0,
            Some(1_000_000_000),
        );
        assert_eq!(report.verdict, SpaceVerdict::Insufficient);
        assert!(!report.is_enough());
        // ⚠️ **需要多少取大者**（实测推荐 3 GB > 计划 2 GB）。
        assert_eq!(report.needed_bytes, 3_000_000_000);
        let d = report.describe();
        assert!(d.contains("insufficient disk space"), "{d}");
        assert!(d.contains("short by"), "{d}");
    }

    /// ⚠️ **报告要能自圆其说**（够的时候也说得出三个数）。
    #[test]
    fn an_enough_report_still_carries_the_numbers() {
        let report = assess(
            Path::new("/models/llm/x"),
            Some(1_000),
            None,
            None,
            0,
            Some(u64::MAX / 2),
        );
        assert!(report.is_enough());
        assert_eq!(report.gap(), Some(0));
        assert!(report.describe().contains("disk space ok"));
    }
}
