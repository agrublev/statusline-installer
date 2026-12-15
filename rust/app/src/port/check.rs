//! `statusline --check-config`: says whether `statusline.json` has mistakes, shows
//! the line it gives on sample values, and lists the items it does not show yet.

use super::extension;
use super::layout::{ITEMS, Layout};
use super::render::{config_path, load_layout, render};
use super::values::Values;

/// What the preview shows for the session (the folder is the real one).
fn sample_input() -> String {
    let cwd = std::env::current_dir()
        .map(|dir| dir.display().to_string())
        .unwrap_or_default();
    serde_json::json!({
        "model": { "display_name": "Opus", "id": "claude-opus-5-5" },
        "prompt_cache": {
            "warm": true,
            "ttl": "1h",
            "expires_at": now() + 52 * 60,
            "recache_tokens_if_cold": 122_000
        },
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

/// The sample values, with the shown extensions run on them; an extension that
/// shows nothing there shows its `sample`.
fn preview_values(layout: &Layout) -> Values {
    let input = sample_input();
    let ran = extension::run_all(&layout.shown_extensions(), &input, extension::TIMEOUT);
    let added = layout
        .shown_extensions()
        .into_iter()
        .map(|e| {
            let value = ran.get(&e.name).cloned().unwrap_or_default();
            let value = if value.is_empty() {
                e.sample.clone()
            } else {
                value
            };
            (e.name.clone(), value)
        })
        .collect();
    Values::new(&input).with_extensions(added)
}

fn describe(extension: &extension::Extension) -> &str {
    if extension.description.is_empty() {
        "extension"
    } else {
        &extension.description
    }
}

/// Seconds since 1970, for the sample cache timer.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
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
        &preview_values(layout),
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
        out.extend(
            layout
                .extensions
                .iter()
                .filter(|e| unshown.contains(&e.name.as_str()))
                .map(|e| format!("  {:<13} {}", e.name, describe(e))),
        );
    }
    out.push(String::new());
    out.push(
        "Each entry: { \"show\": \"<item>\" }, { \"text\": \"...\" } or { \"newline\": true }."
            .into(),
    );
    out.push("Optional keys: before, after, text, color, background, style.".into());
    out.push(
        "Add your own: \"extensions\": { \"name\": { \"command\": \"...\" } }, then { \"show\": \"name\" }."
            .into(),
    );
    out.join("\n")
}
