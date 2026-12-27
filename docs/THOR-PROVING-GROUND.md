# Thor proving ground — edge-conservation 0.2.0

Measured 2026-12-26 (AKST) with `cargo run --release --example scale_bench`
(`CARGO_BUILD_JOBS=2`). Harness source: `examples/scale_bench.rs`. Zero
dependencies; the same code builds `no_std` (`--no-default-features` tests
pass on the ProArt).

## Jetson AGX Thor (aarch64, cargo/rustc 1.100.1)

| check | n | reps | value | per call |
|---|---:|---:|---:|---:|
| verify_conservation | 1,000 | 2,000 | delta 0 | 7.1 us |
| verify_conservation | 100,000 | 2,000 | delta 0 | 280 us |
| verify_conservation | 1,000,000 | 200 | delta 0 | 2.56 ms |
| shannon_entropy (uniform) | 1,024 | 200 | 10 bits exactly | 10.1 us |
| kl_divergence | 1,024 | 200 | 0.277950310583 | 19.5 us |
| shannon_entropy (uniform) | 65,536 | 200 | 16 bits exactly | 644 us |
| kl_divergence | 65,536 | 200 | 0.278641473454 | 1.25 ms |

Reading: a conservation audit of a million parts costs ~2.6 ms on the Thor
(~390M parts/sec), so per-step auditing is affordable at control-loop rates
for state vectors up to ~100k entries (280 us). Entropy/KL are log-bound,
roughly 5-10x the per-element cost of the compensated sum.

## Cross-check: ProArt (x86_64 WSL, cargo 1.93.1)

Deterministic values identical to all printed decimals (delta 0, entropy
exactly log2(n), KL 0.277950310583 / 0.278641473454). Timings slightly
faster: verify 1M parts 2.11 ms/call, entropy 65,536 in 617 us, KL 65,536
in 1.12 ms. Full test suite (27 unit + 1 doc-test) passes on both machines,
and with `--no-default-features` on the ProArt.
