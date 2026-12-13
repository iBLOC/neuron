//! The sampler registry: which solvers exist, what they cost, and which
//! surfaces they are allowed on.

/// The solvers this repo ships.
///
/// Every variant is a **flow-matching (affine) solver**: the ODE being
/// integrated is
///
/// ```text
/// dx/d(sigma) = v(x, sigma),   sigma: 1 -> 0
/// ```
///
/// which is the rectified-flow form every diffusion surface in this repo
/// actually uses (MOSS-Image, ACE-Step, Ming-3, VoxCPM).
///
/// ## Why the DPM-Solver family is *not* here
///
/// DPM-Solver++ (2M / 2S) and UniPC are exponential integrators for the
/// **EDM / VP probability-flow ODE**, whose step is multiplicative:
///
/// ```text
/// x_{i+1} = (sigma_{i+1} / sigma_i) * x_i - alpha_{i+1} * h_i * D
/// ```
///
/// with `lambda = log(alpha / sigma)`. The flow-matching ODE is
/// **affine** instead, and its exact step (for a constant velocity) is
///
/// ```text
/// x_{i+1} = x_i + (sigma_{i+1} - sigma_i) * v
/// ```
///
/// Substituting the flow-matching bridge `alpha = 1 - sigma`,
/// `D = x_0`, `d = (x - D) / sigma = v` into the DPM-Solver++ update and
/// asking "does the result equal the exact affine step?" gives
///
/// ```text
/// DPM-Solver++ 2M :  x0 * (sigma_next/sigma * (1 - sigma) + (1 - sigma_next) * h)
///                    + eps * (sigma_next - (1 - sigma_next) * h)
/// exact affine    :  x0 * (1 - sigma_next) + eps * sigma_next
/// ```
///
/// which coincide only when `h = 0`, i.e. never. **DPM-Solver++ does not
/// integrate the flow-matching ODE**; it integrates a different one. Porting
/// it verbatim onto these surfaces would silently change the ODE being
/// solved, so it is not offered as a drop-in here.
///
/// The flow-matching-native second-order solvers are the explicit Runge-Kutta
/// pair (Heun / Midpoint) and the explicit multistep pair (Adams-Bashforth 2).
/// Both are exact for the affine ODE when the velocity is constant, and both
/// are implemented here.
///
/// `Dpm2m` is still shipped, but explicitly flagged `edm_family`: it is the
/// k-diffusion DPM-Solver++(2M) update with the eps-model convention
/// (`alpha = 1`, `lambda = -ln sigma`). It is **not** enabled on the four
/// product surfaces; it exists so the cross-evaluation matrix can measure it
/// and record the verdict with numbers instead of an opinion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamplerKind {
    /// First-order explicit Euler — the incumbent on every surface.
    Euler,
    /// Second-order explicit RK2, trapezoid (predictor + corrector).
    Heun,
    /// Second-order explicit RK2, midpoint.
    Midpoint,
    /// Second-order explicit multistep (Adams-Bashforth 2).
    Ab2,
    /// DPM-Solver++(2M) — EDM family, not flow-matching native.
    Dpm2m,
}

impl SamplerKind {
    /// Every sampler the registry knows about.
    pub const ALL: &'static [SamplerKind] = &[
        SamplerKind::Euler,
        SamplerKind::Heun,
        SamplerKind::Midpoint,
        SamplerKind::Ab2,
        SamplerKind::Dpm2m,
    ];

    /// The stable machine-readable name used in the perf ledger and in the
    /// benchmark matrix.
    pub fn as_str(&self) -> &'static str {
        match self {
            SamplerKind::Euler => "euler",
            SamplerKind::Heun => "heun",
            SamplerKind::Midpoint => "midpoint",
            SamplerKind::Ab2 => "ab2",
            SamplerKind::Dpm2m => "dpm2m",
        }
    }

    /// Parse a name as accepted by `--sampler` on the command line.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "euler" => Some(SamplerKind::Euler),
            "heun" => Some(SamplerKind::Heun),
            "midpoint" | "mid" => Some(SamplerKind::Midpoint),
            "ab2" | "adamsbashforth2" => Some(SamplerKind::Ab2),
            "dpm2m" | "dpm++2m" | "dpmpp2m" => Some(SamplerKind::Dpm2m),
            _ => None,
        }
    }

    /// Cost and applicability metadata.
    pub fn meta(&self) -> SamplerMeta {
        match self {
            SamplerKind::Euler => SamplerMeta {
                order: 1,
                nfe_per_step: 1,
                history_depth: 0,
                edm_family: false,
                summary: "first-order explicit Euler; the incumbent on every surface",
            },
            SamplerKind::Heun => SamplerMeta {
                order: 2,
                nfe_per_step: 2,
                history_depth: 0,
                edm_family: false,
                summary: "second-order RK2 (trapezoid): 2 model evaluations per step",
            },
            SamplerKind::Midpoint => SamplerMeta {
                order: 2,
                nfe_per_step: 2,
                history_depth: 0,
                edm_family: false,
                summary: "second-order RK2 (midpoint): 2 model evaluations per step",
            },
            SamplerKind::Ab2 => SamplerMeta {
                order: 2,
                nfe_per_step: 1,
                history_depth: 1,
                edm_family: false,
                summary: "second-order explicit multistep (Adams-Bashforth 2): 1 evaluation per step, keeps 1 previous output",
            },
            SamplerKind::Dpm2m => SamplerMeta {
                order: 2,
                nfe_per_step: 1,
                history_depth: 1,
                edm_family: true,
                summary: "DPM-Solver++(2M), EDM family: 1 evaluation per step, keeps 1 previous output; not flow-matching native",
            },
        }
    }
}

/// Cost / applicability metadata for one sampler.
#[derive(Debug, Clone, Copy)]
pub struct SamplerMeta {
    /// Convergence order.
    pub order: usize,
    /// Maximum number of model evaluations one step can need.
    pub nfe_per_step: usize,
    /// How many previous model outputs the solver keeps alive.
    pub history_depth: usize,
    /// True for the EDM-family solvers that do not integrate the
    /// flow-matching ODE.
    pub edm_family: bool,
    /// One-line description.
    pub summary: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for kind in SamplerKind::ALL {
            assert_eq!(SamplerKind::parse(kind.as_str()), Some(*kind));
        }
        assert_eq!(SamplerKind::parse("HEUN"), Some(SamplerKind::Heun));
        assert_eq!(SamplerKind::parse("dpm++2m"), Some(SamplerKind::Dpm2m));
        assert_eq!(SamplerKind::parse("nope"), None);
    }

    #[test]
    fn only_dpm2m_is_flagged_edm_family() {
        for kind in SamplerKind::ALL {
            let meta = kind.meta();
            assert_eq!(
                meta.edm_family,
                *kind == SamplerKind::Dpm2m,
                "{} family flag",
                kind.as_str()
            );
        }
    }
}
