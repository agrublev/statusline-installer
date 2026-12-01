import type { Register } from 'claude-code'

const COMMAND = 'statusline-install'
const SCRIPT = 'statusline-command.sh'

const quote = (text: string) => `'${text.replaceAll("'", `'\\''`)}'`

/**
 * The shell line the person runs to set `statusLine`. Claude Code refuses a
 * mod's own write to a settings file, so the mod never makes that change.
 * It backs the file up first and leaves it alone when jq fails.
 */
const settingsLine = (settingsPath: string, command: string) =>
  [
    `f=${quote(settingsPath)};`,
    `[ -f "$f" ] || echo '{}' > "$f";`,
    'cp "$f" "$f.bak" &&',
    `jq --arg c ${quote(command)} '.statusLine={type:"command",command:$c}' "$f.bak" > "$f.tmp" &&`,
    'cat "$f.tmp" > "$f" && rm "$f.tmp"',
  ].join(' ')

/** Parses settings.json text; null when it is not a JSON object. */
const parseSettings = (text: string) => {
  try {
    const value = JSON.parse(text)
    const isObject =
      typeof value === 'object' && value !== null && !Array.isArray(value)

    return isObject ? value : null
  } catch {
    return null
  }
}

/** Resolves the config folder: argument, then $CLAUDE_CONFIG_DIR, then ~/.claude. */
const resolveDir = (arg: string, configDir = '', home = '') => {
  const asked = arg.trim().replace(/^(["'])(.*)\1$/, '$2')
  const dir = asked || configDir || (home && `${home}/.claude`)
  const full = home ? dir.replace(/^~(?=$|\/)/, () => home) : dir

  return full.replace(/\/+$/, '')
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await $.command.register({
      name: COMMAND,
      description: 'Install the status line into your Claude config folder',
      argumentHint: '[config-dir]',
    })

    return next(e)
  })

  on('command.run', { command: COMMAND }, async ($, e) => {
    const dir = resolveDir(
      e.args,
      await $.env.get('CLAUDE_CONFIG_DIR'),
      await $.env.get('HOME'),
    )

    if (!dir.startsWith('/')) {
      return { text: `Not installed: "${dir}" is not an absolute folder path.` }
    }

    const scriptPath = `${dir}/${SCRIPT}`
    const settingsPath = `${dir}/settings.json`
    const notes: string[] = []
    let step = ''

    try {
      // Read and check everything before the first write.
      const hasSettings = await $.fs.exists(settingsPath)
      const before = hasSettings ? String(await $.fs.read(settingsPath)) : ''
      const settings = hasSettings ? parseSettings(before) : {}

      if (!settings) {
        return {
          text: `Not installed: ${settingsPath} is not a valid JSON object. Nothing was changed.`,
        }
      }

      const script = String(
        await $.fs.read(`${$.plugin.root}/scripts/${SCRIPT}`),
      )
      const old = (await $.fs.exists(scriptPath))
        ? String(await $.fs.read(scriptPath))
        : null

      if (old !== script) {
        if (old !== null) {
          await $.fs.write(`${scriptPath}.bak`, old)
          notes.push(`Old script saved to ${scriptPath}.bak`)
        }
        await $.fs.write(scriptPath, script)
        notes.push(`Wrote ${scriptPath}`)
      }

      const command = `bash ${quote(scriptPath)}`
      const current = settings.statusLine?.command
      // The shell installer wrote the path unquoted: that is the same setting.
      const isSet =
        settings.statusLine?.type === 'command' &&
        (current === command ||
          (/^[\w./-]+$/.test(scriptPath) && current === `bash ${scriptPath}`))

      if (!isSet) {
        step = settingsLine(settingsPath, command)
      }
    } catch (error) {
      return {
        text: [...notes, `Install failed: ${String(error)}`].join('\n'),
      }
    }

    const hasJq = await $.process.run(['jq', '--version']).then(
      ran => ran.exitCode === 0,
      () => false,
    )

    if (!hasJq) {
      notes.push('Warning: jq is not installed. The status line needs it.')
    }

    if (step) {
      notes.push(
        'One step left: a mod may not edit settings.json, so run this yourself',
        '(in a terminal, or here after "! "):',
        '',
        step,
        '',
      )
    }

    if (notes.length === 0) {
      return { text: `Already installed in ${dir}. Nothing changed.` }
    }

    return {
      text: [...notes, 'Start a new session if the line does not show.'].join('\n'),
    }
  })
}
