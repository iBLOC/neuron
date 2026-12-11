//! Stage 1 —— 权重清单与**算子映射**：把四个组件的 safetensors 头读出来，
//! 逐张量归到「算子族 × candle 能不能直接用」三档里。
//!
//! 这一格回答的是「哪些部分用了现成 candle 算子、哪些要手写」——
//! 判据是**权重自己的名字与形状**（不是读文档猜的）。

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::Serialize;

/// 一件权重（= 一个档位目录里的一个组件文件）
#[derive(Debug, Clone, Serialize)]
pub struct TensorEntry {
    pub name: String,
    pub dtype: String,
    pub shape: Vec<usize>,
    pub params: f64,
}

/// 一个组件的清单
#[derive(Debug, Clone, Serialize)]
pub struct Component {
    pub name: String,
    pub file: String,
    pub bytes: u64,
    pub tensors: usize,
    pub params: f64,
    pub dtypes: Vec<String>,
    pub families: BTreeMap<String, usize>,
    pub support: BTreeMap<String, usize>,
    pub matrix: Vec<FamilyRow>,
    pub load_seconds: f64,
    pub load_ok: bool,
    pub load_error: Option<String>,
    pub rss_after_load_mb: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FamilyRow {
    pub family: String,
    pub support: String,
    pub tensors: usize,
    pub note: String,
}

/// 读 safetensors 头（只读头，不读张量本体）
pub fn read_header(path: &Path) -> std::io::Result<(Vec<TensorEntry>, Vec<String>)> {
    let mut f = File::open(path)?;
    let mut len_buf = [0u8; 8];
    f.read_exact(&mut len_buf)?;
    let hlen = u64::from_le_bytes(len_buf) as usize;
    let mut head = vec![0u8; hlen];
    f.read_exact(&mut head)?;
    let json: serde_json::Value = serde_json::from_slice(&head).map_err(std::io::Error::other)?;
    let obj = json.as_object().ok_or_else(|| std::io::Error::other("safetensors 头不是对象"))?;
    let mut out = Vec::new();
    let mut dtypes: Vec<String> = Vec::new();
    for (k, v) in obj.iter() {
        if k == "__metadata__" { continue; }
        let dtype = v["dtype"].as_str().unwrap_or("?").to_string();
        let shape: Vec<usize> = v["shape"].as_array()
            .map(|a| a.iter().map(|x| x.as_u64().unwrap_or(0) as usize).collect())
            .unwrap_or_default();
        let params: f64 = shape.iter().map(|d| *d as f64).product::<f64>().max(1.0);
        if !dtypes.contains(&dtype) { dtypes.push(dtype.clone()); }
        out.push(TensorEntry { name: k.clone(), dtype: dtype.clone(), shape, params });
    }
    dtypes.sort();
    Ok((out, dtypes))
}

/// 张量名 → （算子族, candle 支持档, 人话注解）
///
/// 支持档三档：
/// * 现成 —— candle 已有等价算子，直接拼
/// * 适配 —— candle 有算子，但形状/布局/分组语义要自己接一层
/// * 手写 —— candle 没有等价算子，必须逐字实现
pub fn classify(name: &str) -> (&'static str, &'static str, &'static str) {
    let n = name;
    if n.contains("relative_attention_bias") {
        return ("相对位置偏置", "手写", "T5 式分桶（bidirectional、32 桶、max_distance 128）");
    }
    if n.contains("pos_bias_u") || n.contains("pos_bias_v") || n.contains("linear_pos") {
        return ("Conformer 相对位置", "手写", "u/v 外积形式的相对位置编码");
    }
    if n.contains("mel_scale.fb") || n.contains("spectrogram.window") {
        return ("梅尔滤波器组", "手写", "STFT + 梅尔三角滤波器（rustfft 在仓里可用，过滤器要自己写）");
    }
    if n.contains("weight_g") || n.contains("weight_v") {
        return ("权重归一化参数", "手写", "parametrized weight-norm：g/v 两张量要合成 w");
    }
    if n.contains("timestep_embedder") {
        return ("时间步嵌入", "手写", "正弦位置编码 + 两层 MLP");
    }
    if n.contains("scale_shift_table") || n.contains("projectors") {
        return ("adaLN 调制", "适配", "shift/scale/gate 六路调制（线性层现成，组装要自己接）");
    }
    if n.contains("depth_conv") {
        return ("深度卷积", "现成", "depthwise conv1d（candle conv1d 支持 groups）");
    }
    if n.contains("dwconv") {
        return ("深度可分离卷积", "现成", "depthwise conv1d");
    }
    if n.contains("conv_inverted") {
        return ("倒残差 ConvNeXt 块", "适配", "1x1 扩缩 + 深度卷积 + 通道 LayerNorm 的组合");
    }
    if n.contains("early_conv") {
        return ("补丁嵌入卷积", "现成", "patch embed 的 conv1d");
    }
    if n.contains("conv") {
        return ("卷积", "现成", "conv1d/conv2d");
    }
    if n.contains("norm") {
        return ("归一化", "现成", "RMSNorm/LayerNorm（candle-nn 现成）");
    }
    if n.contains("to_q") || n.contains("to_k") || n.contains("to_v") || n.contains("to_out")
        || n.contains("linear_q") || n.contains("linear_k") || n.contains("linear_v") || n.contains("linear_out")
        || n.contains("add_q_proj") || n.contains("add_k_proj") || n.contains("add_v_proj") || n.contains("to_add_out")
    {
        return ("注意力投影", "现成", "线性层（RoPE 与 mask 要自己接）");
    }
    if n.contains("wi_0") || n.contains("wi_1") || n.contains("wo") || n.contains("w_1") || n.contains("w_2") {
        return ("前馈", "现成", "线性层（gelu_new/gated-gelu 现成）");
    }
    if n.contains("pwconv") {
        return ("逐点卷积", "现成", "1x1 卷积");
    }
    if n.contains("embed") || n.contains("shared") {
        return ("嵌入表", "现成", "embedding 查表");
    }
    if n.contains("final_layer") {
        return ("输出头", "现成", "线性层 + adaLN 表");
    }
    if n.contains("speaker_embedder") || n.contains("genre_embedder") || n.contains("lyric_proj") || n.contains("t_block") {
        return ("条件投影", "现成", "条件向量的线性投影");
    }
    ("其它", "现成", "未归类")
}

/// 汇总一个组件的清单
pub fn inventory(name: &str, file: &str, path: &Path) -> std::io::Result<Component> {
    let bytes = std::fs::metadata(path)?.len();
    let (tensors, dtypes) = read_header(path)?;
    let mut families: BTreeMap<String, usize> = BTreeMap::new();
    let mut support: BTreeMap<String, usize> = BTreeMap::new();
    let mut matrix_map: BTreeMap<(String, String), (usize, String)> = BTreeMap::new();
    let mut params = 0.0f64;
    for t in &tensors {
        params += t.params;
        let (fam, sup, note) = classify(&t.name);
        *families.entry(fam.to_string()).or_insert(0) += 1;
        *support.entry(sup.to_string()).or_insert(0) += 1;
        let e = matrix_map.entry((fam.to_string(), sup.to_string())).or_insert((0, note.to_string()));
        e.0 += 1;
    }
    let matrix = matrix_map.into_iter().map(|((family, support), (tensors, note))| FamilyRow { family, support, tensors, note }).collect();
    Ok(Component {
        name: name.to_string(),
        file: file.to_string(),
        bytes,
        tensors: tensors.len(),
        params,
        dtypes,
        families,
        support,
        matrix,
        load_seconds: 0.0,
        load_ok: false,
        load_error: None,
        rss_after_load_mb: 0.0,
    })
}
