//! Cross-evaluation matrix: one model, one input, one row per sampler.
//!
//! The matrix has two halves:
//!
//! * the **run** — which model, which input, which solvers — needs a model
//!   and therefore lives in the entry point
//!   (`examples/sampler_matrix.rs` for the synthetic surface,
//!   `tools/acestep-candle-runner` for the real ACE-Step checkpoint);
//! * the **report** — the row, the markdown table, the JSON dump and the
//!   `[neuron:perf]` ledger line — is identical everywhere and therefore
//!   lives **here**, once.
//!
//! Two entry points writing the ledger themselves is how a perf ledger
//! starts lying: the second copy drifts, the gate still passes, and nobody
//! notices which format CI is really checking. One implementation removes
//! that failure mode.
//!
//! This module is **std-only** (no candle, no burn, no serde) so it can be
//! compiled into the neuron library, into the standalone runner crate and
//! into the test binary without dragging a backend in.

use super::kind::SamplerKind;

/// One row of the matrix: one solver, one run.
#[derive(Debug, Clone)]
pub struct Row {
    /// Which diffusion surface produced the reading.
    pub surface: String,
    /// Which solver produced the reading.
    pub sampler: String,
    /// Number of solver steps.
    pub steps: usize,
    /// Number of model evaluations the run consumed.
    pub nfe: usize,
    /// Wall-clock milliseconds of the sampling loop.
    pub wall_ms: f64,
    /// Peak resident set size of the process, MiB.
    pub peak_rss_mb: f64,
    /// Quality metric name (`rel_l2`, `corr_euler`, …).
    pub quality_metric: String,
    /// Quality metric value.
    pub quality_value: f64,
    /// The reference row this one is compared against.
    pub baseline: Option<(String, f64)>,
    /// `cpu` / `cuda`.
    pub device: String,
    /// Machine the reading was taken on.
    pub host: String,
    /// Which checkpoint / field.
    pub model: String,
    /// Which input (seed, duration, …).
    pub input: String,
    /// Free-ish label — what the quality metric is measured against
    /// (e.g. the identity of the official reference a run was compared to).
    pub tag: Option<String>,
}

impl Row {
    /// The `[neuron:perf]` single-line summary.
    ///
    /// The format is the one `scripts/perf-lint.mjs` checks; see
    /// `perf/README.md` for the field-by-field contract.
    pub fn ledger_line(&self) -> String {
        let mut line = format!(
            "[neuron:perf] surface={} sampler={} steps={} nfe={} wall_ms={:.3} peak_rss_mb={:.1} quality={}:{:.6}",
            self.surface,
            self.sampler,
            self.steps,
            self.nfe,
            self.wall_ms,
            self.peak_rss_mb,
            self.quality_metric,
            self.quality_value,
        );
        if let Some((name, value)) = &self.baseline {
            line.push_str(&format!(" baseline={name}:{value:.6}"));
        }
        line.push_str(&format!(
            " device={} host={} model={} input={}",
            self.device, self.host, self.model, self.input
        ));
        if let Some(tag) = &self.tag {
            line.push_str(&format!(" tag={tag}"));
        }
        line
    }
}

/// How the quality column of a matrix row is computed.
pub enum Quality {
    /// Error against a fixed reference vector (the closed-form solution) —
    /// a **true** error, not a proxy.
    Exact {
        /// Metric name written into the ledger (`rel_l2`).
        metric: String,
        /// The exact solution the run is compared against.
        reference: Vec<f64>,
    },
    /// Correlation against the **first** row's payload — the reference
    /// rendering. The first row scores 1.0 by definition.
    Correlation {
        /// Metric name written into the ledger (`corr_euler`).
        metric: String,
    },
}

/// What one rendered run hands back to the matrix.
pub struct Rendered {
    /// The vector the quality metric is computed on (state vector, audio).
    pub payload: Vec<f32>,
    /// Wall-clock milliseconds of the sampling loop.
    pub wall_ms: f64,
    /// Model evaluations the run consumed.
    pub nfe: usize,
}

/// Run one sampler per row and turn the runs into rows.
///
/// `render` is called once per sampler, in the order given; the first call
/// is the reference for `Quality::Correlation`.
pub fn run_matrix<F>(
    surface: &str,
    samplers: &[SamplerKind],
    steps: usize,
    device: &str,
    host: &str,
    model: &str,
    input: &str,
    tag: Option<&str>,
    quality: Quality,
    mut render: F,
) -> Result<Vec<Row>, String>
where
    F: FnMut(&SamplerKind) -> Result<Rendered, String>,
{
    let metric = match &quality {
        Quality::Exact { metric, .. } => metric.clone(),
        Quality::Correlation { metric } => metric.clone(),
    };
    let mut rows: Vec<Row> = Vec::with_capacity(samplers.len());
    let mut reference: Option<Vec<f32>> = None;

    for kind in samplers {
        let rendered = render(kind)?;
        let quality_value = match &quality {
            Quality::Exact {
                reference: exact, ..
            } => rel_l2(&rendered.payload, exact),
            Quality::Correlation { .. } => match &reference {
                Some(first) => correlation(&rendered.payload, first),
                None => 1.0,
            },
        };
        if reference.is_none() && matches!(quality, Quality::Correlation { .. }) {
            reference = Some(rendered.payload.clone());
        }
        rows.push(Row {
            surface: surface.to_string(),
            sampler: kind.as_str().to_string(),
            steps,
            nfe: rendered.nfe,
            wall_ms: rendered.wall_ms,
            peak_rss_mb: peak_rss_mb(),
            quality_metric: metric.clone(),
            quality_value,
            baseline: None,
            device: device.to_string(),
            host: host.to_string(),
            model: model.to_string(),
            input: input.to_string(),
            tag: tag.map(|t| t.to_string()),
        });
    }

    // The first row (Euler by convention) is the baseline for the others.
    if let Some(first) = rows.first() {
        let base = (first.sampler.clone(), first.quality_value);
        for row in rows.iter_mut().skip(1) {
            row.baseline = Some(base.clone());
        }
    }
    Ok(rows)
}

/// The markdown table the matrix is reported as.
pub fn markdown_table(rows: &[Row]) -> String {
    let mut out = String::new();
    out.push_str("| sampler | steps | nfe | wall_ms | peak_rss_mb | quality |\n");
    out.push_str("|---|---|---|---|---|---|\n");
    for row in rows {
        out.push_str(&format!(
            "| {} | {} | {} | {:.1} | {:.1} | {}:{:.6} |\n",
            row.sampler,
            row.steps,
            row.nfe,
            row.wall_ms,
            row.peak_rss_mb,
            row.quality_metric,
            row.quality_value
        ));
    }
    out
}

/// The JSON dump of a matrix run.
pub fn json_document(surface: &str, steps: usize, rows: &[Row]) -> String {
    let mut body = String::new();
    body.push_str("{\n");
    body.push_str(&format!("  \"surface\": \"{}\",\n", json_escape(surface)));
    body.push_str(&format!("  \"steps\": {},\n", steps));
    body.push_str("  \"rows\": [\n");
    for (index, row) in rows.iter().enumerate() {
        body.push_str("    {");
        body.push_str(&format!("\"surface\": \"{}\", ", json_escape(&row.surface)));
        body.push_str(&format!("\"sampler\": \"{}\", ", json_escape(&row.sampler)));
        body.push_str(&format!("\"steps\": {}, ", row.steps));
        body.push_str(&format!("\"nfe\": {}, ", row.nfe));
        body.push_str(&format!("\"wall_ms\": {:.3}, ", row.wall_ms));
        body.push_str(&format!("\"peak_rss_mb\": {:.1}, ", row.peak_rss_mb));
        body.push_str(&format!(
            "\"quality\": {{\"{}\": {:.6}}}, ",
            json_escape(&row.quality_metric),
            row.quality_value
        ));
        body.push_str(&format!("\"device\": \"{}\", ", json_escape(&row.device)));
        body.push_str(&format!("\"host\": \"{}\", ", json_escape(&row.host)));
        body.push_str(&format!("\"model\": \"{}\", ", json_escape(&row.model)));
        body.push_str(&format!("\"input\": \"{}\"", json_escape(&row.input)));
        body.push('}');
        if index + 1 < rows.len() {
            body.push(',');
        }
        body.push('\n');
    }
    body.push_str("  ]\n}\n");
    body
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Pearson correlation between two buffers.
pub fn correlation(a: &[f32], b: &[f32]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let ma = a[..n].iter().map(|v| *v as f64).sum::<f64>() / n as f64;
    let mb = b[..n].iter().map(|v| *v as f64).sum::<f64>() / n as f64;
    let mut sab = 0.0;
    let mut saa = 0.0;
    let mut sbb = 0.0;
    for i in 0..n {
        let da = a[i] as f64 - ma;
        let db = b[i] as f64 - mb;
        sab += da * db;
        saa += da * da;
        sbb += db * db;
    }
    if saa <= 0.0 || sbb <= 0.0 {
        return 0.0;
    }
    sab / (saa.sqrt() * sbb.sqrt())
}

/// Relative L2 error of `actual` against `expected`.
pub fn rel_l2(actual: &[f32], expected: &[f64]) -> f64 {
    let mut num = 0.0f64;
    let mut den = 0.0f64;
    for (a, e) in actual.iter().zip(expected.iter()) {
        let d = *a as f64 - e;
        num += d * d;
        den += e * e;
    }
    (num / den.max(1e-30)).sqrt()
}

/// Audio statistics: (rms, peak, non-silence ratio).
pub fn audio_stats(audio: &[f32]) -> (f64, f64, f64) {
    let mut sum = 0.0f64;
    let mut peak = 0.0f64;
    let mut nonzero = 0usize;
    for v in audio {
        sum += (*v as f64) * (*v as f64);
        peak = peak.max((*v as f64).abs());
        if v.abs() > 1e-4 {
            nonzero += 1;
        }
    }
    let rms = (sum / audio.len().max(1) as f64).sqrt();
    let non_silence = nonzero as f64 / audio.len().max(1) as f64;
    (rms, peak, non_silence)
}

/// Machine name, normalized to the token charset the ledger allows.
pub fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "unknown".to_string())
        .to_lowercase()
        .replace(
            |c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_',
            "-",
        )
}

/// Peak resident set size of this process in MiB (0 when unavailable).
///
/// The Windows implementation calls `K32GetProcessMemoryInfo` directly
/// instead of pulling a crate in: this module is shared with the standalone
/// runner crate, which does not depend on `windows-sys`.
#[cfg(target_os = "windows")]
pub fn peak_rss_mb() -> f64 {
    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(
            process: isize,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    let mut counters = ProcessMemoryCounters {
        cb: 0,
        page_fault_count: 0,
        peak_working_set_size: 0,
        working_set_size: 0,
        quota_peak_paged_pool_usage: 0,
        quota_paged_pool_usage: 0,
        quota_peak_non_paged_pool_usage: 0,
        quota_non_paged_pool_usage: 0,
        pagefile_usage: 0,
        peak_pagefile_usage: 0,
    };
    counters.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    if ok != 0 {
        counters.peak_working_set_size as f64 / (1024.0 * 1024.0)
    } else {
        0.0
    }
}

/// Peak resident set size of this process in MiB (0 when unavailable).
#[cfg(not(target_os = "windows"))]
pub fn peak_rss_mb() -> f64 {
    if let Ok(content) = std::fs::read_to_string("/proc/self/status") {
        for line in content.lines() {
            let mut parts = line.split_whitespace();
            if parts.next() == Some("VmHWM:") {
                if let Some(kb) = parts.next().and_then(|v| v.parse::<u64>().ok()) {
                    return kb as f64 / 1024.0;
                }
            }
        }
    }
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(sampler: &str, quality: f64) -> Row {
        Row {
            surface: "synthetic".to_string(),
            sampler: sampler.to_string(),
            steps: 16,
            nfe: 16,
            wall_ms: 12.5,
            peak_rss_mb: 48.2,
            quality_metric: "rel_l2".to_string(),
            quality_value: quality,
            baseline: None,
            device: "cpu".to_string(),
            host: "test-host".to_string(),
            model: "linear-field-dim8".to_string(),
            input: "seed42".to_string(),
            tag: None,
        }
    }

    #[test]
    fn ledger_line_carries_every_required_field() {
        let line = row("euler", 0.5).ledger_line();
        assert!(line.starts_with("[neuron:perf] "));
        for key in [
            "surface=",
            "sampler=",
            "steps=",
            "nfe=",
            "wall_ms=",
            "peak_rss_mb=",
            "quality=",
            "device=",
            "host=",
            "model=",
            "input=",
        ] {
            assert!(line.contains(key), "missing {key} in {line}");
        }
        assert!(line.contains("quality=rel_l2:0.500000"));
    }

    #[test]
    fn baseline_is_appended_when_present() {
        let mut r = row("heun", 0.25);
        r.baseline = Some(("euler".to_string(), 0.5));
        let line = r.ledger_line();
        assert!(line.contains("baseline=euler:0.500000"), "{line}");
    }

    #[test]
    fn correlation_of_a_buffer_with_itself_is_one() {
        let buf = vec![0.1f32, -0.4, 0.9, 0.3, -0.7];
        assert!((correlation(&buf, &buf) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn rel_l2_is_zero_for_the_exact_solution() {
        let exact = vec![1.0f64, -2.0, 0.5];
        let actual = vec![1.0f32, -2.0, 0.5];
        assert!(rel_l2(&actual, &exact) < 1e-12);
    }

    #[test]
    fn matrix_marks_the_first_row_as_the_baseline() {
        let rows = run_matrix(
            "synthetic",
            &[SamplerKind::Euler, SamplerKind::Heun],
            4,
            "cpu",
            "test-host",
            "field",
            "seed42",
            None,
            Quality::Correlation {
                metric: "corr_euler".to_string(),
            },
            |kind| {
                Ok(Rendered {
                    payload: match kind {
                        SamplerKind::Euler => vec![1.0, 2.0, 3.0],
                        _ => vec![1.0, 2.0, 3.5],
                    },
                    wall_ms: 1.0,
                    nfe: 4,
                })
            },
        )
        .expect("matrix");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].baseline, None);
        assert_eq!(rows[1].baseline.as_ref().unwrap().0, "euler");
        assert!(rows[0].quality_value == 1.0);
        assert!(rows[1].quality_value < 1.0);
    }

    #[test]
    fn json_document_is_valid_json() {
        let rows = vec![row("euler", 0.5)];
        let text = json_document("synthetic", 16, &rows);
        let parsed: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!(parsed["surface"], "synthetic");
        assert_eq!(parsed["steps"], 16);
        assert_eq!(parsed["rows"][0]["sampler"], "euler");
        // quality is a nested object {"<metric>": <value>}
        assert_eq!(parsed["rows"][0]["quality"]["rel_l2"], 0.5);
        assert_eq!(parsed["rows"][0]["nfe"], 16);
    }

    #[test]
    fn markdown_table_has_a_header_and_one_row_per_sampler() {
        let rows = vec![row("euler", 0.5), row("heun", 0.25)];
        let text = markdown_table(&rows);
        assert_eq!(text.lines().count(), 4);
        assert!(text.contains("| euler |"));
        assert!(text.contains("| heun |"));
    }
}
