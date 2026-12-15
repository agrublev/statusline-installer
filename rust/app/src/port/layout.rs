//! `statusline.json`: which items show, in what order, how each looks, and what
//! separates them. With no file the default layout applies, which prints exactly
//! what `scripts/statusline-command.sh` prints. `extensions` adds items that are
//! shell commands (see `extension`).

use serde_json::{Map, Value};

use super::extension::{self, Extension};
use super::style::Paint;

/// Every item a layout may show, with its default text around the value.
pub const ITEMS: &[(&str, &str, &str, &str)] = &[
    // (name, before, after, what it shows)
    ("context", "Ctx ", "%", "context window used, in percent"),
    ("cost", "$", "", "session cost in USD"),
    ("model", "", "", "model name"),
    ("email", "", "", "account email"),
    ("fast", "", "", "⚡FAST in fast mode"),
    ("effort", "Effort: ", "", "effort level, or thinking on/off"),
    ("folder", "", "", "current folder, ~ for home"),
    ("folder_name", "", "", "last part of the current folder"),
    ("repo", "", "", "GitHub owner/name"),
    ("branch", "", "", "git branch"),
    ("lines", "", "", "lines added and removed, +12 -3"),
    ("duration", "", "", "session time, 12m 05s"),
    ("time", "", "", "clock, 14:05"),
    ("version", "v", "", "Claude Code version"),
    ("output_style", "", "", "output style name"),
];

/// The starter file: the default layout spelled out, the other items in `unused`.
/// `unused` is never shown; move an entry from it into `items` to show it.
pub const STARTER: &str = r##"{
  "separator": { "text": " ❯ ", "color": "red" },
  "items": [
    { "show": "context", "before": "Ctx ", "after": "%", "color": "green" },
    { "show": "cost", "before": "$", "color": "red" },
    { "show": "model", "color": "cyan" },
    { "show": "email", "color": "white" },
    { "show": "fast", "color": "bright_yellow", "style": "bold" },
    { "show": "effort", "before": "Effort: ", "color": "magenta" },
    { "show": "folder", "color": "blue" },
    { "show": "repo", "color": "gray" },
    { "show": "branch", "color": "yellow" }
  ],
  "unused": [
    { "show": "folder_name", "color": "blue" },
    { "show": "lines", "color": "green" },
    { "show": "duration", "color": "gray" },
    { "show": "time", "color": "white" },
    { "show": "version", "color": "gray" },
    { "show": "output_style", "color": "magenta" },
    { "text": "🚀" },
    { "newline": true }
  ]
}
"##;

/// One entry of `items`.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// An item: shown only when it has a value.
    Item {
        name: String,
        before: String,
        after: String,
        text: Option<String>,
        paint: Paint,
    },
    /// Fixed text, always shown.
    Text { text: String, paint: Paint },
    /// Starts a new row.
    Newline,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub separator: String,
    pub separator_paint: Paint,
    pub pieces: Vec<Piece>,
    /// Items the file adds as shell commands.
    pub extensions: Vec<Extension>,
    /// Mistakes found while reading, each naming where it is.
    pub mistakes: Vec<String>,
}

impl Layout {
    /// The look with no `statusline.json`, the bash script's.
    pub fn default_layout() -> Self {
        let mut layout = parse(STARTER);
        layout.mistakes.clear();
        layout
    }

    /// The item names, built-in then extensions, that `items` does not show.
    pub fn unshown(&self) -> Vec<&str> {
        ITEMS
            .iter()
            .map(|(name, ..)| *name)
            .chain(self.extensions.iter().map(|e| e.name.as_str()))
            .filter(|name| !self.shows(name))
            .collect()
    }

    /// The extensions `items` shows, the ones to run.
    pub fn shown_extensions(&self) -> Vec<&Extension> {
        self.extensions
            .iter()
            .filter(|e| self.shows(&e.name))
            .collect()
    }

    fn shows(&self, name: &str) -> bool {
        self.pieces
            .iter()
            .any(|p| matches!(p, Piece::Item { name: n, .. } if n == name))
    }
}

/// Reads a layout. A file that is not a JSON object gives the default layout and a
/// mistake; a bad entry is left out and named in `mistakes`.
pub fn parse(text: &str) -> Layout {
    let root = match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => map,
        Ok(_) => return with_mistake("the file is not a JSON object { ... }"),
        Err(err) => return with_mistake(&format!("not valid JSON: {err}")),
    };
    let mut mistakes = Vec::new();
    let keys = ["separator", "items", "unused", "extensions"];
    unknown_keys(&root, &keys, "", &mut mistakes);
    let (separator, separator_paint) = read_separator(root.get("separator"), &mut mistakes);
    let extensions = extension::read(root.get("extensions"), &mut mistakes);
    let names: Vec<&str> = extensions.iter().map(|e| e.name.as_str()).collect();
    let pieces = read_pieces(root.get("items"), "items", &names, &mut mistakes);
    if let Some(unused) = root.get("unused") {
        read_pieces(Some(unused), "unused", &names, &mut mistakes); // Checked, never shown.
    }
    Layout {
        separator,
        separator_paint,
        pieces,
        extensions,
        mistakes,
    }
}

fn with_mistake(mistake: &str) -> Layout {
    Layout {
        mistakes: vec![mistake.to_string()],
        ..Layout::default_layout()
    }
}

fn read_separator(value: Option<&Value>, mistakes: &mut Vec<String>) -> (String, Paint) {
    let Some(value) = value else {
        return (" ".into(), Paint::default());
    };
    let Some(map) = value.as_object() else {
        mistakes.push("separator: use { \"text\": \" | \", \"color\": \"...\" }".into());
        return (" ".into(), Paint::default());
    };
    unknown_keys(
        map,
        &["text", "color", "background", "style"],
        "separator.",
        mistakes,
    );
    let text = string(map, "text", "separator.", mistakes).unwrap_or_else(|| " ".into());
    let paint = Paint::read(map).unwrap_or_else(|err| {
        mistakes.push(format!("separator.{err}"));
        Paint::default()
    });
    (text, paint)
}

fn read_pieces(
    value: Option<&Value>,
    key: &str,
    extensions: &[&str],
    mistakes: &mut Vec<String>,
) -> Vec<Piece> {
    let Some(value) = value else {
        return Vec::new();
    };
    let Some(entries) = value.as_array() else {
        mistakes.push(format!("{key}: use a list [ ... ]"));
        return Vec::new();
    };
    entries
        .iter()
        .enumerate()
        .filter_map(
            |(i, entry)| match read_piece(entry, &format!("{key}[{i}]."), extensions) {
                Ok((piece, found)) => {
                    mistakes.extend(found);
                    Some(piece)
                }
                Err(mistake) => {
                    mistakes.push(mistake);
                    None
                }
            },
        )
        .collect()
}

/// One entry, or the mistake that leaves it out; lesser mistakes come with it.
fn read_piece(
    entry: &Value,
    at: &str,
    extensions: &[&str],
) -> Result<(Piece, Vec<String>), String> {
    let Some(map) = entry.as_object() else {
        return Err(format!(
            "{at} use {{ \"show\": \"...\" }}, {{ \"text\": \"...\" }} or {{ \"newline\": true }}"
        ));
    };
    let mut found = Vec::new();
    if map.get("newline") == Some(&Value::Bool(true)) {
        unknown_keys(map, &["newline"], at, &mut found);
        return Ok((Piece::Newline, found));
    }
    let paint = Paint::read(map).map_err(|err| format!("{at}{err}"))?;
    if let Some(name) = map.get("show") {
        let built_in = ITEMS.iter().find(|(item, ..)| Some(*item) == name.as_str());
        let added = extensions.iter().find(|item| Some(**item) == name.as_str());
        let (name, before, after) = match (built_in, added) {
            (Some((item, before, after, _)), _) => (*item, *before, *after),
            (None, Some(item)) => (*item, "", ""),
            (None, None) => {
                let names: Vec<&str> = ITEMS.iter().map(|(item, ..)| *item).collect();
                return Err(format!(
                    "{at}show: unknown item {name} (use {})",
                    [names.as_slice(), extensions].concat().join(", ")
                ));
            }
        };
        unknown_keys(
            map,
            &[
                "show",
                "before",
                "after",
                "text",
                "color",
                "background",
                "style",
            ],
            at,
            &mut found,
        );
        let piece = Piece::Item {
            name: name.to_string(),
            before: string(map, "before", at, &mut found).unwrap_or_else(|| before.to_string()),
            after: string(map, "after", at, &mut found).unwrap_or_else(|| after.to_string()),
            text: string(map, "text", at, &mut found),
            paint,
        };
        return Ok((piece, found));
    }
    if map.contains_key("text") {
        unknown_keys(
            map,
            &["text", "color", "background", "style"],
            at,
            &mut found,
        );
        let text = string(map, "text", at, &mut found).unwrap_or_default();
        return Ok((Piece::Text { text, paint }, found));
    }
    Err(format!(
        "{at} needs \"show\", \"text\" or \"newline\": true"
    ))
}

pub(super) fn string(
    map: &Map<String, Value>,
    key: &str,
    at: &str,
    mistakes: &mut Vec<String>,
) -> Option<String> {
    match map.get(key)? {
        Value::String(text) => Some(text.clone()),
        _ => {
            mistakes.push(format!("{at}{key}: use text in quotes"));
            None
        }
    }
}

pub(super) fn unknown_keys(
    map: &Map<String, Value>,
    known: &[&str],
    at: &str,
    mistakes: &mut Vec<String>,
) {
    for key in map.keys().filter(|key| !known.contains(&key.as_str())) {
        mistakes.push(format!("{at}{key}: unknown key (use {})", known.join(", ")));
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
