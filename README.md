# statusline-installer

A Claude Code mod that installs a status line showing context, cost, model,
account email, fast mode, effort, folder, repository and branch.

The line is a small Rust program: about 5 ms a refresh, against about 50 ms
for the bash script it replaces and 95 ms for `statusline.js`.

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

## Needs

`git` for the branch in unusual repos. The bash fallback also needs `bash`
and `jq`.

## Develop

| Path | What |
|------|------|
| `scripts/statusline-command.sh` | The original. The Rust port prints exactly what it prints |
| `rust/app/src/port/` | The Rust port |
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
