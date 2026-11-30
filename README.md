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

It writes `statusline-command.sh` there and sets `statusLine` in
`settings.json`. Files it replaces are first saved as `.bak`.

## Needs

`bash`, `jq` and `git`.
