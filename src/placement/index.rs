//! # 这一层只读**头**，不读数据
//!
//! safetensors 的布局是：8 字节小端头长度 ＋ 头 JSON ＋ 数据区。
//! 头 JSON 给出每个张量的 dtype / shape / data_offsets（相对数据区起点）。
//!
//! 这一刀要的是「**每个张量在文件里的字节区间**」⇒ ⇒ 读头就够 ⇒ ⇒
//! **不读数据区** ⇒ ⇒ 一个 1 GB 的模型，建索引只花 32 KB 的读。

use crate::placement::{PlacementError, PlacementResult};
use serde_json::Value;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// 头长度的上限（防御畸形文件）—— 真实模型的头在 32 KB 量级。
const MAX_HEADER_LEN: u64 = 256 * 1024 * 1024;

/// safetensors 的 dtype —— 本仓自有的一份。
///
/// **不与 candle 的 DType 抢面**：这一层是纯 I/O 层，不许依赖 candle
/// （candle 只在 candle feature 开着时存在，而索引这一层两种构建都要能用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DType {
    Bool,
    U8,
    I8,
    F8E5M2,
    F8E4M3,
    I16,
    U16,
    F16,
    BF16,
    I32,
    U32,
    F32,
    F64,
    I64,
    U64,
}

impl DType {
    /// safetensors 头里的拼写（与上游 safetensors crate 逐字一致）。
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "BOOL" => Self::Bool,
            "U8" => Self::U8,
            "I8" => Self::I8,
            "F8_E5M2" => Self::F8E5M2,
            "F8_E4M3" => Self::F8E4M3,
            "I16" => Self::I16,
            "U16" => Self::U16,
            "F16" => Self::F16,
            "BF16" => Self::BF16,
            "I32" => Self::I32,
            "U32" => Self::U32,
            "F32" => Self::F32,
            "F64" => Self::F64,
            "I64" => Self::I64,
            "U64" => Self::U64,
            _ => return None,
        })
    }

    pub fn size_in_bytes(self) -> usize {
        match self {
            Self::Bool | Self::U8 | Self::I8 => 1,
            Self::F8E5M2 | Self::F8E4M3 | Self::I16 | Self::U16 | Self::F16 | Self::BF16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::F64 | Self::I64 | Self::U64 => 8,
        }
    }
}

/// 一个张量在文件里的位置与形状。
#[derive(Debug, Clone)]
pub struct TensorMeta {
    pub name: String,
    pub dtype: DType,
    pub shape: Vec<usize>,
    /// 在**文件内**的绝对字节偏移（已含数据区起点）。
    pub offset: u64,
    /// 字节长度。
    pub len: u64,
}

impl TensorMeta {
    pub fn elements(&self) -> u64 {
        self.shape.iter().map(|v| *v as u64).product()
    }

    pub fn end(&self) -> u64 {
        self.offset + self.len
    }
}

/// 一个 safetensors 文件的**头索引**。
#[derive(Debug, Clone)]
pub struct WeightIndex {
    /// 索引对应的那个文件（多文件 checkpoint 时只有第一个被索引）。
    pub path: PathBuf,
    pub header_len: u64,
    /// 数据区在文件里的起点。
    pub data_start: u64,
    /// 头里的顺序（＝文件里的顺序）—— 局部性靠它。
    pub tensors: Vec<TensorMeta>,
}

impl WeightIndex {
    /// 只读头，建索引。**不读数据区。**
    pub fn open(path: &Path) -> PlacementResult<WeightIndex> {
        let mut file = File::open(path)
            .map_err(|e| PlacementError::Io(format!("open {}: {e}", path.display())))?;
        let mut len_buf = [0u8; 8];
        file.read_exact(&mut len_buf).map_err(|e| {
            PlacementError::BadHeader(format!("read header length of {}: {e}", path.display()))
        })?;
        let header_len = u64::from_le_bytes(len_buf);
        if header_len == 0 || header_len > MAX_HEADER_LEN {
            return Err(PlacementError::BadHeader(format!(
                "header length {header_len} of {} is out of range",
                path.display()
            )));
        }
        let mut header = vec![0u8; header_len as usize];
        file.read_exact(&mut header).map_err(|e| {
            PlacementError::BadHeader(format!("read header of {}: {e}", path.display()))
        })?;
        let map: serde_json::Map<String, Value> = serde_json::from_slice(&header).map_err(|e| {
            PlacementError::BadHeader(format!("parse header of {}: {e}", path.display()))
        })?;

        let data_start = 8 + header_len;
        let mut tensors = Vec::new();
        for (name, v) in map {
            // __metadata__ 是自由元数据（不是张量）。
            if name == "__metadata__" {
                continue;
            }
            let obj = v.as_object().ok_or_else(|| {
                PlacementError::BadHeader(format!("tensor {name} is not an object"))
            })?;
            let dtype_s = obj
                .get("dtype")
                .and_then(|x| x.as_str())
                .ok_or_else(|| {
                    PlacementError::BadHeader(format!("tensor {name} has no dtype field"))
                })?;
            let dtype = DType::parse(dtype_s).ok_or_else(|| {
                PlacementError::BadHeader(format!("tensor {name} has unsupported dtype {dtype_s}"))
            })?;
            let shape_arr = obj
                .get("shape")
                .and_then(|x| x.as_array())
                .ok_or_else(|| {
                    PlacementError::BadHeader(format!("tensor {name} has no shape field"))
                })?;
            let mut shape = Vec::with_capacity(shape_arr.len());
            for d in shape_arr {
                let v = d.as_u64().ok_or_else(|| {
                    PlacementError::BadHeader(format!("tensor {name} has a non-integer shape"))
                })?;
                shape.push(v as usize);
            }
            let offsets = obj
                .get("data_offsets")
                .and_then(|x| x.as_array())
                .ok_or_else(|| {
                    PlacementError::BadHeader(format!("tensor {name} has no data_offsets field"))
                })?;
            if offsets.len() != 2 {
                return Err(PlacementError::BadHeader(format!(
                    "tensor {name} has {} data_offsets",
                    offsets.len()
                )));
            }
            let start = offsets[0].as_u64().ok_or_else(|| {
                PlacementError::BadHeader(format!("tensor {name} has a bad data_offsets start"))
            })?;
            let end = offsets[1].as_u64().ok_or_else(|| {
                PlacementError::BadHeader(format!("tensor {name} has a bad data_offsets end"))
            })?;
            if end < start {
                return Err(PlacementError::BadHeader(format!(
                    "tensor {name} has inverted data_offsets"
                )));
            }
            let len = end - start;
            let expect = shape.iter().map(|v| *v as u64).product::<u64>()
                * dtype.size_in_bytes() as u64;
            if expect != len {
                return Err(PlacementError::BadHeader(format!(
                    "tensor {name}: shape/dtype imply {expect} bytes but data_offsets say {len}"
                )));
            }
            tensors.push(TensorMeta {
                name,
                dtype,
                shape,
                offset: data_start + start,
                len,
            });
        }
        if tensors.is_empty() {
            return Err(PlacementError::BadHeader(format!(
                "{} carries no tensors",
                path.display()
            )));
        }
        Ok(WeightIndex {
            path: path.to_path_buf(),
            header_len,
            data_start,
            tensors,
        })
    }

    /// 从目录里找 safetensors 并建索引。
    ///
    /// **多文件 checkpoint（分片）这一刀不支持** ⇒ ⇒ 明确报 Unsupported，
    /// 不许「只读第一个分片然后把缺张量当不存在」。
    pub fn open_dir(dir: &Path) -> PlacementResult<WeightIndex> {
        let entries = std::fs::read_dir(dir).map_err(|e| {
            PlacementError::Io(format!("read dir {}: {e}", dir.display()))
        })?;
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("safetensors"))
            .collect();
        files.sort();
        match files.len() {
            0 => Err(PlacementError::NoWeights(format!(
                "no .safetensors file in {}",
                dir.display()
            ))),
            1 => WeightIndex::open(&files[0]),
            n => Err(PlacementError::Unsupported(format!(
                "sharded checkpoint ({n} .safetensors files) is not supported by the layered \
                 placement cut; it indexes exactly one file"
            ))),
        }
    }

    pub fn get(&self, name: &str) -> Option<&TensorMeta> {
        self.tensors.iter().find(|t| t.name == name)
    }

    /// 数据区的字节总和（= 权重字节）。
    pub fn total_bytes(&self) -> u64 {
        self.tensors.iter().map(|t| t.len).sum()
    }
}
