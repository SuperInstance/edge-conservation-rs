# edge-conservation

Conservation-law verification for edge and embedded systems, in
`no_std`-compatible Rust (needs `alloc`), with zero external dependencies
and hand-rolled JSON reports. It answers one question in several forms:
*does the quantity that should be conserved actually add up, and if not, by
how much?*

## The idea in one paragraph

Many computations carry an invariant: energy in equals energy out, a
probability distribution sums to 1, a rotation matrix has determinant 1, a
merge of partial results totals the same as the whole. When such an
invariant breaks, the computation usually does not crash — it silently
produces wrong answers downstream. A conservation check is a cheap tripwire
placed at the boundary: sum the parts, compare with the expected total,
report the deviation `delta` and whether it is within tolerance. The report
is data, not a panic, so the caller decides whether a violation is fatal,
logged, or fed back as a correction.

## Mathematics

### Sum check

Given parts `x_1, ..., x_n` and expected total `T`:

```text
delta = (x_1 + ... + x_n) - T
passed  <=>  delta is finite, tolerance is finite, and |delta| <= tolerance
```

The default tolerance is `DEFAULT_TOLERANCE = 1e-9`, absolute, not relative.
That choice has a consequence worth stating plainly: for quantities of
magnitude `10^6`, one unit in the last place of an `f64` is already about
`1.2e-10`, and accumulated rounding over many parts can exceed `1e-9`
without anything being wrong. Scale the tolerance to the magnitude of your
quantities (`verify_conservation_with_tolerance`), and use the reported
`delta` — not just the boolean — when you need to distinguish "rounding"
from "leak". Summation uses Neumaier compensated summation, so small terms
are not lost beside large ones: the compensation term recovers the rounding
error of each addition, giving an error bound essentially independent of
`n` for well-conditioned inputs. Non-finite inputs never pass: a `NaN` or
infinite delta, or a non-finite tolerance, is a failed check, not a
comparison that happens to be false.

### Shannon entropy

For a probability distribution `p`:

```text
H(p) = -sum_i p_i * log2(p_i)        (bits)
```

with the convention `0 * log2(0) = 0` (the limit of `x log x` as
`x -> 0+`). Two anchor points calibrate intuition: a fair coin
`p = [1/2, 1/2]` has `H = 1` bit; a uniform distribution over `n` outcomes
has `H = log2(n)` bits, the maximum; a deterministic distribution has
`H = 0`. Inputs that are not distributions — negative entries, entries
above 1, non-finite values, or a sum differing from 1 by more than `1e-9` —
return `NaN` rather than a plausible-looking number. An empty slice is
defined as `0`.

### KL divergence

```text
D_KL(p || q) = sum_i p_i * log2(p_i / q_i)        (bits)
```

the expected extra bits spent encoding outcomes from `p` with a code built
for `q`. Gibbs' inequality says `D_KL >= 0`, with equality iff `p = q`; it
is not symmetric and not a metric. If some `q_i = 0` where `p_i > 0`, the
divergence is `+∞` — the code for `q` assigns no codeword to an outcome
that occurs. Length mismatch or a non-distribution input returns `NaN`.
The implementation sums `p_i * (ln p_i - ln q_i) / ln 2` rather than forming
the ratio `p_i / q_i`, which can overflow for tiny `q_i`.

### Determinant check

For a row-major 2×2 matrix `[a, b, c, d]`, `det = a*d - b*c` is the signed
area scaling factor of the linear map. Checking `det ≈ expected` (within
`1e-9`) catches a transformation that has become singular (`det = 0`),
flipped orientation (sign change), or drifted in scale. Only 2×2 is
supported; there is no general determinant here.

### The `no_std` logarithm

Entropy needs `ln`, and `core` has no floating-point logarithm. With the
default `std` feature the crate uses `f64::ln`. Without it, a `core`-only
implementation extracts the exponent and mantissa from the IEEE-754 bits,
reduces the mantissa into `[sqrt(1/2), sqrt(2))`, and evaluates
`ln m = 2 * atanh(z)`, `z = (m-1)/(m+1)`, as the odd series
`2(z + z^3/3 + z^5/5 + ...)` with `|z| < 0.172`, so twelve terms drive the
truncation error below `f64` precision. Subnormals are scaled into the
normal range first. This is the standard argument-reduction pattern from
any numerical-methods text, and the test suite checks it against `std`.

## Install

```toml
[dependencies]
edge-conservation = "0.2"
# without std (needs `alloc`):
# edge-conservation = { version = "0.2", default-features = false }
```

## Usage

```rust
use edge_conservation::{verify_conservation, shannon_entropy, kl_divergence, EdgeVerifier};

// Verify a sum: parts, expected total.
let report = verify_conservation(&[1.0, 2.0, 3.0], 6.0);
assert!(report.passed);
assert!(report.delta.abs() < 1e-12);

// Shannon entropy of a fair coin = 1 bit.
assert!((shannon_entropy(&[0.5, 0.5]) - 1.0).abs() < 1e-10);
// KL divergence of a distribution from itself = 0.
assert!(kl_divergence(&[0.25, 0.75], &[0.25, 0.75]).abs() < 1e-12);
// Not a distribution: NaN, not a number.
assert!(shannon_entropy(&[0.5, 0.6]).is_nan());

// Accumulate labelled checks and summarise as JSON.
let mut verifier = EdgeVerifier::new();
assert!(verifier.verify(&[1.0, 2.0], 3.0, 1e-9, "energy_balance"));
assert!(verifier.verify_det(&[1.0, 0.0, 0.0, 1.0], 1.0, "rotation_det"));
let summary = verifier.summary();
assert_eq!(summary.passed, 2);
println!("{}", summary.to_json());
```

## API

| Item | Meaning |
|---|---|
| `verify_conservation(parts, total)` | Sum check, default tolerance `1e-9` |
| `verify_conservation_with_tolerance(parts, total, tol)` | Sum check, explicit tolerance |
| `shannon_entropy(probs)` | Bits; `NaN` if not a distribution; empty → 0 |
| `kl_divergence(p, q)` | Bits; `+∞` if `q` excludes a possible outcome; `NaN` on invalid input |
| `verify_determinant(&[a,b,c,d], expected)` | `|ad - bc - expected| <= 1e-9`, finite only |
| `ConservationReport` | `delta`, `tolerance`, `passed`, `timestamp_ms`, `label`; `to_json()` |
| `EdgeVerifier` | Accumulates checks: `new()`, `with_clock(fn() -> u64)`, `verify(...)`, `verify_det(...)`, `summary()` |
| `SummaryReport` | `total`, `passed`, `failed`, `checks`; `to_json()` |

Timestamps are milliseconds since the Unix epoch with `std`, and `0`
without it (there is no clock in `core`); supply your own with
`EdgeVerifier::with_clock`. JSON is hand-rolled compact output: labels are
escaped (quotes, backslashes, control characters as `\u00XX`), and
non-finite numbers serialise as `null`, since JSON has no `NaN`/`Infinity`.

## Complexity

| Function | Time | Extra space |
|---|---|---|
| `verify_conservation` | `O(n)` | `O(1)` |
| `shannon_entropy` | `O(n)` | `O(1)` |
| `kl_divergence` | `O(n)` | `O(1)` |
| `verify_determinant` | `O(1)` | `O(1)` |
| `EdgeVerifier::summary` | `O(k)` checks | `O(k)` |

The release profile is size-oriented (`opt-level = "z"`, LTO, one codegen
unit, stripped symbols). Note that a library crate's profile only takes
effect when this crate is the top-level build; as a dependency, your
workspace profile governs.

## Limits

- Absolute tolerance only; there is no relative-tolerance mode. Choose
  `tolerance` for the magnitude of your quantities.
- `no_std` still requires `alloc` (reports own `String`/`Vec`). It is not
  a no-alloc crate.
- Determinants are 2×2 only. Entropy/KL accept only true distributions
  (sum 1 within `1e-9`); unnormalised weights must be normalised by the
  caller.
- A passing check proves the invariant held at the boundary where you
  measured it. It says nothing about *why* a failing check failed, and
  compensating errors that cancel in the sum pass undetected — that is
  inherent to checking a total.

## Examples and measured numbers

```bash
cargo run --example verify                # sum/entropy/KL checks with JSON reports
cargo run --release --example scale_bench # throughput harness
cargo test
cargo test --no-default-features          # no_std build
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

Measured scale results: [docs/THOR-PROVING-GROUND.md](docs/THOR-PROVING-GROUND.md).

Pairs with [conservation-sheaf-flow](https://crates.io/crates/conservation-sheaf-flow):
diffuse conserved quantities there, then audit the totals here on the edge.

## References

1. Cover, T. M. & Thomas, J. A. *Elements of Information Theory*, 2nd ed.
   Wiley, 2006. Chapters 2 (entropy) and 8 (KL divergence).
2. Kullback, S. & Leibler, R. A. "On Information and Sufficiency."
   *Annals of Mathematical Statistics* 22(1), 1951.
3. Neumaier, A. "Rundungsfehleranalyse einiger Verfahren zur Summation
   endlicher Summen." *ZAMM* 54, 1974. (Compensated summation.)
4. Goldberg, D. "What Every Computer Scientist Should Know About
   Floating-Point Arithmetic." *ACM Computing Surveys* 23(1), 1991.
5. The Rust Embedded Working Group. *The Embedded Rust Book.*
   docs.rust-embedded.org/book

## Related crates

- [conservation-sheaf-flow](https://crates.io/crates/conservation-sheaf-flow) — Vector diffusion on a graph with one restriction map per edge, with spectral gap and conservation checks
- [heat-spectral](https://crates.io/crates/heat-spectral) — Heat diffusion on graphs — equilibration time, spectral filtering, Fiedler value

## Version history

See crates.io for releases and [CHANGELOG.md](CHANGELOG.md) for what changed.

## License

MIT
