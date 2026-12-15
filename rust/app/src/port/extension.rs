//! Extensions: items a layout adds as shell commands, under `"extensions"` in
//! `statusline.json`, so a new item needs no new binary:
//!
//! ```json
//! "extensions": { "cache": { "command": "node ~/x.js", "description": "...", "sample": "..." } }
//! ```
//!
//! Each one the layout shows runs as `sh -c <command>` with Claude Code's JSON on
//! stdin, all of them at once; the first line it prints is the item's value. One
//! that fails, prints nothing or is not done in time is left out.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::layout::{ITEMS, string, unknown_keys};

/// How long the shown extensions together may take; slower ones are left out.
pub const TIMEOUT: Duration = Duration::from_millis(1500);

#[derive(Clone, Debug, PartialEq)]
pub struct Extension {
    pub name: String,
    pub command: String,
    /// Said in `--check-config` and the editor.
    pub description: String,
    /// What previews show for it.
    pub sample: String,
}

/// Reads `"extensions"`; a bad one is left out and named in `mistakes`.
pub fn read(value: Option<&Value>, mistakes: &mut Vec<String>) -> Vec<Extension> {
    let Some(value) = value else {
        return Vec::new();
    };
    let Some(map) = value.as_object() else {
        mistakes.push("extensions: use { \"name\": { \"command\": \"...\" } }".into());
        return Vec::new();
    };
    map.iter()
        .filter_map(|(name, entry)| match read_one(name, entry) {
            Ok((extension, found)) => {
                mistakes.extend(found);
                Some(extension)
            }
            Err(mistake) => {
                mistakes.push(mistake);
                None
            }
        })
        .collect()
}

fn read_one(name: &str, entry: &Value) -> Result<(Extension, Vec<String>), String> {
    let at = format!("extensions.{name}.");
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    if name.is_empty() || !name.chars().all(is_word) {
        return Err(format!(
            "extensions.{name}: use letters, digits, _ and - in a name"
        ));
    }
    if ITEMS.iter().any(|(item, ..)| *item == name) {
        return Err(format!(
            "extensions.{name}: {name} is a built-in item, pick another name"
        ));
    }
    let Some(map) = entry.as_object() else {
        return Err(format!("extensions.{name}: use {{ \"command\": \"...\" }}"));
    };
    let mut found = Vec::new();
    unknown_keys(map, &["command", "description", "sample"], &at, &mut found);
    let command = string(map, "command", &at, &mut found)
        .filter(|command| !command.trim().is_empty())
        .ok_or_else(|| format!("{at}command: needed, the shell command that prints the value"))?;
    let extension = Extension {
        name: name.to_string(),
        command,
        description: string(map, "description", &at, &mut found).unwrap_or_default(),
        sample: string(map, "sample", &at, &mut found).unwrap_or_default(),
    };
    Ok((extension, found))
}

/// The value of each extension, all run at once on `input`; '' for one that shows nothing.
pub fn run_all(
    extensions: &[&Extension],
    input: &str,
    timeout: Duration,
) -> HashMap<String, String> {
    let deadline = Instant::now() + timeout;
    let started: Vec<_> = extensions
        .iter()
        .map(|extension| (extension.name.clone(), start(&extension.command, input)))
        .collect();
    started
        .into_iter()
        .map(|(name, running)| {
            let value = running.map(|running| finish(running, deadline));
            (name, value.unwrap_or_default())
        })
        .collect()
}

struct Running {
    child: Child,
    output: Receiver<Vec<u8>>,
}

/// Starts `sh -c <command>` in a process group of its own, `input` on its stdin.
fn start(command: &str, input: &str) -> Option<Running> {
    let mut child = Command::new("/bin/sh")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .ok()?;
    // Threads, so a command that never reads or never ends cannot hold the line up.
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.to_owned();
        std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
    }
    let (sender, output) = mpsc::channel();
    if let Some(mut stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let _ = stdout.read_to_end(&mut out);
            let _ = sender.send(out);
        });
    }
    Some(Running { child, output })
}

/// Its first line, or '' when it fails or is still running at `deadline`.
fn finish(mut running: Running, deadline: Instant) -> String {
    let left = deadline.saturating_duration_since(Instant::now());
    let Ok(out) = running.output.recv_timeout(left) else {
        stop(&mut running.child);
        return String::new();
    };
    match running.child.wait() {
        Ok(status) if status.success() => String::from_utf8_lossy(&out)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

/// Kills the command and whatever it started: it leads its own process group.
fn stop(child: &mut Child) {
    if let Ok(pid) = i32::try_from(child.id()) {
        // SAFETY: kill(2) only sends a signal. `-pid` names the process group this
        // child leads (`process_group(0)`), so nothing outside that group is signalled.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extension(name: &str, command: &str) -> Extension {
        Extension {
            name: name.into(),
            command: command.into(),
            description: String::new(),
            sample: String::new(),
        }
    }

    fn run(command: &str, input: &str, timeout: Duration) -> String {
        let one = extension("x", command);
        run_all(&[&one], input, timeout)
            .remove("x")
            .unwrap_or_default()
    }

    #[test]
    fn the_value_is_the_first_line_printed_for_the_input() {
        let command = r#"read -r json; printf 'got %s\nsecond row\n' "$json""#;
        assert_eq!(run(command, r#"{"a":1}"#, TIMEOUT), r#"got {"a":1}"#);
    }

    #[test]
    fn a_failing_or_missing_command_shows_nothing() {
        assert_eq!(run("echo half; exit 1", "{}", TIMEOUT), "");
        assert_eq!(run("/no/such/command", "{}", TIMEOUT), "");
    }

    #[test]
    fn a_slow_command_is_stopped_and_shows_nothing() {
        let started = Instant::now();
        assert_eq!(
            run("sleep 5; echo late", "{}", Duration::from_millis(300)),
            ""
        );
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn extensions_run_side_by_side() {
        let (a, b) = (
            extension("a", "sleep 0.4; echo A"),
            extension("b", "sleep 0.4; echo B"),
        );
        let started = Instant::now();
        let values = run_all(&[&a, &b], "{}", TIMEOUT);
        assert_eq!((values["a"].as_str(), values["b"].as_str()), ("A", "B"));
        assert!(started.elapsed() < Duration::from_millis(750));
    }

    #[test]
    fn a_bad_extension_is_left_out_and_named() {
        let value: Value = serde_json::from_str(
            r#"{"ok":{"command":"date","sample":"Mon"},"model":{"command":"x"},
                "none":{},"bad name":{"command":"x"},"odd":{"command":"x","colour":1}}"#,
        )
        .unwrap();
        let mut mistakes = Vec::new();
        let read = read(Some(&value), &mut mistakes);
        let names: Vec<&str> = read.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["ok", "odd"]);
        assert_eq!(read[0].sample, "Mon");
        assert_eq!(
            mistakes,
            [
                "extensions.model: model is a built-in item, pick another name",
                "extensions.none.command: needed, the shell command that prints the value",
                "extensions.bad name: use letters, digits, _ and - in a name",
                "extensions.odd.colour: unknown key (use command, description, sample)",
            ]
        );
    }
}
