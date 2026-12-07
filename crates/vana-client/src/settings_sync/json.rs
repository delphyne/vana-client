//! JSON as the settings repo holds it, byte for byte as `tools/sync.py` writes it (Python's `json.dumps(indent=2,
//! sort_keys=True, ensure_ascii=False)` and a newline), so a file this client exports is the file a desktop's sync
//! would have exported and no machine rewrites another's.

use serde_json::Value;

/// The repo's form: sorted keys, one value a line, a newline at the end.
pub fn repo(v: &Value) -> Vec<u8> {
    let mut out = String::new();
    write(&mut out, v, 0, true);
    out.push('\n');
    out.into_bytes()
}

/// A live file's form: the same without the sort (the keys in the map's own order) or the last newline.
pub fn live(v: &Value) -> Vec<u8> {
    let mut out = String::new();
    write(&mut out, v, 0, false);
    out.into_bytes()
}

fn write(out: &mut String, v: &Value, depth: usize, sort: bool) {
    let pad = |out: &mut String, d: usize| out.extend(std::iter::repeat_n("  ", d));
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
            (Some(i), _, _) => out.push_str(&i.to_string()),
            (_, Some(u), _) => out.push_str(&u.to_string()),
            (_, _, Some(f)) => out.push_str(&float(f)),
            _ => out.push_str(&n.to_string()),
        },
        Value::String(s) => string(out, s),
        Value::Array(a) if a.is_empty() => out.push_str("[]"),
        Value::Array(a) => {
            out.push_str("[\n");
            for (i, x) in a.iter().enumerate() {
                pad(out, depth + 1);
                write(out, x, depth + 1, sort);
                out.push_str(if i + 1 < a.len() { ",\n" } else { "\n" });
            }
            pad(out, depth);
            out.push(']');
        }
        Value::Object(m) if m.is_empty() => out.push_str("{}"),
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            if sort {
                // Python sorts strings by code point, which is the order of their UTF-8 bytes.
                keys.sort();
            }
            out.push_str("{\n");
            for (i, k) in keys.iter().enumerate() {
                pad(out, depth + 1);
                string(out, k);
                out.push_str(": ");
                write(out, &m[*k], depth + 1, sort);
                out.push_str(if i + 1 < keys.len() { ",\n" } else { "\n" });
            }
            pad(out, depth);
            out.push('}');
        }
    }
}

/// A string as Python writes it with `ensure_ascii=False`: the quote, the backslash and the control characters
/// escaped, everything else as it is.
fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A float as Python's `repr`: the shortest digits that read back the same, in plain form from 1e-4 up to 1e16
/// (always with a decimal point) and with a signed exponent of two digits or more outside that.
fn float(f: f64) -> String {
    if !f.is_finite() {
        // Python writes these bare words; JSON has none, and serde_json reads none, so this is never reached.
        return if f.is_nan() {
            "NaN".into()
        } else if f > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    // Rust's exponent form has the shortest digits: "d.ddde-5".
    let e = format!("{:e}", f.abs());
    let (mantissa, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let sign = if f < 0.0 { "-" } else { "" };
    if (-4..16).contains(&exp) {
        let point = exp + 1;
        let body = if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), digits)
        } else if point as usize >= digits.len() {
            format!("{}{}.0", digits, "0".repeat(point as usize - digits.len()))
        } else {
            format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
        };
        return format!("{sign}{body}");
    }
    let (first, rest) = digits.split_at(1);
    let mantissa = if rest.is_empty() { first.to_string() } else { format!("{first}.{rest}") };
    format!("{sign}{mantissa}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each expected text is what Python 3 printed for the same value (json.dumps with tools/sync.py's arguments).
    #[test]
    fn floats_as_python_writes_them() {
        for (f, want) in [
            (1.0, "1.0"),
            (0.1, "0.1"),
            (1.25, "1.25"),
            (-2.5, "-2.5"),
            (100.0, "100.0"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1.5e-7, "1.5e-07"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (1.2345678901234568e17, "1.2345678901234568e+17"),
            (0.30000000000000004, "0.30000000000000004"),
            (123456.789, "123456.789"),
            (1e-100, "1e-100"),
            (0.0, "0.0"),
        ] {
            assert_eq!(float(f), want);
        }
    }

    #[test]
    fn the_repo_form_is_pythons() {
        let v: Value = serde_json::from_str(
            r#"{"b": [1, 2.0, "é\n\u0001", {}], "a": {"z": null, "y": true}, "c": [], "d": 1e-5, "e": -3}"#,
        )
        .unwrap();
        let want = "{\n  \"a\": {\n    \"y\": true,\n    \"z\": null\n  },\n  \"b\": [\n    1,\n    2.0,\n    \"é\\n\\u0001\",\n    {}\n  ],\n  \"c\": [],\n  \"d\": 1e-05,\n  \"e\": -3\n}\n";
        assert_eq!(String::from_utf8(repo(&v)).unwrap(), want);
    }
}
