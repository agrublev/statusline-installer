//! The value of each item, worked out only when the layout shows it: the branch
//! and the email read files, so an unused item costs nothing.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use super::{branch, email, env, fields, is_plain_number, jq, printf_number, shorten_home};

pub struct Values {
    /// The script's seven fields (see `fields`).
    fields: Vec<String>,
    /// The first JSON value of the input, for items the script never had.
    first: Value,
    /// What each shown extension printed.
    extensions: HashMap<String, String>,
}

impl Values {
    pub fn new(input: &str) -> Self {
        let first = jq::values(input).into_iter().next().unwrap_or(Value::Null);
        Self {
            fields: fields(input),
            first,
            extensions: HashMap::new(),
        }
    }

    /// The same values, with what the shown extensions printed.
    pub fn with_extensions(self, extensions: HashMap<String, String>) -> Self {
        Self { extensions, ..self }
    }

    fn field(&self, i: usize) -> &str {
        self.fields.get(i).map_or("", String::as_str)
    }

    /// The item's text, '' when there is nothing to show.
    pub fn get(&self, name: &str) -> String {
        if let Some(value) = self.extensions.get(name) {
            return value.clone();
        }
        let cwd = self.field(4);
        match name {
            "context" => number(self.field(0), 0),
            "cost" => number(self.field(1), 2),
            "model" => Some(self.field(2))
                .filter(|m| !m.is_empty())
                .unwrap_or("Claude")
                .into(),
            "email" => email(),
            "fast" => if self.field(6).is_empty() {
                ""
            } else {
                "⚡FAST"
            }
            .into(),
            "effort" => self.field(3).into(),
            "folder" => shorten_home(cwd, &env("HOME")),
            "folder_name" => cwd
                .split('/')
                .rfind(|part| !part.is_empty())
                .unwrap_or("")
                .into(),
            "repo" => self.field(5).into(),
            "branch" if !cwd.is_empty() && Path::new(cwd).is_dir() => branch::read(cwd),
            "lines" => self.lines(),
            "duration" => self
                .at(&["cost", "total_duration_ms"])
                .as_f64()
                .map(duration)
                .unwrap_or_default(),
            "time" => clock(),
            "version" => self.text(&["version"]),
            "output_style" => self.text(&["output_style", "name"]),
            _ => String::new(),
        }
    }

    fn at(&self, keys: &[&str]) -> &Value {
        keys.iter().fold(&self.first, |value, key| {
            value.get(key).unwrap_or(&Value::Null)
        })
    }

    fn text(&self, keys: &[&str]) -> String {
        self.at(keys).as_str().unwrap_or_default().to_string()
    }

    fn lines(&self) -> String {
        let added = self.at(&["cost", "total_lines_added"]).as_u64();
        let removed = self.at(&["cost", "total_lines_removed"]).as_u64();
        if added.is_none() && removed.is_none() {
            return String::new();
        }
        format!("+{} -{}", added.unwrap_or(0), removed.unwrap_or(0))
    }
}

/// The script's rounding of a plain number; '' for anything else.
fn number(text: &str, digits: usize) -> String {
    if is_plain_number(text) {
        format!("{:.*}", digits, printf_number(text))
    } else {
        String::new()
    }
}

/// `42s`, `12m 05s`, `1h 02m`.
pub fn duration(ms: f64) -> String {
    if !ms.is_finite() || ms < 0.0 {
        return String::new();
    }
    let secs = (ms / 1000.0) as u64;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    match (h, m) {
        (0, 0) => format!("{s}s"),
        (0, _) => format!("{m}m {s:02}s"),
        _ => format!("{h}h {m:02}m"),
    }
}

/// The local time as HH:MM.
fn clock() -> String {
    // SAFETY: time(NULL) only reads the clock; localtime_r writes into `tm`, which
    // lives on this stack frame, and is checked for failure before `tm` is read.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
        format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INPUT: &str = r#"{"cwd":"/a/b/proj/","version":"2.1.0","output_style":{"name":"Explanatory"},
        "cost":{"total_cost_usd":1.5,"total_lines_added":12,"total_duration_ms":754000},
        "context_window":{"used_percentage":31.6}}"#;

    #[test]
    fn items_the_script_had() {
        let values = Values::new(INPUT);
        assert_eq!(values.get("context"), "32");
        assert_eq!(values.get("cost"), "1.50");
        assert_eq!(values.get("model"), "Claude");
        assert_eq!(values.get("fast"), "");
    }

    #[test]
    fn items_added_for_layouts() {
        let values = Values::new(INPUT);
        assert_eq!(values.get("folder_name"), "proj");
        assert_eq!(values.get("lines"), "+12 -0");
        assert_eq!(values.get("duration"), "12m 34s");
        assert_eq!(values.get("version"), "2.1.0");
        assert_eq!(values.get("output_style"), "Explanatory");
        assert_eq!(values.get("time").len(), 5);
        assert_eq!(values.get("nonsense"), "");
    }

    #[test]
    fn missing_data_hides_an_item() {
        let values = Values::new("{}");
        for name in [
            "lines",
            "duration",
            "version",
            "output_style",
            "folder_name",
            "branch",
        ] {
            assert_eq!(values.get(name), "", "{name}");
        }
    }

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration(42_900.0), "42s");
        assert_eq!(duration(3_723_000.0), "1h 02m");
        assert_eq!(duration(-1.0), "");
    }
}
