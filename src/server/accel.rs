//! **加速中枢的读面 ＋ 执行面** —— 「为什么选这个后端」看得见，也**跑得出来**。
//!
//! # 这一面回答三个问题
//!
//! 1. **这台机器能走哪条加速路？** —— [`accel_match`]：七族加速工具
//!    （cuda／rocm／metal／vulkan／opencl／qnn／mtp）逐族点名，**机器侧**
//!    与 **build 侧**分开报。
//! 2. **为什么现在走的是这一档？** —— [`accel_bench_read`]：实测读数 ＋
//!    自动选优的结论（**实测**／**回落**，回落时给出真因）。
//! 3. **我自己跑一遍会怎样？** —— [`accel_bench_run`]：真跑一格，**落盘**
//!    ⇒ ⇒ 跑完的读数**立刻**变成下一次注册的依据。
//!
//! # 三条纪律
//!
//! * **两半都要说** —— 机器侧（这台机器真有吗） ＋ build 侧（这个 build 编了吗）
//!   是**两个事实** ⇒ ⇒ 机器有而 build 没编 ⇒ ⇒ **两句都在**（不许只说一半）。
//! * **量不到也是读数** —— 「跑不起来」带**真因** ⇒ ⇒ 它是**一行事实**，不是空白。
//! * **不许越权** —— 实测选出来的那条腿，这个 build 没编 ⇒ ⇒ 回落并**说真话**。

use std::collections::HashMap;

use axum::extract::Query;
use axum::Json;
use serde::Deserialize;


use super::ServerError;

/// `GET /v1/accel/match` —— **加速工具的模式匹配**读面。
///
/// ⚠ **逐族点名，不做汇总** —— 「这台机器支持哪些加速」这种汇总说法会
/// 把「机器在但 build 没编」与「机器压根没有」混成一句 ⇒ ⇒ 读者读不出
/// 到底差在哪 ⇒ ⇒ 所以**每族两半都摊开**。
pub async fn accel_match() -> Json<serde_json::Value> {
    // ⚠ **JSON 在库里拼**（[`crate::accel::patterns::match_report`]）—— 端脑
    //   那一面（`telencephalon`）也调**同一个函数** ⇒ ⇒ 两边读面**逐字同形**
    //   ⇒ ⇒ 不许在这边抄第二份。
    Json(crate::accel::patterns::match_report())
}

/// `GET /v1/accel/bench` —— **实测读数 ＋ 自动选优的结论**。
///
/// ⚠ **没点名模型 ⇒ 不给选优结论** —— 选优是**「这一枚模型」的结论** ⇒ ⇒
/// 不点名就没有「最优」可谈 ⇒ ⇒ 只把读数摊开。
pub async fn accel_bench_read(
    Query(q): Query<HashMap<String, String>>,
) -> Json<serde_json::Value> {
    // ⚠ **JSON 在库里拼**（[`crate::bench::selection::bench_report`]）—— 端脑
    //   那一面也调**同一个函数** ⇒ ⇒ 两边读面**逐字同形**。
    let model = q.get("model").cloned().unwrap_or_default();
    Json(crate::bench::selection::bench_report(Some(&model)))
}

/// `POST /v1/accel/bench` —— **真跑一格**，落盘，并把新的选优结论带回去。
///
/// ⚠ **跑完立刻落盘** ⇒ ⇒ 这一格读数**下一次注册就生效**（策略层读的就是
///   这份文件）⇒ ⇒ 「用户跑一遍 benchmark 自动选最优」这条链**在这一刀就通了**。
///
/// ⚠ **重跑替换旧读数**（同一个模型 × 引擎 × 设备档）⇒ ⇒ 不许让同一格在
///   盘上**越堆越多** ⇒ ⇒ 否则「哪一格最新」读不出来。
#[derive(Debug, Clone, Deserialize)]
pub struct BenchRunRequest {
    /// 模型 id（注册面同一口径）或权重目录的绝对路径。
    pub model: String,
    /// 引擎腿（`candle`／`mnn`／…）—— **必填** ⇒ ⇒ 不许替你挑一个。
    pub engine: Option<String>,
    /// 设备档（`cpu`／`cuda`／`nvidia`／`metal`／`apple`／`vulkan`／`auto`）。
    pub device: Option<String>,
    /// 热身次数（不计入读数；默认 1）。
    pub warmup: Option<usize>,
    /// 计量次数（默认 3）。
    pub repeats: Option<usize>,
}

pub async fn accel_bench_run(
    Json(req): Json<BenchRunRequest>,
) -> Result<Json<serde_json::Value>, ServerError> {
    // ⚠ **不许替用户挑引擎** —— 引擎必填 ⇒ ⇒ 缺了就是 400 ⇒ ⇒ 挑一个就
    //   变成「我替你决定了跑哪条腿」⇒ ⇒ 读数不是用户要的那一格。
    let engine_name = req.engine.clone().ok_or_else(|| {
        ServerError::BadRequest("要指明引擎腿（engine=candle|mnn|...）⇒ ⇒ 不许替你挑一个".into())
    })?;
    let device_label = req.device.clone().unwrap_or_default();
    let warmup = req.warmup.unwrap_or(1);
    let repeats = req.repeats.unwrap_or(3);
    // ⚠ **执行在库里**（[`crate::bench::harness::run_from_labels`]）—— 端脑那一面
    //   也调**同一个函数** ⇒ ⇒ 两边的校验与执行**不可能漂**。
    let out = crate::bench::harness::run_from_labels(
        &req.model,
        &engine_name,
        &device_label,
        warmup,
        repeats,
    )
    .await
    .map_err(|e| match e {
        crate::bench::harness::BenchRunError::BadRequest(m) => ServerError::BadRequest(m),
        crate::bench::harness::BenchRunError::NotFound(m) => ServerError::NotFound(m),
    })?;
    Ok(Json(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 读面①：**七族逐族点名，两半都在**。
    ///
    /// ⚠ **不许只说一半** —— 「这台机器支持哪些加速」这种汇总说法会把
    ///   「机器在但 build 没编」与「机器压根没有」混成一句 ⇒ ⇒ 所以判据
    ///   **逐族**查两半，并**自洽**（`matched` 必须由两半算出来）。
    #[tokio::test]
    async fn the_match_face_lists_every_family_with_both_halves() {
        let v = accel_match().await.0;
        let rows = v["patterns"]
            .as_array()
            .expect("patterns must be an array")
            .clone();
        assert_eq!(
            rows.len(),
            crate::accel::patterns::BackendPattern::ALL.len(),
            "七族都要在读面里点名，不许漏"
        );
        let mut matched_list: Vec<String> = Vec::new();
        for row in &rows {
            assert!(
                row["host"]["state"].is_string(),
                "每族都要有机器侧那一半：{row}"
            );
            assert!(
                row["leg"]["state"].is_string(),
                "每族都要有 build 侧那一半：{row}"
            );
            assert!(
                row["note"]
                    .as_str()
                    .map(|s| !s.is_empty())
                    .unwrap_or(false),
                "每族都要有一句人话（为什么匹配／为什么不匹配）：{row}"
            );
            // ⚠ **自洽** —— `matched` 必须**由两半算出来**，不许手填。
            let expect = row["host"]["state"] == "present" && row["leg"]["state"] == "compiled";
            assert_eq!(
                row["matched"].as_bool(),
                Some(expect),
                "matched 必须由两半算出来：{row}"
            );
            if expect {
                matched_list.push(row["pattern"].as_str().unwrap_or_default().to_string());
            }
        }
        let listed: Vec<String> = v["matched"]
            .as_array()
            .expect("matched must be an array")
            .iter()
            .map(|s| s.as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(
            listed, matched_list,
            "汇总那一条必须与逐族自洽（不许两处各算一遍）"
        );
    }

    /// 读面②：**「没跑过」与「跑过但全失败」必须两句话**。
    ///
    /// ⚠ 判据只看**这一枚没跑过的模型** ⇒ ⇒ 于是「没跑过」那一档的措辞
    ///   被钉住 ⇒ ⇒ 用户不会以为「跑过但全失败」还要再跑一遍。
    #[tokio::test]
    async fn the_bench_face_says_never_run_not_all_failed() {
        let model = "no-such-model-for-the-accel-face-test";
        let v = accel_bench_read(Query(HashMap::from([("model".to_string(), model.to_string())]))).await.0;
        assert_eq!(v["selection"]["kind"], "fallback");
        let reason = v["selection"]["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("没有实测读数"),
            "「没跑过」那一档必须这么说（不许与「跑过但全失败」混）；got: {reason}"
        );
        assert!(
            !reason.contains("跑过 benchmark"),
            "「没跑过」不许说成「跑过」；got: {reason}"
        );
    }

    /// 读面③：**不许替用户挑引擎**。
    #[tokio::test]
    async fn the_bench_run_face_refuses_to_choose_the_engine() {
        let req = BenchRunRequest {
            model: "whatever".to_string(),
            engine: None,
            device: None,
            warmup: None,
            repeats: None,
        };
        let err = accel_bench_run(Json(req))
            .await
            .err()
            .expect("缺引擎 ⇒ ⇒ 必须报错，不许替你挑一个");
        match err {
            ServerError::BadRequest(m) => assert!(
                m.contains("要指明引擎腿"),
                "错话要说清要什么；got: {m}"
            ),
            other => panic!("必须是 400 那一档；got: {other:?}"),
        }
    }

    /// 读面④：**认不出来的设备档不许瞎猜**。
    ///
    /// ⚠ **引擎给一个真的**（`candle`）⇒ ⇒ 否则会先撞上「引擎／stub」那一档
    ///   ⇒ ⇒ 这一条就**测不到设备档**了 ⇒ ⇒ 判据不许重叠。
    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn the_bench_run_face_rejects_an_unknown_device_tier() {
        let req = BenchRunRequest {
            model: "whatever".to_string(),
            engine: Some("candle".to_string()),
            device: Some("tpu".to_string()),
            warmup: None,
            repeats: None,
        };
        let err = accel_bench_run(Json(req))
            .await
            .err()
            .expect("认不出来的设备档 ⇒ ⇒ 必须报错");
        match err {
            ServerError::BadRequest(m) => assert!(
                m.contains("设备档认不出来"),
                "错话要点名是设备档认不出来；got: {m}"
            ),
            other => panic!("必须是 400 那一档；got: {other:?}"),
        }
    }

    /// 读面⑤：**stub 是测试专用的后端 ⇒ ⇒ 不许拿它跑实测**。
    #[tokio::test]
    async fn the_bench_run_face_refuses_the_stub_backend() {
        let req = BenchRunRequest {
            model: "whatever".to_string(),
            engine: Some("stub".to_string()),
            device: Some("cpu".to_string()),
            warmup: None,
            repeats: None,
        };
        let err = accel_bench_run(Json(req))
            .await
            .err()
            .expect("stub ⇒ ⇒ 必须报错");
        match err {
            ServerError::BadRequest(m) => assert!(
                m.contains("stub"),
                "错话要点名是 stub；got: {m}"
            ),
            other => panic!("必须是 400 那一档；got: {other:?}"),
        }
    }
}
