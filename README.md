# statusline-installer

A Claude Code mod that installs a status line showing context, cost, model,
account email, fast mode, effort, folder, repository and branch.

The line is a small Rust program: about 5 ms a refresh, against about 50 ms
for the bash script it replaces and 95 ms for `statusline.js`. You choose
which items show, their order, colors and separators (see Customize).

## Install

Type this at the prompt of a terminal Claude Code session:

```
/plugin install statusline-installer --marketplace agrublev/statusline-installer
```

Answer `y` to add the marketplace, then pick a scope.

## Use

```
/statusline-install [config-dir]
```

The folder is the one you give, else `$CLAUDE_CONFIG_DIR`, else `~/.claude`.

It copies the build for your machine there as `statusline`, from `bin/`:
macOS (Intel and Apple silicon), Linux x86_64 and Linux arm64. On any other
machine, or if the build does not run, it writes `statusline-command.sh`
instead.

A mod may not edit `settings.json`, so the command then prints one line for
you to run, in a terminal or at the Claude Code prompt after `! `. That line
sets `statusLine` and keeps your other settings. Files that get replaced are
first saved as `.bak`.

## Customize

The install also writes `statusline.json` beside the binary (never over one
you have). Edit it to choose which items show, in what order, in what color,
and what goes between them. The line picks up changes on its next refresh.
Check your edits with:

```
/statusline-preview [config-dir]
```

It lists any mistakes, shows the line on sample values, and lists the items
you are not showing yet. A file with mistakes still works: the bad entries
are left out and a red `⚠ statusline.json` appears at the end of the line.
Delete the file to go back to the default look.

```json
{
  "separator": { "text": " ❯ ", "color": "green" },
  "items": [
    { "text": "🚀" },
    { "show": "context", "before": "Ctx ", "after": "%", "color": "green" },
    { "show": "model", "color": "cyan", "style": "bold" },
    { "show": "branch", "color": "#ff8800" },
    { "newline": true },
    { "show": "folder", "color": "blue", "style": "italic" }
  ],
  "unused": [
    { "show": "time", "color": "white" }
  ]
}
```

- `items` shows in order. An item with nothing to show is left out together
  with its separator.
- `unused` is never shown. It holds entries ready to move into `items`; the
  starter file lists every item you are not using there.
- `{ "newline": true }` starts a second row.
- `{ "text": "..." }` shows fixed text.

| Item | Shows | Default `before` / `after` |
|------|-------|-------------|
| `context` | context window used, `31` | `Ctx ` / `%` |
| `cost` | session cost, `1.50` | `$` |
| `model` | model name | |
| `email` | account email | |
| `fast` | `⚡FAST` in fast mode | |
| `effort` | effort level, or thinking `on`/`off` | `Effort: ` |
| `folder` | current folder, `~` for home | |
| `folder_name` | last part of the current folder | |
| `repo` | GitHub `owner/name` | |
| `branch` | git branch | |
| `lines` | lines added and removed, `+12 -3` | |
| `duration` | session time, `12m 05s` | |
| `time` | clock, `14:05` | |
| `version` | Claude Code version | `v` |
| `output_style` | output style name | |

Keys an entry may have:

| Key | Value |
|-----|-------|
| `before`, `after` | text around the value, inside its color |
| `text` | shown instead of the value, as `{ "show": "fast", "text": "🚀" }` |
| `color`, `background` | `black` `red` `green` `yellow` `blue` `magenta` `cyan` `white` `gray`, `bright_red` and the other `bright_` names (chalk's `greenBright` works too), a number `0`-`255`, or `"#rrggbb"` |
| `style` | `bold` `dim` `italic` `underline` `blink` `inverse` `strikethrough`, or a list of them |

`separator` takes `text`, `color`, `background` and `style`. Its color leaves
out the spaces around it.

### Extensions: your own items

Any command that prints one line can be an item, with no new build. Name it
under `extensions`, then show it like any other item:

```json
{
  "extensions": {
    "cache": {
      "command": "node \"$HOME/.claude/cache-tax-status/cache-tax.js\" --statusline",
      "description": "cache-tax: cache time left and cold cost",
      "sample": "cache 52m left · 122k · cold costs $0.98"
    },
    "day": { "command": "date +%a" }
  },
  "items": [
    { "show": "model" },
    { "newline": true },
    { "show": "cache", "color": "green" }
  ]
}
```

- `command` runs with `sh -c`. It gets Claude Code's status line JSON on
  stdin, the same JSON this line gets, and its first line of output is the value.
- A command that fails, prints nothing or takes over 1.5 s is left out, with its
  separator. Shown extensions run at the same time, so a refresh waits for the
  slowest one. A command must end on its own: give network calls their own
  timeout.
- `description` and `sample` are optional. They are what
  `/statusline-preview` and the editor show.
- A name may use letters, digits, `_` and `-`, and may not be a built-in
  item's name.
- The `cache` example runs [cache-tax](https://github.com/karanb192/cache-tax)'s
  status script. Install it as its README says.

A layout file now runs commands, so only use layout files you trust.

Layouts need the binary. The bash fallback always shows the default look.

## Needs

`git` for the branch in unusual repos. The bash fallback also needs `bash`
and `jq`.

## Develop

| Path | What |
|------|------|
| `scripts/statusline-command.sh` | The original. The Rust port prints exactly what it prints |
| `rust/app/src/port/` | The Rust port |
| `rust/app/src/port/layout.rs` | `statusline.json`: the items and the starter file |
| `rust/app-cases/` | The script's recorded output on 142 inputs |
| `bin/` | The builds the mod installs, committed |
| `hooks/register.ts` | The `/statusline-install` command |

```
npm test                  # the mod's tests (claude plugin test .)
npm run test:rust         # the port's branch lookup against real git (cargo test)
npm run build:binaries    # rebuild bin/ (macOS + Linux; Linux needs Docker)
npm run check:port        # replay the recorded cases against bin/statusline-darwin
```

To change what the line shows, change the script and the port together. Add
inputs for new behavior to `rust/app-cases/inputs.jsonl`. Then
record the script again and check the port against it:

```
npm run record:port       # needs rust-anything (npm i -g rust-anything)
npm run build:binaries
```

The branch is read from `.git/HEAD`. Its cases are Rust tests
(`rust/app/src/port/branch_tests.rs`), not recordings: git cannot commit the
`.git` folders they need. The port runs `git` instead where that
could differ: a `GIT_*` variable that changes lookup, a bare repo, another
user's repo, a `HEAD` that is not a plain branch, or a branch name a tag
shares.

## Release

1. Change the script and the port, and record the cases again.
2. `npm run build:binaries`, which ends with the replay check.
3. `npm test`.
4. Bump `version` in `.claude-plugin/plugin.json`, then commit `bin/` with
   the source.

![](assets/screenshot-20261201-052531.png)
