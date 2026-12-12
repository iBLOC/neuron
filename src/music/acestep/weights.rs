//! ACE-Step 四个组件共用的 safetensors 权重装载。
//!
//! 口径：
//!   * **内存映射**读头（memmap2）⇒ 不把整份文件读进内存
//!     （DiT 那份 6.6 GB；本机可用内存只有 3.4 GB ⇒ 整读必爆）。
//!   * candle 的 MmapedSafetensors::load 是**逐张量 convert + copy**
//!     ⇒ 装载期把权重一次性搬上 device，之后常驻显存。
//!   * 四个组件的权重在同一目录、文件名各不相同、**张量名互不重叠**
//!     ⇒ 用 MmapedSafetensors::multi 的 routing 表一次装载。

use std::collections::HashMap;
use std::path::PathBuf;

use candle::safetensors::MmapedSafetensors;
use candle::{DType, Device, Error, Result, Tensor};

#[derive(Clone)]
pub struct Weights {
    tensors: HashMap<String, Tensor>,
    device: Device,
}

impl Weights {
    /// 从若干 safetensors 文件装载（全部张量搬到 device）。
    ///
    /// ⚠️ **装载期一次性把 BF16 张量转成 F32**：
    /// 上游参照是 float32（TF32 全关）⇒ ⇒ 移植侧必须全程 F32 才能逐点可比。
    /// 若保留 BF16、在每次前向里现转 ⇒ ⇒ 每一步 decode 都要把 6.6 GB 的
    /// BF16 重新转一遍（还要在 device 上反复分配/释放同尺寸的 F32 缓冲）
    /// ⇒ ⇒ 实测单步 decode 18.3 s。装载期转一次之后，前向里只是克隆句柄。
    ///
    /// # Safety
    /// memmap 的安全性继承自 memmap2::MmapOptions::map。
    pub unsafe fn load(paths: &[PathBuf], device: Device) -> Result<Self> {
        let st = MmapedSafetensors::multi(paths)?;
        let mut tensors = HashMap::new();
        for (name, _) in st.tensors() {
            let t = st.load(&name, &device)?;
            let t = if t.dtype() == DType::F32 { t } else { t.to_dtype(DType::F32)? };
            tensors.insert(name, t);
        }
        Ok(Self { tensors, device })
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    pub fn has(&self, name: &str) -> bool {
        self.tensors.contains_key(name)
    }

    pub fn get(&self, name: &str) -> Result<&Tensor> {
        self.tensors
            .get(name)
            .ok_or_else(|| Error::Msg(format!("缺权重张量 {name}")))
    }

    /// 原 dtype（不转换）。
    pub fn t(&self, name: &str) -> Result<Tensor> {
        Ok(self.get(name)?.clone())
    }

    /// 取 F32 张量（全链路按 F32 跑 ⇒ 与上游 F32 参照逐点可比）。
    ///
    /// 装载期已经统一转过一次 ⇒ 这里只是克隆句柄，不再有逐次转换。
    pub fn tf32(&self, name: &str) -> Result<Tensor> {
        let t = self.get(name)?;
        if t.dtype() == DType::F32 {
            Ok(t.clone())
        } else {
            t.to_dtype(DType::F32)
        }
    }

    /// 全部张量名（排序后）——装载自检用。
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.tensors.keys().cloned().collect();
        v.sort();
        v
    }

    /// 张量总数。
    pub fn len(&self) -> usize {
        self.tensors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tensors.is_empty()
    }

    /// 复制一份，并把指定张量按系数缩放。
    ///
    /// 用途：上游的 temperature hook（output 乘 tau）是**前向钩子**，
    /// 只在那一次调用里生效；对线性层而言「输出乘 tau」等价于
    /// 「权重与偏置都乘 tau」⇒ 这里用缩放权重来复刻，而不改前向流程。
    pub fn with_scaled(&self, factors: &[(&str, f64)]) -> Result<Self> {
        let mut tensors = self.tensors.clone();
        for (name, f) in factors {
            let t = tensors
                .get(*name)
                .ok_or_else(|| Error::Msg(format!("缺权重张量 {name}")))?;
            let scaled = t.to_dtype(DType::F32)?.affine(*f, 0.0)?;
            tensors.insert((*name).to_string(), scaled);
        }
        Ok(Self { tensors, device: self.device.clone() })
    }
}
