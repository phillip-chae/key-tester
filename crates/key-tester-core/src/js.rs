//! JavaScript-compatible numeric helpers.
//!
//! The original app computed every displayed and stored number with JS semantics
//! (`Math.round`, `String(n)`, `n.toFixed(d)`). Rust's equivalents differ in edge
//! cases — `f64::round` rounds ties away from zero while `Math.round` rounds them
//! towards +∞, and `format!("{:.1}", 0.25)` rounds ties to even (`"0.2"`) while
//! `(0.25).toFixed(1)` gives `"0.3"`. These helpers reproduce the JS results exactly;
//! the tests compare them with golden values captured from Node.js.

/// `Math.round(x)`: rounds to the nearest integer, ties towards +∞.
pub fn round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let floor = x.floor();
    // `x - floor` is exact for every finite f64, so the tie test is exact too
    // (unlike the classic `floor(x + 0.5)`, which misrounds 0.49999999999999994).
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    // The spec returns -0 for x in [-0.5, -0).
    if rounded == 0.0 && x.is_sign_negative() {
        -0.0
    } else {
        rounded
    }
}

/// `String(x)` / template-literal formatting of a JS number.
pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if x == 0.0 {
        // Covers -0 as well: JS prints both as "0".
        return "0".to_owned();
    }
    let magnitude = x.abs();
    if (1e-6..1e21).contains(&magnitude) {
        // Rust's Display prints the shortest round-tripping decimal, as JS does.
        format!("{x}")
    } else {
        // JS switches to exponent notation and always signs the exponent.
        let s = format!("{x:e}");
        match s.split_once('e') {
            Some((mantissa, exp)) if !exp.starts_with('-') => format!("{mantissa}e+{exp}"),
            _ => s,
        }
    }
}

/// `x.toFixed(digits)` for `digits <= 100`.
///
/// Ties round away from zero on the *exact* binary value, as the ECMAScript spec
/// requires, so `(1.005).toFixed(2)` is `"1.00"` (1.005 is really 1.00499…).
pub fn to_fixed(x: f64, digits: usize) -> String {
    debug_assert!(digits <= 100, "toFixed only accepts 0..=100 digits");
    if !x.is_finite() || x.abs() >= 1e21 {
        return number_to_string(x);
    }
    // Per spec the sign is decided by `x < 0`, so -0 prints as "0" but -0.0001 as "-0".
    let sign = if x < 0.0 { "-" } else { "" };
    // An f64 has at most 1074 fractional binary digits, hence at most 1074 decimal
    // ones: with this precision Rust prints the exact value and no rounding happens.
    let exact = format!("{:.1100}", x.abs());
    let (int_part, frac_part) = exact.split_once('.').unwrap_or((exact.as_str(), ""));

    let mut kept: Vec<u8> = int_part
        .bytes()
        .chain(frac_part.bytes().take(digits))
        .collect();
    let round_up = frac_part.as_bytes().get(digits).is_some_and(|&d| d >= b'5');
    if round_up {
        let mut carry = true;
        for digit in kept.iter_mut().rev() {
            if *digit == b'9' {
                *digit = b'0';
            } else {
                *digit += 1;
                carry = false;
                break;
            }
        }
        if carry {
            kept.insert(0, b'1');
        }
    }

    let split = kept.len() - digits;
    let (int_digits, frac_digits) = kept.split_at(split);
    let int_digits = String::from_utf8_lossy(int_digits);
    if digits == 0 {
        format!("{sign}{int_digits}")
    } else {
        format!(
            "{sign}{int_digits}.{}",
            String::from_utf8_lossy(frac_digits)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Golden {
        bits: u64,
        round: Option<f64>,
        string: &'static str,
        fixed0: Option<&'static str>,
        fixed1: Option<&'static str>,
        fixed2: Option<&'static str>,
    }

    /// Captured from Node.js v22 (`Math.round`, `String`, `toFixed(0..=2)`); generated data.
    #[allow(clippy::unreadable_literal)]
    const GOLDEN: &[Golden] = &[
        Golden {
            bits: 0x0,
            round: Some(0.0_f64),
            string: "0",
            fixed0: Some("0"),
            fixed1: Some("0.0"),
            fixed2: Some("0.00"),
        },
        Golden {
            bits: 0x8000000000000000,
            round: Some(0.0_f64),
            string: "0",
            fixed0: Some("0"),
            fixed1: Some("0.0"),
            fixed2: Some("0.00"),
        },
        Golden {
            bits: 0x3fe0000000000000,
            round: Some(1.0_f64),
            string: "0.5",
            fixed0: Some("1"),
            fixed1: Some("0.5"),
            fixed2: Some("0.50"),
        },
        Golden {
            bits: 0x3ff8000000000000,
            round: Some(2.0_f64),
            string: "1.5",
            fixed0: Some("2"),
            fixed1: Some("1.5"),
            fixed2: Some("1.50"),
        },
        Golden {
            bits: 0x4004000000000000,
            round: Some(3.0_f64),
            string: "2.5",
            fixed0: Some("3"),
            fixed1: Some("2.5"),
            fixed2: Some("2.50"),
        },
        Golden {
            bits: 0xbfe0000000000000,
            round: Some(0.0_f64),
            string: "-0.5",
            fixed0: Some("-1"),
            fixed1: Some("-0.5"),
            fixed2: Some("-0.50"),
        },
        Golden {
            bits: 0xbff8000000000000,
            round: Some(-1.0_f64),
            string: "-1.5",
            fixed0: Some("-2"),
            fixed1: Some("-1.5"),
            fixed2: Some("-1.50"),
        },
        Golden {
            bits: 0xc004000000000000,
            round: Some(-2.0_f64),
            string: "-2.5",
            fixed0: Some("-3"),
            fixed1: Some("-2.5"),
            fixed2: Some("-2.50"),
        },
        Golden {
            bits: 0x3fdfffffffffffff,
            round: Some(0.0_f64),
            string: "0.49999999999999994",
            fixed0: Some("0"),
            fixed1: Some("0.5"),
            fixed2: Some("0.50"),
        },
        Golden {
            bits: 0x3ff0147ae147ae14,
            round: Some(1.0_f64),
            string: "1.005",
            fixed0: Some("1"),
            fixed1: Some("1.0"),
            fixed2: Some("1.00"),
        },
        Golden {
            bits: 0x4011666666666666,
            round: Some(4.0_f64),
            string: "4.35",
            fixed0: Some("4"),
            fixed1: Some("4.3"),
            fixed2: Some("4.35"),
        },
        Golden {
            bits: 0x3fd0000000000000,
            round: Some(0.0_f64),
            string: "0.25",
            fixed0: Some("0"),
            fixed1: Some("0.3"),
            fixed2: Some("0.25"),
        },
        Golden {
            bits: 0x3fd6666666666666,
            round: Some(0.0_f64),
            string: "0.35",
            fixed0: Some("0"),
            fixed1: Some("0.3"),
            fixed2: Some("0.35"),
        },
        Golden {
            bits: 0x4005666666666666,
            round: Some(3.0_f64),
            string: "2.675",
            fixed0: Some("3"),
            fixed1: Some("2.7"),
            fixed2: Some("2.67"),
        },
        Golden {
            bits: 0x40934a456d5cfaad,
            round: Some(1235.0_f64),
            string: "1234.5678",
            fixed0: Some("1235"),
            fixed1: Some("1234.6"),
            fixed2: Some("1234.57"),
        },
        Golden {
            bits: 0xbf1a36e2eb1c432d,
            round: Some(0.0_f64),
            string: "-0.0001",
            fixed0: Some("-0"),
            fixed1: Some("-0.0"),
            fixed2: Some("-0.00"),
        },
        Golden {
            bits: 0x401d99999999999a,
            round: Some(7.0_f64),
            string: "7.4",
            fixed0: Some("7"),
            fixed1: Some("7.4"),
            fixed2: Some("7.40"),
        },
        Golden {
            bits: 0x4052800000000001,
            round: Some(74.0_f64),
            string: "74.00000000000001",
            fixed0: Some("74"),
            fixed1: Some("74.0"),
            fixed2: Some("74.00"),
        },
        Golden {
            bits: 0x444b1ae4d6e2ef50,
            round: Some(1e+21_f64),
            string: "1e+21",
            fixed0: None,
            fixed1: None,
            fixed2: None,
        },
        Golden {
            bits: 0x3e8421f5f40d8376,
            round: Some(0.0_f64),
            string: "1.5e-7",
            fixed0: Some("0"),
            fixed1: Some("0.0"),
            fixed2: Some("0.00"),
        },
        Golden {
            bits: 0x3eb0c6f7a0b5ed8d,
            round: Some(0.0_f64),
            string: "0.000001",
            fixed0: Some("0"),
            fixed1: Some("0.0"),
            fixed2: Some("0.00"),
        },
        Golden {
            bits: 0x441ac53a7e04bcda,
            round: Some(1.2345678901234568e+20_f64),
            string: "123456789012345680000",
            fixed0: Some("123456789012345683968"),
            fixed1: Some("123456789012345683968.0"),
            fixed2: Some("123456789012345683968.00"),
        },
        Golden {
            bits: 0x4023e66666666666,
            round: Some(10.0_f64),
            string: "9.95",
            fixed0: Some("10"),
            fixed1: Some("9.9"),
            fixed2: Some("9.95"),
        },
        Golden {
            bits: 0x4058fccccccccccd,
            round: Some(100.0_f64),
            string: "99.95",
            fixed0: Some("100"),
            fixed1: Some("100.0"),
            fixed2: Some("99.95"),
        },
        Golden {
            bits: 0x4011000000000000,
            round: Some(4.0_f64),
            string: "4.25",
            fixed0: Some("4"),
            fixed1: Some("4.3"),
            fixed2: Some("4.25"),
        },
        Golden {
            bits: 0x4013000000000000,
            round: Some(5.0_f64),
            string: "4.75",
            fixed0: Some("5"),
            fixed1: Some("4.8"),
            fixed2: Some("4.75"),
        },
        Golden {
            bits: 0x4008666666666666,
            round: Some(3.0_f64),
            string: "3.05",
            fixed0: Some("3"),
            fixed1: Some("3.0"),
            fixed2: Some("3.05"),
        },
        Golden {
            bits: 0x40a76ffff2e48e8a,
            round: Some(3000.0_f64),
            string: "2999.9999",
            fixed0: Some("3000"),
            fixed1: Some("3000.0"),
            fixed2: Some("3000.00"),
        },
        Golden {
            bits: 0x3fa999999999999a,
            round: Some(0.0_f64),
            string: "0.05",
            fixed0: Some("0"),
            fixed1: Some("0.1"),
            fixed2: Some("0.05"),
        },
        Golden {
            bits: 0x3fd5555555555555,
            round: Some(0.0_f64),
            string: "0.3333333333333333",
            fixed0: Some("0"),
            fixed1: Some("0.3"),
            fixed2: Some("0.33"),
        },
        Golden {
            bits: 0x3fe5555555555555,
            round: Some(1.0_f64),
            string: "0.6666666666666666",
            fixed0: Some("1"),
            fixed1: Some("0.7"),
            fixed2: Some("0.67"),
        },
        Golden {
            bits: 0x404dfffc115e7a47,
            round: Some(60.0_f64),
            string: "59.999880000240005",
            fixed0: Some("60"),
            fixed1: Some("60.0"),
            fixed2: Some("60.00"),
        },
        Golden {
            bits: 0x404df851eb851eb8,
            round: Some(60.0_f64),
            string: "59.94",
            fixed0: Some("60"),
            fixed1: Some("59.9"),
            fixed2: Some("59.94"),
        },
        Golden {
            bits: 0x4061fb645a1cac08,
            round: Some(144.0_f64),
            string: "143.856",
            fixed0: Some("144"),
            fixed1: Some("143.9"),
            fixed2: Some("143.86"),
        },
        Golden {
            bits: 0x3e7ad7f29abcaf48,
            round: Some(0.0_f64),
            string: "1e-7",
            fixed0: Some("0"),
            fixed1: Some("0.0"),
            fixed2: Some("0.00"),
        },
        Golden {
            bits: 0x1,
            round: Some(0.0_f64),
            string: "5e-324",
            fixed0: Some("0"),
            fixed1: Some("0.0"),
            fixed2: Some("0.00"),
        },
        Golden {
            bits: 0x7fefffffffffffff,
            round: Some(1.7976931348623157e+308_f64),
            string: "1.7976931348623157e+308",
            fixed0: None,
            fixed1: None,
            fixed2: None,
        },
        Golden {
            bits: 0x7ff8000000000000,
            round: None,
            string: "NaN",
            fixed0: None,
            fixed1: None,
            fixed2: None,
        },
        Golden {
            bits: 0x7ff0000000000000,
            round: None,
            string: "Infinity",
            fixed0: None,
            fixed1: None,
            fixed2: None,
        },
        Golden {
            bits: 0xfff0000000000000,
            round: None,
            string: "-Infinity",
            fixed0: None,
            fixed1: None,
            fixed2: None,
        },
    ];

    // Exact equality is the point: these must match JS bit for bit (±0 aside, which
    // the JSON-captured golden values cannot distinguish; see `negative_zero`).
    #[allow(clippy::float_cmp)]
    #[test]
    fn matches_node_golden_values() {
        for g in GOLDEN {
            let x = f64::from_bits(g.bits);
            match g.round {
                Some(expected) => assert_eq!(round(x), expected, "Math.round({x:e})"),
                None => assert!(!round(x).is_finite(), "Math.round({x:e})"),
            }
            assert_eq!(number_to_string(x), g.string, "String({x:e})");
            for (digits, expected) in [(0, g.fixed0), (1, g.fixed1), (2, g.fixed2)] {
                if let Some(expected) = expected {
                    assert_eq!(to_fixed(x, digits), expected, "({x:e}).toFixed({digits})");
                }
            }
        }
    }

    #[test]
    fn negative_zero() {
        assert!(round(-0.4).is_sign_negative());
        assert!(round(-0.5).is_sign_negative());
        assert!(!round(0.4).is_sign_negative());
        assert_eq!(number_to_string(round(-0.4)), "0");
    }

    #[test]
    fn to_fixed_carries_through_all_nines() {
        assert_eq!(to_fixed(9.96, 1), "10.0");
        assert_eq!(to_fixed(999.5, 0), "1000");
    }
}
