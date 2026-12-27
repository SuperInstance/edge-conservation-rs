// Compile-verified copy of the CONTRACT.md example.
fn main() {
    use edge_conservation::verify_conservation;
    let report = verify_conservation(&[1.0, 2.0, 3.0], 6.0);
    assert!(report.passed);
    println!("{}", report.to_json());
}
