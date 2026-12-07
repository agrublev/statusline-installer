//! Lays the items out: shown items joined by the separator, row by row.

use std::path::PathBuf;

use super::layout::{self, Layout, Piece};
use super::style::Paint;
use super::values::Values;

/// Shown after the line when `statusline.json` has mistakes.
const MISTAKE_MARK: &str = "⚠ statusline.json";

/// Where the layout is read from: `$STATUSLINE_CONFIG`, else `statusline.json`
/// beside this binary.
pub fn config_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("STATUSLINE_CONFIG").filter(|p| !p.is_empty()) {
        return Some(path.into());
    }
    Some(
        std::env::current_exe()
            .ok()?
            .parent()?
            .join("statusline.json"),
    )
}

/// The layout in use: the file's, or the default when there is none.
pub fn load_layout() -> Layout {
    let Some(path) = config_path() else {
        return Layout::default_layout();
    };
    match std::fs::read(&path) {
        Ok(bytes) => layout::parse(&String::from_utf8_lossy(&bytes)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Layout::default_layout(),
        Err(err) => Layout {
            mistakes: vec![format!("cannot read it: {err}")],
            ..Layout::default_layout()
        },
    }
}

/// The status line. Without `colors` it is plain text, for previews.
pub fn render(layout: &Layout, values: &Values, colors: bool) -> String {
    let paint = |paint: &Paint, text: &str| {
        if colors {
            paint.apply(text)
        } else {
            text.to_string()
        }
    };
    let separator = paint_inside(&layout.separator, |core| {
        paint(&layout.separator_paint, core)
    });
    let mut rows: Vec<Vec<String>> = vec![Vec::new()];
    for piece in &layout.pieces {
        let row = rows.last_mut().expect("rows starts with one row");
        match piece {
            Piece::Newline => rows.push(Vec::new()),
            Piece::Text { text, paint: p } => row.push(paint(p, text)),
            Piece::Item {
                name,
                before,
                after,
                text,
                paint: p,
            } => {
                let value = values.get(name);
                if !value.is_empty() {
                    let shown = text.as_deref().unwrap_or(&value);
                    row.push(paint(p, &format!("{before}{shown}{after}")));
                }
            }
        }
    }
    if !layout.mistakes.is_empty() {
        let mark = paint(&Paint::raw("31"), MISTAKE_MARK);
        rows.last_mut()
            .expect("rows starts with one row")
            .push(mark);
    }
    rows.iter()
        .filter(|row| !row.is_empty())
        .map(|row| row.join(&separator))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Paints the separator without its outer spaces, as the bash script does.
fn paint_inside(text: &str, paint: impl Fn(&str) -> String) -> String {
    let core = text.trim();
    if core.is_empty() {
        return text.to_string();
    }
    let start = text.find(core).unwrap_or(0);
    format!(
        "{}{}{}",
        &text[..start],
        paint(core),
        &text[start + core.len()..]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(config: &str, input: &str, colors: bool) -> String {
        render(&layout::parse(config), &Values::new(input), colors)
    }

    #[test]
    fn hidden_items_take_no_separator() {
        let config = r#"{"separator":{"text":" | "},"items":[{"show":"cost"},{"show":"fast"},{"show":"model"}]}"#;
        assert_eq!(
            line(config, r#"{"cost":{"total_cost_usd":2}}"#, true),
            "$2.00 | Claude"
        );
    }

    #[test]
    fn rows_text_and_overrides() {
        let config = r#"{"items":[{"text":"🚀"},{"show":"fast","text":"F"},{"newline":true},
            {"show":"context","before":"","after":" pct"}]}"#;
        let input = r#"{"fast_mode":true,"context_window":{"used_percentage":8}}"#;
        assert_eq!(line(config, input, true), "🚀 F\n8 pct");
    }

    #[test]
    fn an_empty_row_is_left_out() {
        let config = r#"{"items":[{"show":"fast"},{"newline":true},{"show":"model"}]}"#;
        assert_eq!(line(config, "{}", true), "Claude");
    }

    #[test]
    fn mistakes_add_a_mark_and_keep_the_rest() {
        let config = r#"{"items":[{"show":"model"},{"show":"modle"}]}"#;
        assert_eq!(line(config, "{}", false), format!("Claude {MISTAKE_MARK}"));
    }

    #[test]
    fn the_separator_paint_leaves_its_spaces_out() {
        assert_eq!(paint_inside(" ❯ ", |core| format!("<{core}>")), " <❯> ");
        assert_eq!(paint_inside("  ", |core| format!("<{core}>")), "  ");
    }
}
