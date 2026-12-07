//! `statusline --check-config`: says whether `statusline.json` has mistakes, shows
//! the line it gives on sample values, and lists the items it does not show yet.

use super::layout::{ITEMS, Layout};
use super::render::{config_path, load_layout, render};
use super::values::Values;

/// What the preview shows for the session (the folder is the real one).
fn sample_input() -> String {
    let cwd = std::env::current_dir()
        .map(|dir| dir.display().to_string())
        .unwrap_or_default();
    serde_json::json!({
        "model": { "display_name": "Opus" },
        "context_window": { "used_percentage": 31 },
        "cost": {
            "total_cost_usd": 1.5,
            "total_lines_added": 120,
            "total_lines_removed": 8,
            "total_duration_ms": 754000
        },
        "effort": { "level": "high" },
        "fast_mode": true,
        "cwd": cwd,
        "workspace": { "repo": { "owner": "acme", "name": "app" } },
        "version": "2.1.0",
        "output_style": { "name": "default" }
    })
    .to_string()
}

/// Prints the report; the exit code is 1 when the file has mistakes.
pub fn run() -> i32 {
    let layout = load_layout();
    println!(
        "{}",
        report(&layout, config_path().map(|p| p.display().to_string()))
    );
    i32::from(!layout.mistakes.is_empty())
}

fn report(layout: &Layout, path: Option<String>) -> String {
    let path = path.unwrap_or_else(|| "statusline.json".into());
    let exists = std::path::Path::new(&path).exists();
    let mut out = Vec::new();
    if !exists {
        out.push(format!("No {path}: the default layout is in use."));
        out.push("Run /statusline-install to get a starter file to edit.".into());
    } else if layout.mistakes.is_empty() {
        out.push(format!("{path}: no mistakes."));
    } else {
        out.push(format!(
            "{path} has mistakes (the line leaves those entries out):"
        ));
        out.extend(layout.mistakes.iter().map(|m| format!("  - {m}")));
    }
    out.push(String::new());
    out.push("Preview, on sample values (the real line has the colors):".into());
    let preview = render(
        &Layout {
            mistakes: Vec::new(),
            ..layout.clone()
        },
        &Values::new(&sample_input()),
        false,
    );
    out.extend(preview.lines().map(|line| format!("  {line}")));
    let unshown = layout.unshown();
    if !unshown.is_empty() {
        out.push(String::new());
        out.push("Not shown yet (add to \"items\", or move from \"unused\"):".into());
        out.extend(
            ITEMS
                .iter()
                .filter(|(name, ..)| unshown.contains(name))
                .map(|(name, _, _, what)| format!("  {name:<13} {what}")),
        );
    }
    out.push(String::new());
    out.push(
        "Each entry: { \"show\": \"<item>\" }, { \"text\": \"...\" } or { \"newline\": true }."
            .into(),
    );
    out.push("Optional keys: before, after, text, color, background, style.".into());
    out.join("\n")
}
