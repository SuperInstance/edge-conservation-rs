# Changelog

## 0.2.2

Textbook documentation release: README rewritten to textbook standard (mathematics, worked examples, API, complexity, limits) verified against the source; no code or API changes.

## 0.2.1

Hardening release: version 0.2.0->0.2.1; README related-crates cross-links.

## 0.2.0

- **Fixed: JSON output was never valid** (a doubled comma). Labels are now escaped, and NaN and
  infinity are written as `null`.
- **Fixed: `default-features = false` did not compile.**
- Timestamps are milliseconds with `std` (they were a call counter) and 0 without it.
- Sums are compensated, so small parts beside large ones are kept.
- `kl_divergence` no longer panics; entropy and divergence of a non-distribution are NaN.
- A check with a non-finite difference or tolerance does not pass.
- Metadata completed (documentation, readme), `examples/verify.rs` and a throughput harness added; measured on the Jetson AGX Thor in `docs/THOR-PROVING-GROUND.md`.
