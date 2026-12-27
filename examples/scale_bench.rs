//! Proving-ground scale harness: throughput of the verification
//! primitives at edge-relevant sizes. Deterministic values (deltas,
//! entropy, KL) must match on every machine; only timings vary.
//! Run: cargo run --release --example scale_bench
use edge_conservation::{kl_divergence, shannon_entropy, verify_conservation};
use std::time::Instant;

fn main() {
    println!("check,n,reps,value,elapsed_ms,per_call_us");
    for n in [1_000usize, 100_000, 1_000_000] {
        // Parts that sum exactly-ish to n/2: alternating 0.25 / 0.75.
        let parts: Vec<f64> = (0..n)
            .map(|i| if i % 2 == 0 { 0.25 } else { 0.75 })
            .collect();
        let total = n as f64 / 2.0;
        let reps = if n >= 1_000_000 { 200 } else { 2_000 };
        let t = Instant::now();
        let mut delta = 0.0;
        for _ in 0..reps {
            let r = verify_conservation(&parts, total);
            assert!(r.passed);
            delta = r.delta;
        }
        let ms = t.elapsed().as_secs_f64() * 1e3;
        println!(
            "verify_conservation,{n},{reps},{delta:.12},{ms:.3},{:.3}",
            ms * 1e3 / reps as f64
        );
    }
    for n in [1_024usize, 65_536] {
        let uniform = vec![1.0 / n as f64; n];
        let skewed: Vec<f64> = {
            let mut v: Vec<f64> = (0..n).map(|i| (i + 1) as f64).collect();
            let s: f64 = v.iter().sum();
            v.iter_mut().for_each(|x| *x /= s);
            v
        };
        let reps = 200;
        let t = Instant::now();
        let mut h = 0.0;
        for _ in 0..reps {
            h = shannon_entropy(&uniform);
        }
        let ms = t.elapsed().as_secs_f64() * 1e3;
        assert!((h - (n as f64).log2()).abs() < 1e-9);
        println!(
            "shannon_entropy_uniform,{n},{reps},{h:.12},{ms:.3},{:.3}",
            ms * 1e3 / reps as f64
        );
        let t = Instant::now();
        let mut kl = 0.0;
        for _ in 0..reps {
            kl = kl_divergence(&skewed, &uniform);
        }
        let ms = t.elapsed().as_secs_f64() * 1e3;
        assert!(kl > 0.0);
        println!(
            "kl_divergence,{n},{reps},{kl:.12},{ms:.3},{:.3}",
            ms * 1e3 / reps as f64
        );
    }
}
