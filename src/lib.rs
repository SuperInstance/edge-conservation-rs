#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(not(feature = "std"))]
extern crate alloc;

#[cfg(feature = "std")]
use std::format;
#[cfg(feature = "std")]
use std::string::String;
#[cfg(feature = "std")]
use std::string::ToString;
#[cfg(feature = "std")]
use std::vec::Vec;

#[cfg(not(feature = "std"))]
use alloc::format;
#[cfg(not(feature = "std"))]
use alloc::string::String;
#[cfg(not(feature = "std"))]
use alloc::string::ToString;
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// Default tolerance for floating-point comparisons.
pub const DEFAULT_TOLERANCE: f64 = 1e-9;

/// Natural log of 2, used for base-2 entropy.
const LN_2: f64 = core::f64::consts::LN_2;

// ---------------------------------------------------------------------------
// Structs
// ---------------------------------------------------------------------------

/// Result of a single conservation-law check.
#[derive(Debug, Clone)]
pub struct ConservationReport {
    /// Observed sum minus expected total.
    pub delta: f64,
    /// Tolerance used for the check.
    pub tolerance: f64,
    /// Whether the check passed.
    pub passed: bool,
    /// From the clock in use. The default is milliseconds since the Unix
    /// epoch with `std`, and 0 (no clock) without it.
    pub timestamp_ms: u64,
    /// Optional label for the check.
    pub label: Option<String>,
}

impl ConservationReport {
    /// Create a new report from parts and a total.
    pub fn new(parts: &[f64], total: f64, tolerance: f64, timestamp_ms: u64) -> Self {
        let sum = sum(parts);
        let delta = sum - total;
        let passed = holds(delta, tolerance);
        Self {
            delta,
            tolerance,
            passed,
            timestamp_ms,
            label: None,
        }
    }

    /// Attach a label.
    pub fn with_label(mut self, label: &str) -> Self {
        self.label = Some(label.to_string());
        self
    }

    /// Serialize to compact JSON (hand-rolled, no serde).
    pub fn to_json(&self) -> String {
        let label_json = match &self.label {
            Some(l) => format!(",\"label\":{}", json_string(l)),
            None => String::new(),
        };
        format!(
            "{{\"delta\":{},\"passed\":{},\"tolerance\":{}{},\"ts\":{}}}",
            fmt_f64(self.delta),
            self.passed,
            fmt_f64(self.tolerance),
            label_json,
            self.timestamp_ms,
        )
    }
}

/// Summary report from [`EdgeVerifier`].
#[derive(Debug, Clone)]
pub struct SummaryReport {
    pub checks: Vec<ConservationReport>,
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub timestamp_ms: u64,
}

impl SummaryReport {
    pub fn to_json(&self) -> String {
        let items: Vec<String> = self.checks.iter().map(|c| c.to_json()).collect();
        format!(
            "{{\"total\":{},\"passed\":{},\"failed\":{},\"ts\":{},\"checks\":[{}]}}",
            self.total,
            self.passed,
            self.failed,
            self.timestamp_ms,
            items.join(","),
        )
    }
}

// ---------------------------------------------------------------------------
// Free functions
// ---------------------------------------------------------------------------

/// Verify that the sum of `parts` equals `total` within `tolerance`.
pub fn verify_conservation(parts: &[f64], total: f64) -> ConservationReport {
    verify_conservation_with_tolerance(parts, total, DEFAULT_TOLERANCE)
}

/// Same as [`verify_conservation`] but with an explicit tolerance.
pub fn verify_conservation_with_tolerance(
    parts: &[f64],
    total: f64,
    tolerance: f64,
) -> ConservationReport {
    let ts = raw_timestamp_ms();
    ConservationReport::new(parts, total, tolerance, ts)
}

/// Is `p` a probability distribution (to within rounding)?
fn is_distribution(p: &[f64]) -> bool {
    p.iter()
        .all(|x| (0.0..=1.0 + DEFAULT_TOLERANCE).contains(x))
        && (sum(p) - 1.0).abs() <= DEFAULT_TOLERANCE
}

/// Compute Shannon entropy in base-2 for a probability distribution.
///
/// H(p) = -Σ p_i * log2(p_i)
///
/// Elements that are zero are skipped (0 * log(0) → 0). An empty slice gives 0.
/// NaN if a value is negative or not finite, or the values do not sum to 1.
pub fn shannon_entropy(probs: &[f64]) -> f64 {
    if !probs.is_empty() && !is_distribution(probs) {
        return f64::NAN;
    }
    let mut h = 0.0f64;
    for &p in probs {
        if p > 0.0 {
            h -= p * (ln_f64(p) / LN_2);
        }
    }
    h
}

/// Compute KL divergence D(p || q) in base-2.
///
/// D(p||q) = Σ p_i * log2(p_i / q_i)
///
/// Infinite if some `q_i == 0` where `p_i > 0`. NaN if the lengths differ or
/// either slice is not a probability distribution.
pub fn kl_divergence(p: &[f64], q: &[f64]) -> f64 {
    if p.len() != q.len() || !is_distribution(p) || !is_distribution(q) {
        return f64::NAN;
    }
    let mut d = 0.0f64;
    for (&pi, &qi) in p.iter().zip(q.iter()) {
        if pi > 0.0 {
            if qi == 0.0 {
                return f64::INFINITY;
            }
            // Two logarithms: pi / qi can overflow.
            d += pi * ((ln_f64(pi) - ln_f64(qi)) / LN_2);
        }
    }
    d
}

/// Verify the determinant of a 2×2 matrix against an expected value.
///
/// `m` is row-major: `[a, b, c, d]` → `|a b; c d| = ad - bc`.
pub fn verify_determinant(m: &[f64; 4], expected_det: f64) -> bool {
    let det = m[0] * m[3] - m[1] * m[2];
    holds(det - expected_det, DEFAULT_TOLERANCE)
}

// ---------------------------------------------------------------------------
// EdgeVerifier — accumulator
// ---------------------------------------------------------------------------

/// Accumulates multiple conservation checks and produces a summary report.
pub struct EdgeVerifier {
    checks: Vec<ConservationReport>,
    now_fn: fn() -> u64,
}

impl EdgeVerifier {
    /// Create a new verifier using the default monotonic timestamp source.
    pub fn new() -> Self {
        Self {
            checks: Vec::new(),
            now_fn: raw_timestamp_ms,
        }
    }

    /// Create a verifier with a custom clock (useful for testing).
    pub fn with_clock(now_fn: fn() -> u64) -> Self {
        Self {
            checks: Vec::new(),
            now_fn,
        }
    }

    /// Verify sum(parts) == total within tolerance and record the result.
    pub fn verify(&mut self, parts: &[f64], total: f64, tolerance: f64, label: &str) -> bool {
        let ts = (self.now_fn)();
        let report = ConservationReport::new(parts, total, tolerance, ts).with_label(label);
        let passed = report.passed;
        self.checks.push(report);
        passed
    }

    /// Verify a 2×2 determinant and record the result.
    pub fn verify_det(&mut self, m: &[f64; 4], expected: f64, label: &str) -> bool {
        let ts = (self.now_fn)();
        let det = m[0] * m[3] - m[1] * m[2];
        let passed = holds(det - expected, DEFAULT_TOLERANCE);
        let delta = det - expected;
        self.checks.push(ConservationReport {
            delta,
            tolerance: DEFAULT_TOLERANCE,
            passed,
            timestamp_ms: ts,
            label: Some(label.to_string()),
        });
        passed
    }

    /// Consume the verifier and produce a summary.
    pub fn summary(self) -> SummaryReport {
        let ts = (self.now_fn)();
        let total = self.checks.len();
        let passed = self.checks.iter().filter(|c| c.passed).count();
        SummaryReport {
            checks: self.checks,
            total,
            passed,
            failed: total - passed,
            timestamp_ms: ts,
        }
    }
}

impl Default for EdgeVerifier {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// A check passes only for a finite difference within a finite tolerance.
fn holds(delta: f64, tolerance: f64) -> bool {
    delta.is_finite() && tolerance.is_finite() && delta.abs() <= tolerance
}

/// Compensated (Neumaier) summation: small terms are not lost beside large ones.
fn sum(values: &[f64]) -> f64 {
    let (mut s, mut c) = (0.0f64, 0.0f64);
    for &v in values {
        let t = s + v;
        c += if s.abs() >= v.abs() {
            (s - t) + v
        } else {
            (v - t) + s
        };
        s = t;
    }
    if s.is_finite() {
        s + c
    } else {
        s
    }
}

#[cfg(feature = "std")]
fn raw_timestamp_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// There is no clock without `std`; supply one with [`EdgeVerifier::with_clock`].
#[cfg(not(feature = "std"))]
fn raw_timestamp_ms() -> u64 {
    0
}

/// Wrapper for f64 natural log that works in both std and no_std.
#[cfg(feature = "std")]
fn ln_f64(x: f64) -> f64 {
    x.ln()
}

#[cfg(not(feature = "std"))]
fn ln_f64(x: f64) -> f64 {
    ln_core(x)
}

/// Natural logarithm of a positive finite number using only `core`.
#[cfg(any(test, not(feature = "std")))]
pub(crate) fn ln_core(x: f64) -> f64 {
    // Scale subnormals into the normal range first.
    let (x, shift) = if x < f64::MIN_POSITIVE {
        (x * (1u64 << 54) as f64, -54)
    } else {
        (x, 0)
    };
    let bits = x.to_bits();
    let mut e = ((bits >> 52) & 0x7ff) as i32 - 1023 + shift;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    // ln m = 2 atanh z = 2 (z + z^3/3 + ...), with |z| < 0.172.
    let z = (m - 1.0) / (m + 1.0);
    let z2 = z * z;
    let series = (0..12)
        .rev()
        .fold(0.0, |acc, k| acc * z2 + 1.0 / (2 * k + 1) as f64);
    f64::from(e) * core::f64::consts::LN_2 + 2.0 * z * series
}

/// A JSON string literal.
fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Format an f64 as a compact JSON number. NaN and infinity become `null`.
pub(crate) fn fmt_f64(v: f64) -> String {
    if v.is_finite() {
        format!("{}", v)
    } else {
        "null".to_string()
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

/// Lego stud: `|sum(parts) - total|`, the conservation error.
pub fn max_constraint_error(parts: &[f64], total: f64) -> f64 {
    (parts.iter().sum::<f64>() - total).abs()
}
