//! The slice of jq 1.8 that `statusline-command.sh` relies on: path lookups, `//`,
//! truthiness, `tostring`, and `-r` output (raw strings, pretty JSON otherwise).
//! Numbers keep jq's decNumber spelling of the literal (`1e5` prints as `1E+5`).

use serde_json::{Deserializer, Map, Number, Value};

/// A jq runtime error, such as indexing a number with a key.
pub struct JqError;

pub type JqResult<'a> = Result<&'a Value, JqError>;

static NULL: Value = Value::Null;

/// Every JSON value in `text`, in order, up to the first parse error (as jq reads input).
pub fn values(text: &str) -> Vec<Value> {
    Deserializer::from_str(text)
        .into_iter::<Value>()
        .map_while(Result::ok)
        .collect()
}

/// `.key`: null for null, the member for an object, an error for anything else.
pub fn index<'a>(value: &'a Value, key: &str) -> JqResult<'a> {
    match value {
        Value::Null => Ok(&NULL),
        Value::Object(map) => Ok(map.get(key).unwrap_or(&NULL)),
        _ => Err(JqError),
    }
}

/// `.a.b.c`, failing at the first step that errors.
pub fn path<'a>(value: &'a Value, keys: &[&str]) -> JqResult<'a> {
    keys.iter().try_fold(value, |at, key| index(at, key))
}

/// jq truthiness: everything but `null` and `false`.
pub fn truthy(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Bool(false))
}

/// `left // right`: a falsy left gives `right`; an error on the left stays an error.
pub fn alt<'a>(left: JqResult<'a>, right: &'a Value) -> JqResult<'a> {
    left.map(|value| if truthy(value) { value } else { right })
}

/// `tostring`: a string as is, anything else as compact JSON.
pub fn to_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => dump(other, None),
    }
}

/// How `jq -r` prints one output: a string raw, anything else as indented JSON.
pub fn raw_output(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => dump(other, Some(0)),
    }
}

/// JSON text: compact when `indent` is None, else jq's two-space layout from that depth.
fn dump(value: &Value, indent: Option<usize>) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number_text(number),
        Value::String(text) => quote(text),
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|item| dump(item, deeper(indent)))
                .collect();
            wrap('[', ']', &parts, indent)
        }
        Value::Object(map) => wrap('{', '}', &members(map, indent), indent),
    }
}

fn members(map: &Map<String, Value>, indent: Option<usize>) -> Vec<String> {
    let colon = if indent.is_some() { ": " } else { ":" };
    map.iter()
        .map(|(key, item)| format!("{}{colon}{}", quote(key), dump(item, deeper(indent))))
        .collect()
}

fn deeper(indent: Option<usize>) -> Option<usize> {
    indent.map(|depth| depth + 1)
}

fn wrap(open: char, close: char, parts: &[String], indent: Option<usize>) -> String {
    match indent {
        _ if parts.is_empty() => format!("{open}{close}"),
        None => format!("{open}{}{close}", parts.join(",")),
        Some(depth) => {
            let inner = "  ".repeat(depth + 1);
            let body = parts.join(&format!(",\n{inner}"));
            format!("{open}\n{inner}{body}\n{}{close}", "  ".repeat(depth))
        }
    }
}

/// A JSON string literal escaped as jq escapes it.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// decNumber's to-scientific-string of the literal as written, which jq 1.8 prints.
fn number_text(number: &Number) -> String {
    let literal = number.to_string();
    let (sign, body) = literal
        .strip_prefix('-')
        .map_or(("", literal.as_str()), |rest| ("-", rest));
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], body[at + 1..].parse::<i64>().unwrap_or(0)),
        None => (body, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let joined = format!("{whole}{fraction}");
    let digits = match joined.trim_start_matches('0') {
        "" => "0",
        trimmed => trimmed,
    };
    let exp = exponent - fraction.len() as i64;
    format!("{sign}{}", sci_string(digits, exp))
}

fn sci_string(digits: &str, exp: i64) -> String {
    let count = digits.len() as i64;
    let adjusted = exp + count - 1;
    if exp <= 0 && adjusted >= -6 {
        let point = count + exp;
        return match point {
            p if p == count => digits.to_string(),
            p if p > 0 => format!("{}.{}", &digits[..p as usize], &digits[p as usize..]),
            p => format!("0.{}{digits}", "0".repeat((-p) as usize)),
        };
    }
    let rest = if count > 1 {
        format!(".{}", &digits[1..])
    } else {
        String::new()
    };
    let mark = if adjusted >= 0 { '+' } else { '-' };
    format!("{}{rest}E{mark}{}", &digits[..1], adjusted.abs())
}
