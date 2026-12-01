# statusline-installer

A Claude Code mod that installs a status line showing context, cost, model,
account email, fast mode, effort, folder, repository and branch.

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

It writes `statusline-command.sh` there. A mod may not edit `settings.json`,
so the command then prints one line for you to run, in a terminal or at the
Claude Code prompt after `! `. That line sets `statusLine` and keeps your other
settings. Files that get replaced are first saved as `.bak`.

## Needs

`bash`, `jq` and `git`.
