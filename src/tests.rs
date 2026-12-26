#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests {
    use crate::*;

    // ---- verify_conservation ----

    #[test]
    fn conservation_exact_sum() {
        let r = verify_conservation(&[1.0, 2.0, 3.0], 6.0);
        assert!(r.passed);
        assert!((r.delta).abs() < 1e-12);
    }

    #[test]
    fn conservation_fails_on_bad_sum() {
        let r = verify_conservation(&[1.0, 2.0, 3.0], 7.0);
        assert!(!r.passed);
    }

    #[test]
    fn conservation_tolerance_respected() {
        let r = verify_conservation_with_tolerance(&[0.1, 0.2, 0.3], 0.6, 0.01);
        // 0.1+0.2+0.3 ≈ 0.6000000000000001 due to float, so delta ≈ 5.5e-17
        assert!(r.passed);
    }

    #[test]
    fn conservation_empty_parts() {
        let r = verify_conservation(&[], 0.0);
        assert!(r.passed);
    }

    #[test]
    fn conservation_negative_parts() {
        let r = verify_conservation(&[5.0, -2.0, -3.0], 0.0);
        assert!(r.passed);
    }

    // ---- shannon_entropy ----

    #[test]
    fn entropy_uniform_distribution() {
        // Fair coin: H = 1 bit
        let h = shannon_entropy(&[0.5, 0.5]);
        assert!((h - 1.0).abs() < 1e-10);
    }

    #[test]
    fn entropy_certain_outcome() {
        // p=[1,0] → H=0
        let h = shannon_entropy(&[1.0, 0.0]);
        assert!((h - 0.0).abs() < 1e-10);
    }

    #[test]
    fn entropy_four_way_uniform() {
        // Four equal outcomes: H = 2 bits
        let h = shannon_entropy(&[0.25, 0.25, 0.25, 0.25]);
        assert!((h - 2.0).abs() < 1e-10);
    }

    #[test]
    fn entropy_empty() {
        assert_eq!(shannon_entropy(&[]), 0.0);
    }

    // ---- kl_divergence ----

    #[test]
    fn kl_identical_distributions() {
        let p = [0.25, 0.25, 0.25, 0.25];
        let d = kl_divergence(&p, &p);
        assert!(d.abs() < 1e-10);
    }

    #[test]
    fn kl_known_value() {
        // p=[1,0], q=[0.5,0.5] → D = 1*log2(1/0.5) = 1
        let d = kl_divergence(&[1.0, 0.0], &[0.5, 0.5]);
        assert!((d - 1.0).abs() < 1e-10);
    }

    #[test]
    fn kl_unequal_lengths_is_nan() {
        assert!(kl_divergence(&[1.0], &[0.25, 0.75]).is_nan());
    }

    #[test]
    fn kl_zero_q_nonzero_p_is_infinite() {
        assert_eq!(kl_divergence(&[0.5, 0.5], &[1.0, 0.0]), f64::INFINITY);
    }

    // ---- verify_determinant ----

    #[test]
    fn det_identity() {
        assert!(verify_determinant(&[1.0, 0.0, 0.0, 1.0], 1.0));
    }

    #[test]
    fn det_known_2x2() {
        // |2 3; 1 4| = 8-3 = 5
        assert!(verify_determinant(&[2.0, 3.0, 1.0, 4.0], 5.0));
    }

    #[test]
    fn det_singular() {
        // |1 2; 2 4| = 0
        assert!(verify_determinant(&[1.0, 2.0, 2.0, 4.0], 0.0));
    }

    #[test]
    fn det_wrong_expected() {
        assert!(!verify_determinant(&[1.0, 0.0, 0.0, 1.0], 2.0));
    }

    // ---- ConservationReport JSON ----

    #[test]
    fn report_json_has_fields() {
        let r = ConservationReport::new(&[1.0, 2.0], 3.0, 1e-9, 42).with_label("test");
        let j = r.to_json();
        assert!(j.contains("\"passed\":true"));
        assert!(j.contains("\"ts\":42"));
        assert!(j.contains("\"label\":\"test\""));
    }

    #[test]
    fn report_json_without_label() {
        let r = ConservationReport::new(&[1.0], 1.0, 1e-9, 0);
        let j = r.to_json();
        assert!(!j.contains("label"));
    }

    // ---- EdgeVerifier ----

    #[test]
    fn verifier_all_pass() {
        static mut CLOCK: u64 = 100;
        fn clock() -> u64 {
            unsafe {
                let t = CLOCK;
                CLOCK += 1;
                t
            }
        }
        let mut v = EdgeVerifier::with_clock(clock);
        assert!(v.verify(&[1.0, 2.0, 3.0], 6.0, 1e-9, "sum"));
        assert!(v.verify_det(&[1.0, 0.0, 0.0, 1.0], 1.0, "det"));
        let s = v.summary();
        assert_eq!(s.total, 2);
        assert_eq!(s.passed, 2);
        assert_eq!(s.failed, 0);
    }

    #[test]
    fn verifier_mixed_results() {
        static mut CLOCK: u64 = 200;
        fn clock() -> u64 {
            unsafe {
                let t = CLOCK;
                CLOCK += 1;
                t
            }
        }
        let mut v = EdgeVerifier::with_clock(clock);
        assert!(v.verify(&[1.0, 2.0], 3.0, 1e-9, "ok"));
        assert!(!v.verify(&[1.0, 2.0], 4.0, 1e-9, "bad"));
        let s = v.summary();
        assert_eq!(s.passed, 1);
        assert_eq!(s.failed, 1);
        // Check summary JSON is valid-ish
        let j = s.to_json();
        assert!(j.starts_with('{'));
        assert!(j.contains("\"total\":2"));
    }

    // ---- fmt_f64 edge cases ----

    #[test]
    fn fmt_f64_normal() {
        assert_eq!(fmt_f64(1.234), "1.234");
    }

    #[test]
    fn fmt_f64_nan() {
        assert_eq!(fmt_f64(f64::NAN), "null");
    }

    // ---- repaired behaviour ----

    /// A small strict JSON reader: true if `s` is exactly one value.
    fn is_json(s: &str) -> bool {
        fn value(b: &[u8], mut i: usize) -> Option<usize> {
            match *b.get(i)? {
                open @ (b'{' | b'[') => {
                    let close = if open == b'{' { b'}' } else { b']' };
                    i += 1;
                    if b.get(i) == Some(&close) {
                        return Some(i + 1);
                    }
                    loop {
                        if open == b'{' {
                            if b.get(i) != Some(&b'"') {
                                return None;
                            }
                            i = value(b, i)?;
                            if b.get(i) != Some(&b':') {
                                return None;
                            }
                            i += 1;
                        }
                        i = value(b, i)?;
                        match b.get(i)? {
                            b',' => i += 1,
                            c if *c == close => return Some(i + 1),
                            _ => return None,
                        }
                    }
                }
                b'"' => loop {
                    i += 1;
                    match *b.get(i)? {
                        b'"' => return Some(i + 1),
                        b'\\' => i += 1,
                        c if c < 0x20 => return None,
                        _ => {}
                    }
                },
                _ => {
                    let end = b[i..]
                        .iter()
                        .position(|c| b",]}:".contains(c))
                        .map_or(b.len(), |n| i + n);
                    let word = core::str::from_utf8(&b[i..end]).ok()?;
                    let ok = matches!(word, "true" | "false" | "null")
                        || word.parse::<f64>().is_ok_and(f64::is_finite);
                    ok.then_some(end)
                }
            }
        }
        value(s.as_bytes(), 0) == Some(s.len())
    }

    #[test]
    fn every_report_is_valid_json() {
        let mut v = EdgeVerifier::new();
        v.verify(&[1.0], 1.0, 1e-9, "tank \"A\" \\ \n\u{1}");
        v.verify(&[f64::INFINITY], 1.0, f64::NAN, "");
        let j = v.summary().to_json();
        assert!(is_json(&j), "{j}");
        assert!(is_json(
            &ConservationReport::new(&[1.0], 1.0, 1e-9, 0).to_json()
        ));
        assert!(!is_json("{\"a\":0,,}"));
    }

    #[test]
    fn small_parts_are_not_lost_beside_large_ones() {
        assert!(verify_conservation(&[1e16, 1.0, -1e16], 1.0).passed);
    }

    #[test]
    fn impossible_input_is_not_shown() {
        assert!(!verify_conservation(&[1.0], 2.0).passed);
        assert!(!verify_conservation_with_tolerance(&[1.0], 2.0, f64::INFINITY).passed);
        assert!(shannon_entropy(&[f64::NAN, 1.0]).is_nan());
        assert!(shannon_entropy(&[0.5]).is_nan());
        assert!(kl_divergence(&[0.5, 0.5], &[2.0, -1.0]).is_nan());
    }

    #[test]
    fn logarithm_without_std_matches_std() {
        let mut x = 3u64;
        for _ in 0..100_000 {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let v = f64::from_bits(x >> 1);
            if v > 0.0 && v.is_finite() {
                let (a, b) = (crate::ln_core(v), v.ln());
                assert!((a - b).abs() <= 1e-15 * b.abs().max(1.0), "{v:e}: {a} {b}");
            }
        }
        for v in [
            1.0,
            2.0,
            0.5,
            f64::MIN_POSITIVE / 8.0,
            f64::MAX,
            1.0 + f64::EPSILON,
        ] {
            assert!((crate::ln_core(v) - v.ln()).abs() <= 1e-15 * v.ln().abs().max(1.0));
        }
    }
}
