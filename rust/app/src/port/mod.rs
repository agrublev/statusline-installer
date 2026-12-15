//! The status line, as `scripts/statusline-command.sh` prints it, without bash, jq or
//! (usually) git, laid out by `statusline.json` when there is one. Field quirks follow
//! the script: see `fields`.

mod branch;
mod check;
mod config;
mod extension;
mod jq;
mod layout;
mod render;
mod style;
mod values;

use std::io::{Read, Write};

use serde_json::Value;

/// Reads Claude Code's JSON on stdin and prints the line (no trailing newline).
/// `--check-config` and `--starter` print help for editing the layout instead.
pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--check-config") => std::process::exit(check::run()),
        Some("--starter") => {
            print!("{}", layout::STARTER);
            return;
        }
        _ => {}
    }
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    let input = clean(&input);
    let layout = render::load_layout();
    let shown = layout.shown_extensions();
    let added = extension::run_all(&shown, &input, extension::TIMEOUT);
    let values = values::Values::new(&input).with_extensions(added);
    let line = render::render(&layout, &values, true);
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(line.as_bytes());
    let _ = out.flush();
}

/// Text as bash holds it: NUL bytes dropped; invalid UTF-8 replaced, as jq does.
fn clean(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\0', "")
}

pub(crate) fn env(name: &str) -> String {
    std::env::var_os(name)
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The script's jq program, one field per line, read back line by line: a value
/// with a newline in it shifts the later fields, exactly as in the script.
pub(crate) fn fields(input: &str) -> Vec<String> {
    let empty = Value::String(String::new());
    let mut text = String::new();
    for value in jq::values(input) {
        if let Ok(row) = row(&value, &empty) {
            for field in row {
                text.push_str(&field);
                text.push('\n');
            }
        }
    }
    text.replace('\0', "").lines().map(str::to_string).collect()
}

fn row(v: &Value, empty: &Value) -> Result<[String; 7], jq::JqError> {
    use jq::{alt, index, path, raw_output, truthy};
    let ctx = jq::to_string(alt(path(v, &["context_window", "used_percentage"]), empty)?);
    let cost = jq::to_string(alt(path(v, &["cost", "total_cost_usd"]), empty)?);
    let model = raw_output(alt(path(v, &["model", "display_name"]), empty)?);
    let level = path(v, &["effort", "level"])?;
    let effort = if truthy(level) {
        raw_output(level)
    } else {
        match path(v, &["thinking", "enabled"])? {
            Value::Bool(true) => "on".into(),
            Value::Bool(false) => "off".into(),
            _ => String::new(),
        }
    };
    let workspace_dir = path(v, &["workspace", "current_dir"])?;
    let cwd = raw_output(alt(Ok(workspace_dir), alt(index(v, "cwd"), empty)?)?);
    let repo = path(v, &["workspace", "repo"])?;
    let repo = if truthy(repo) {
        match (
            alt(index(repo, "owner"), empty)?,
            alt(index(repo, "name"), empty)?,
        ) {
            (Value::String(owner), Value::String(name)) => format!("{owner}/{name}"),
            _ => return Err(jq::JqError), // jq cannot add a non-string to "/".
        }
    } else {
        String::new()
    };
    let fast = if *index(v, "fast_mode")? == Value::Bool(true) {
        "1"
    } else {
        ""
    };
    Ok([ctx, cost, model, effort, cwd, repo, fast.into()])
}

/// The script's `case` guard: non-empty, only digits and dots.
pub(crate) fn is_plain_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

/// What bash 3.2's printf makes of the argument: the number, or 0 when it is not one.
pub(crate) fn printf_number(text: &str) -> f64 {
    text.parse().unwrap_or(0.0)
}

/// `jq -r '.oauthAccount.emailAddress // empty'` on the config, as `$(...)` keeps it.
pub(crate) fn email() -> String {
    let folder = Some(env("CLAUDE_CONFIG_DIR"))
        .filter(|dir| !dir.is_empty())
        .unwrap_or_else(|| env("HOME"));
    let file = format!("{folder}/.claude.json");
    if !std::path::Path::new(&file).is_file() {
        return String::new();
    }
    let Ok(bytes) = std::fs::read(&file) else {
        return String::new();
    };
    let mut text = String::new();
    for account in config::accounts(&String::from_utf8_lossy(&bytes)) {
        let Ok(account) = account else { continue };
        let found = jq::alt(jq::index(&account, "emailAddress"), &Value::Null);
        if let Ok(found) = found
            && jq::truthy(found)
        {
            text.push_str(&jq::raw_output(found));
            text.push('\n');
        }
    }
    text.replace('\0', "").trim_end_matches('\n').to_string()
}

/// `~` for the home folder, as the script's `case` does (HOME taken literally).
pub(crate) fn shorten_home(cwd: &str, home: &str) -> String {
    if cwd == home {
        return "~".into();
    }
    match cwd.strip_prefix(home).filter(|rest| rest.starts_with('/')) {
        Some(rest) => format!("~{rest}"),
        None => cwd.to_string(),
    }
}
