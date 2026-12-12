//! 归档解包：zip（nupkg 也是 zip）／ tar ／ tar.gz ／ tar.bz2。
//!
//! zip 与 tar 的容器解析、deflate 解码都在本仓自实现（见 inflate.rs）；
//! **tar.bz2 走系统 tar**（Windows 自带 bsdtar、macOS 自带 bsdtar、Linux 自带 GNU tar
//! 都支持 bzip2）⇒ ⇒ 零新增依赖；系统 tar 不可用时该条目按"该档 unavailable＋原因"处理，
//! **不影响其它档**。
//!
//! 安全：解出来的路径一律做规范化，拒绝绝对路径与 ".." 逃逸（zip slip）。

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use super::inflate::{gunzip, inflate};

/// 归档格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArchiveFormat {
    /// zip（nupkg 也是这个形状）。
    Zip,
    /// 未压缩 tar。
    Tar,
    /// tar.gz。
    TarGz,
    /// tar.bz2（走系统 tar 解）。
    TarBz2,
}

impl ArchiveFormat {
    /// 从文件名后缀猜格式（猜不到返回 None）。
    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".zip") || lower.ends_with(".nupkg") || lower.ends_with(".aar")
            || lower.ends_with(".jar") || lower.ends_with(".whl")
        {
            Some(ArchiveFormat::Zip)
        } else if lower.ends_with(".tar.bz2") || lower.ends_with(".tbz2") {
            Some(ArchiveFormat::TarBz2)
        } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
            Some(ArchiveFormat::TarGz)
        } else if lower.ends_with(".tar") {
            Some(ArchiveFormat::Tar)
        } else {
            None
        }
    }
}

/// 解包结果。
#[derive(Debug, Default)]
pub struct ExtractionReport {
    /// 解出来的文件（相对解包根）。
    pub files: Vec<String>,
    /// 解出来的字节数合计。
    pub bytes: u64,
    /// 被判定为许可文件、单独列出来的路径。
    pub license_files: Vec<String>,
}

/// 解包错误。
#[derive(Debug)]
pub struct ArchiveError(pub String);

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "archive: {}", self.0)
    }
}

impl std::error::Error for ArchiveError {}

impl From<super::inflate::InflateError> for ArchiveError {
    fn from(e: super::inflate::InflateError) -> Self {
        ArchiveError(e.0)
    }
}

fn err<T>(msg: impl Into<String>) -> Result<T, ArchiveError> {
    Err(ArchiveError(msg.into()))
}

/// 判断一个解出来的文件路径是不是许可文件（随运行物一起落盘的那类）。
pub fn is_license_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or("");
    name.contains("license")
        || name.contains("eula")
        || name.contains("thirdparty")
        || name.contains("third-party")
        || name.contains("notice")
        || name.contains("copying")
}

/// 把归档里的相对路径规范化成安全的落盘路径（拒绝绝对路径与 ".."）。
fn safe_join(root: &Path, raw: &str) -> Result<PathBuf, ArchiveError> {
    let p = Path::new(raw);
    let mut out = root.to_path_buf();
    for comp in p.components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                return err(format!("归档条目试图逃逸解包目录：{raw}"));
            }
            Component::RootDir | Component::Prefix(_) => {
                return err(format!("归档条目是绝对路径：{raw}"));
            }
        }
    }
    Ok(out)
}

/// 把归档解到 dest_dir 下。
pub fn extract(archive_path: &Path, dest_dir: &Path, format: ArchiveFormat) -> Result<ExtractionReport, ArchiveError> {
    fs::create_dir_all(dest_dir).map_err(|e| ArchiveError(format!("建解包目录失败：{e}")))?;
    match format {
        ArchiveFormat::Zip => {
            let data = fs::read(archive_path).map_err(|e| ArchiveError(format!("读归档失败：{e}")))?;
            extract_zip(&data, dest_dir)
        }
        ArchiveFormat::Tar => {
            let data = fs::read(archive_path).map_err(|e| ArchiveError(format!("读归档失败：{e}")))?;
            extract_tar(&data, dest_dir)
        }
        ArchiveFormat::TarGz => {
            let data = fs::read(archive_path).map_err(|e| ArchiveError(format!("读归档失败：{e}")))?;
            let raw = gunzip(&data)?;
            extract_tar(&raw, dest_dir)
        }
        ArchiveFormat::TarBz2 => extract_tar_bz2_with_system_tar(archive_path, dest_dir),
    }
}

// ------------------------------------------------------------------- zip

const EOCD_SIG: u32 = 0x0605_4b50;
const CEN_SIG: u32 = 0x0201_4b50;
const LOC_SIG: u32 = 0x0403_4b50;

fn rd_u16(d: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([d[off], d[off + 1]])
}

fn rd_u32(d: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([d[off], d[off + 1], d[off + 2], d[off + 3]])
}

/// zip 解包（支持 store 与 deflate 两种方法）。
pub fn extract_zip(data: &[u8], dest_dir: &Path) -> Result<ExtractionReport, ArchiveError> {
    if data.len() < 22 {
        return err("zip 数据过短");
    }
    // 倒着找 EOCD（末尾注释最长 65535 字节）。
    let mut eocd = None;
    let start = data.len().saturating_sub(66_000);
    let mut i = data.len() - 22;
    loop {
        if rd_u32(data, i) == EOCD_SIG {
            eocd = Some(i);
            break;
        }
        if i == start {
            break;
        }
        i -= 1;
    }
    let eocd = match eocd {
        Some(v) => v,
        None => return err("zip 里找不到 EOCD"),
    };
    let total = rd_u16(data, eocd + 10) as usize;
    let cd_off = rd_u32(data, eocd + 16) as usize;
    if cd_off >= data.len() {
        return err("zip 中央目录偏移越界");
    }
    let mut report = ExtractionReport::default();
    let mut p = cd_off;
    for _ in 0..total {
        if p + 46 > data.len() || rd_u32(data, p) != CEN_SIG {
            break;
        }
        let method = rd_u16(data, p + 10);
        let comp_size = rd_u32(data, p + 20) as usize;
        let uncomp_size = rd_u32(data, p + 24) as usize;
        let name_len = rd_u16(data, p + 28) as usize;
        let extra_len = rd_u16(data, p + 30) as usize;
        let comment_len = rd_u16(data, p + 32) as usize;
        let local_off = rd_u32(data, p + 42) as usize;
        let name = String::from_utf8_lossy(&data[p + 46..p + 46 + name_len]).to_string();
        p += 46 + name_len + extra_len + comment_len;

        let target = safe_join(dest_dir, &name)?;
        if name.ends_with('/') {
            fs::create_dir_all(&target).map_err(|e| ArchiveError(format!("建目录失败：{e}")))?;
            continue;
        }
        if local_off + 30 > data.len() || rd_u32(data, local_off) != LOC_SIG {
            return err(format!("zip 本地头损坏：{name}"));
        }
        let loc_name_len = rd_u16(data, local_off + 26) as usize;
        let loc_extra_len = rd_u16(data, local_off + 28) as usize;
        let data_off = local_off + 30 + loc_name_len + loc_extra_len;
        if data_off + comp_size > data.len() {
            return err(format!("zip 数据越界：{name}"));
        }
        let payload = &data[data_off..data_off + comp_size];
        let bytes = match method {
            0 => payload.to_vec(),
            8 => inflate(payload)?,
            other => return err(format!("zip 条目用了不支持的压缩方法 {other}：{name}")),
        };
        if uncomp_size != 0 && bytes.len() != uncomp_size {
            return err(format!("zip 条目解出长度不符（{}/{}）：{name}", bytes.len(), uncomp_size));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| ArchiveError(format!("建目录失败：{e}")))?;
        }
        let mut f = fs::File::create(&target).map_err(|e| ArchiveError(format!("写文件失败：{e}")))?;
        f.write_all(&bytes).map_err(|e| ArchiveError(format!("写文件失败：{e}")))?;
        report.bytes += bytes.len() as u64;
        report.files.push(name.clone());
        if is_license_path(&name) {
            report.license_files.push(name);
        }
    }
    Ok(report)
}

// ------------------------------------------------------------------- tar

fn parse_octal(field: &[u8]) -> u64 {
    let mut v: u64 = 0;
    for &b in field {
        if b == 0 || b == b' ' {
            continue;
        }
        if !(b'0'..=b'7').contains(&b) {
            break;
        }
        v = v * 8 + (b - b'0') as u64;
    }
    v
}

/// tar（ustar / GNU）解包。
pub fn extract_tar(data: &[u8], dest_dir: &Path) -> Result<ExtractionReport, ArchiveError> {
    let mut report = ExtractionReport::default();
    let mut p = 0usize;
    let mut pending_long_name: Option<String> = None;
    while p + 512 <= data.len() {
        let block = &data[p..p + 512];
        if block.iter().all(|&b| b == 0) {
            break;
        }
        let name_raw = cstr(&block[0..100]);
        let size = parse_octal(&block[124..136]) as usize;
        let typeflag = block[156];
        let magic = &block[257..263];
        let prefix = if magic.starts_with(b"ustar") {
            cstr(&block[345..500])
        } else {
            String::new()
        };
        p += 512;
        let payload_end = (p + size).min(data.len());
        let payload = &data[p..payload_end];
        p = payload_end + ((512 - size % 512) % 512);

        match typeflag {
            b'L' => {
                pending_long_name = Some(cstr(payload));
                continue;
            }
            b'x' | b'g' | b'K' => {
                continue;
            }
            _ => {}
        }
        let name = match pending_long_name.take() {
            Some(n) => n,
            None => {
                if prefix.is_empty() {
                    name_raw
                } else {
                    format!("{prefix}/{name_raw}")
                }
            }
        };
        if name.is_empty() {
            continue;
        }
        let target = safe_join(dest_dir, &name)?;
        match typeflag {
            b'5' => {
                fs::create_dir_all(&target).map_err(|e| ArchiveError(format!("建目录失败：{e}")))?;
            }
            b'0' | 0 => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|e| ArchiveError(format!("建目录失败：{e}")))?;
                }
                fs::write(&target, payload).map_err(|e| ArchiveError(format!("写文件失败：{e}")))?;
                report.bytes += payload.len() as u64;
                report.files.push(name.clone());
                if is_license_path(&name) {
                    report.license_files.push(name);
                }
            }
            _ => {
                // 符号链接 / 设备文件 / 硬链接：一律跳过（运行物里不需要，且写出来有风险）。
            }
        }
    }
    Ok(report)
}

fn cstr(field: &[u8]) -> String {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).to_string()
}

/// tar.bz2：走系统 tar（Windows/macOS 自带 bsdtar，Linux 自带 GNU tar，均支持 bzip2）。
pub fn extract_tar_bz2_with_system_tar(
    archive_path: &Path,
    dest_dir: &Path,
) -> Result<ExtractionReport, ArchiveError> {
    let mut cmd = Command::new("tar");
    cmd.arg("-xjf").arg(archive_path).arg("-C").arg(dest_dir);
    let out = match cmd.output() {
        Ok(o) => o,
        Err(e) => {
            return err(format!(
                "系统 tar 不可用，无法解 bzip2 归档（{e}）；该运行物按「该档 unavailable」处理，不影响其它档"
            ))
        }
    };
    if !out.status.success() {
        return err(format!(
            "系统 tar 解 bzip2 归档失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    // 清单由扫描目录得出（系统 tar 不回报文件列表）。
    let mut report = ExtractionReport::default();
    collect_files(dest_dir, dest_dir, &mut report)?;
    Ok(report)
}

fn collect_files(root: &Path, dir: &Path, report: &mut ExtractionReport) -> Result<(), ArchiveError> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, report)?;
        } else {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if let Ok(meta) = fs::metadata(&path) {
                report.bytes += meta.len();
            }
            report.files.push(rel.clone());
            if is_license_path(&rel) {
                report.license_files.push(rel);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_from_name() {
        assert_eq!(ArchiveFormat::from_name("a.zip"), Some(ArchiveFormat::Zip));
        assert_eq!(
            ArchiveFormat::from_name("a.nupkg"),
            Some(ArchiveFormat::Zip)
        );
        assert_eq!(
            ArchiveFormat::from_name("a.tar.bz2"),
            Some(ArchiveFormat::TarBz2)
        );
        assert_eq!(ArchiveFormat::from_name("a.tar.gz"), Some(ArchiveFormat::TarGz));
        assert_eq!(ArchiveFormat::from_name("a.bin"), None);
    }

    #[test]
    fn license_path_detection() {
        assert!(is_license_path("runtimes/win-x64/native/LICENSE"));
        assert!(is_license_path("cuda_cudart/LICENSE.txt"));
        assert!(is_license_path("ThirdPartyNotices.txt"));
        assert!(!is_license_path("runtimes/win-x64/native/onnxruntime.dll"));
    }

    #[test]
    fn safe_join_rejects_escape() {
        let root = Path::new("/tmp/x");
        assert!(safe_join(root, "../evil").is_err());
        assert!(safe_join(root, "/abs/evil").is_err());
        assert!(safe_join(root, "a/b/c").is_ok());
    }
}
