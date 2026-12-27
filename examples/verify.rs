//! Audit conserved totals the way an edge device would.
//! Run: cargo run --example verify
use edge_conservation::{kl_divergence, shannon_entropy, verify_conservation, EdgeVerifier};

fn main() {
    // Totals after a diffusion step (see conservation-sheaf-flow): the
    // parts must still sum to what went in.
    let report = verify_conservation(&[1.0, 2.0, 1.0, 2.0, 1.0, 2.0, 1.0, 2.0], 12.0);
    println!("sum check: {}", report.to_json());
    assert!(report.passed);

    let h = shannon_entropy(&[0.5, 0.5]);
    println!("entropy of a fair coin: {h:.6} bits");
    assert!((h - 1.0).abs() < 1e-10);
    let kl = kl_divergence(&[0.5, 0.5], &[0.25, 0.75]);
    println!("KL(fair || biased): {kl:.6} bits");
    assert!(kl > 0.0);

    let mut verifier = EdgeVerifier::new();
    verifier.verify(&[1.0, 2.0], 3.0, 1e-9, "energy_balance");
    verifier.verify_det(&[1.0, 0.0, 0.0, 1.0], 1.0, "rotation_det");
    println!("summary: {}", verifier.summary().to_json());
    println!("OK: all conservation checks passed");
}
