import type { EngineInterface, Register } from 'claude-code'

const COMMAND = 'statusline-install'
const PREVIEW = 'statusline-preview'
const LAYOUT = 'statusline.json'
const SCRIPT = 'statusline-command.sh'
const BINARY = 'statusline'
const SETTER = 'statusline-settings.sh'
const EDITOR = 'statusline-editor.html'

const quote = (text: string) => `'${text.replaceAll("'", `'\\''`)}'`

/** Quotes a shell word only when it holds characters the shell would read. */
const word = (text: string) => (/^[\w./-]+$/.test(text) ? text : quote(text))

/** Package managers tried in order to install jq; `$s` is sudo, or '' as root or without sudo. */
const JQ_INSTALLERS = [
  ['brew', 'brew install jq'],
  ['apt-get', '$s apt-get update && $s apt-get install -y jq'],
  ['dnf', '$s dnf install -y jq'],
  ['yum', '$s yum install -y jq'],
  ['pacman', '$s pacman -Sy --noconfirm jq'],
  ['apk', '$s apk add jq'],
  ['zypper', '$s zypper install -y jq'],
  ['winget', 'winget install -e --id jqlang.jq'],
  ['scoop', 'scoop install jq'],
  ['choco', 'choco install -y jq'],
]

/** Shell lines that install jq when it is missing, and stop with a clear message when that fails. */
const jqInstallLines = () => [
  'has() { command -v "$1" > /dev/null 2>&1; }',
  'if ! has jq; then',
  '  echo "jq is not installed. Installing it..."',
  `  s=''`,
  '  [ "$(id -u)" = 0 ] || ! has sudo || s=sudo',
  ...JQ_INSTALLERS.map(
    ([tool, install], i) => `  ${i ? 'elif' : 'if'} has ${tool}; then { ${install}; } || true`,
  ),
  '  fi',
  '  if ! has jq; then',
  `    echo 'Could not install jq. Install it (https://jqlang.org/download/),' >&2`,
  `    echo 'or open a new terminal if it was just installed, then run this again.' >&2`,
  '    exit 1',
  '  fi',
  'fi',
]

/**
 * The script the person runs to set `statusLine`. Claude Code refuses a mod's
 * own write to a settings file, so the mod writes this script instead and
 * prints one short line to run it: a long pasted line can wrap and break.
 * It installs jq when missing, backs the file up first, and keeps it when jq
 * fails or gives no object.
 */
const settingsScript = (settingsPath: string, command: string) =>
  [
    '#!/bin/sh',
    '# Sets statusLine in settings.json. Written by /statusline-install.',
    'set -e',
    ...jqInstallLines(),
    `f=${quote(settingsPath)}`,
    `c=${quote(command)}`,
    `[ -f "$f" ] || echo '{}' > "$f"`,
    'cp "$f" "$f.bak"',
    `jq --arg c "$c" '.statusLine={type:"command",command:$c}' "$f.bak" > "$f.tmp"`,
    `jq -e 'type == "object"' "$f.tmp" > /dev/null`,
    'cat "$f.tmp" > "$f"',
    'rm "$f.tmp"',
    'echo "statusLine set in $f. Old file saved to $f.bak"',
    '',
  ].join('\n')

/** JSON for inside a <script>: no `</script>` or line separator can end it early. */
const scriptJson = (value: unknown) =>
  JSON.stringify(value)
    .replaceAll('<', '\\u003c')
    .replaceAll('\u2028', '\\u2028')
    .replaceAll('\u2029', '\\u2029')

const escapeHtml = (text: string) =>
  text.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!)

/** The editor page: scripts/customizer.html with the person's layout and its path filled in. */
const editorPage = (template: string, layoutText: string, layoutPath: string) => {
  const layout = parseSettings(layoutText)
  const fills: Record<string, string> = {
    __STATUSLINE_JSON__: scriptJson(layout),
    __STATUSLINE_PATH_JSON__: scriptJson(layoutPath),
    __STATUSLINE_PATH_HTML__: escapeHtml(layoutPath),
  }

  return template.replace(/__STATUSLINE_\w+?__/g, key => fills[key] ?? key)
}

/** The line the person pastes into Claude Code to get the editor as an artifact. */
const editorAsk = (editorPath: string) =>
  `Publish ${editorPath} as an artifact`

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

/** True for `/folder`; on Windows for `C:/folder` too. */
const isAbsolute = (path: string, isWindows: boolean) =>
  path.startsWith('/') || (isWindows && /^[A-Za-z]:\//.test(path))

/**
 * Resolves the config folder: argument, then $CLAUDE_CONFIG_DIR, then ~/.claude.
 * On Windows `\` becomes `/`, which Windows and bash both read.
 */
const resolveDir = (arg: string, configDir = '', home = '', isWindows = false) => {
  const slashes = (path: string) => (isWindows ? path.replaceAll('\\', '/') : path)
  const asked = slashes(arg.trim().replace(/^(["'])(.*)\1$/, '$2'))
  const base = slashes(home).replace(/\/+$/, '')
  const dir = asked || slashes(configDir) || (base && `${base}/.claude`)
  const full = base ? dir.replace(/^~(?=$|\/)/, () => base) : dir

  return full.replace(/\/+$/, '')
}

/** The config folder a command's argument asks for, and whether it can be used. */
const findDir = async ($: EngineInterface, arg: string) => {
  const isWindows = (await $.session.info()).platform === 'windows'
  // Windows names the home folder in USERPROFILE and sets no HOME of its own.
  const home = isWindows
    ? (await $.env.get('USERPROFILE')) || (await $.env.get('HOME'))
    : await $.env.get('HOME')
  const dir = resolveDir(arg, await $.env.get('CLAUDE_CONFIG_DIR'), home, isWindows)

  return { dir, isUsable: isAbsolute(dir, isWindows) }
}

/** The file in bin/ built for this machine, from `uname -sm`; '' when none is. */
const binaryFor = (uname: string) => {
  const [os, arch] = uname.trim().split(/\s+/)

  if (os === 'Darwin') return 'statusline-darwin'
  if (os === 'Linux' && arch === 'x86_64') return 'statusline-linux-x86_64'
  if (os === 'Linux' && (arch === 'aarch64' || arch === 'arm64')) {
    return 'statusline-linux-aarch64'
  }

  return ''
}

/** True when `statusLine` already runs the command, plain or (as older installs wrote it) quoted. */
const runsAlready = (statusLine: any, command: string, quoted: string) =>
  statusLine?.type === 'command' &&
  (statusLine.command === command || statusLine.command === quoted)

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await $.command.register({
      name: COMMAND,
      description: 'Install the status line into your Claude config folder',
      argumentHint: '[config-dir]',
    })
    await $.command.register({
      name: PREVIEW,
      description: 'Check statusline.json and preview the status line it gives',
      argumentHint: '[config-dir]',
    })

    return next(e)
  })

  on('command.run', { command: COMMAND }, async ($, e) => {
    const { dir, isUsable } = await findDir($, e.args)

    if (!dir) {
      return {
        text: [
          'Not installed: no config folder was found.',
          `Give it: /${COMMAND} <folder>`,
        ].join('\n'),
      }
    }

    if (!isUsable) {
      return { text: `Not installed: "${dir}" is not an absolute folder path.` }
    }

    const settingsPath = `${dir}/settings.json`
    const notes: string[] = []
    let step = ''
    let usesScript = false

    /** Runs a command; a failure to start counts as a non-zero exit. */
    const run = (argv: string[], stdin?: string) =>
      $.process.run(argv, stdin === undefined ? undefined : { stdin }).catch(() => ({
        exitCode: -1,
        stdout: '',
        stderr: '',
      }))

    /** Saves an existing `to` as `to`.bak first, and says so. */
    const backUp = async (to: string, save: () => Promise<void>) => {
      if (!(await $.fs.exists(to))) return
      await save()
      notes.push(`Old file saved to ${to}.bak`)
    }

    /** Installs the Rust binary; its settings command, or '' to use the script. */
    const installBinary = async () => {
      const uname = await run(['uname', '-sm'])
      const name = binaryFor(uname.exitCode === 0 ? uname.stdout : '')
      const from = `${$.plugin.root}/bin/${name}`

      if (!name || !(await $.fs.exists(from))) return ''

      const to = `${dir}/${BINARY}`
      const isSame = (await run(['cmp', '-s', from, to])).exitCode === 0

      if (!isSame) {
        await backUp(to, () => $.fs.copy(to, `${to}.bak`))
        await $.fs.copy(from, to)
        notes.push(`Wrote ${to}`)
      }
      await run(['chmod', '755', to])
      const ran = await run([to], '{}')

      if (ran.exitCode !== 0 || !ran.stdout) {
        notes.push(`Warning: ${to} did not run here; using the bash script instead.`)

        return ''
      }
      await writeStarter(to)

      return to
    }

    /** Writes the starter layout beside the binary, never over the person's own. */
    const writeStarter = async (binary: string) => {
      const layoutPath = `${dir}/${LAYOUT}`

      if (await $.fs.exists(layoutPath)) return
      const starter = await run([binary, '--starter'])

      if (starter.exitCode !== 0 || !starter.stdout) return
      await $.fs.write(layoutPath, starter.stdout)
      notes.push(
        `Wrote ${layoutPath}: edit it to choose the items, colors and separator,`,
        `then run /${PREVIEW} to check it.`,
      )
    }

    /** Installs the bash script, the fallback where no binary runs. */
    const installScript = async () => {
      const to = `${dir}/${SCRIPT}`
      const script = String(await $.fs.read(`${$.plugin.root}/scripts/${SCRIPT}`))
      const old = (await $.fs.exists(to)) ? String(await $.fs.read(to)) : null

      if (old !== script) {
        await backUp(to, () => $.fs.write(`${to}.bak`, old ?? ''))
        await $.fs.write(to, script)
        notes.push(`Wrote ${to}`)
      }

      return to
    }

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

      const binary = await installBinary()
      const target = binary || (await installScript())
      usesScript = !binary
      const quoted = usesScript ? `bash ${quote(target)}` : quote(target)
      // A plain path needs no quotes; older installs quoted it: same setting.
      const command = usesScript ? `bash ${word(target)}` : word(target)

      if (!runsAlready(settings.statusLine, command, quoted)) {
        const setter = `${dir}/${SETTER}`
        await $.fs.write(setter, settingsScript(settingsPath, command))
        step = `sh ${word(setter)}`
      }
    } catch (error) {
      return {
        text: [...notes, `Install failed: ${String(error)}`].join('\n'),
      }
    }

    const layoutPath = `${dir}/${LAYOUT}`
    const editorPath = `${dir}/${EDITOR}`
    const makesEditor = !usesScript && (await $.fs.exists(layoutPath))

    if (makesEditor) {
      try {
        const template = String(await $.fs.read(`${$.plugin.root}/scripts/customizer.html`))
        const layoutText = String(await $.fs.read(layoutPath))
        await $.fs.write(editorPath, editorPage(template, layoutText, layoutPath))
      } catch (error) {
        notes.push(`Warning: the editor page was not made: ${String(error)}`)
      }
    }
    const hasEditor = makesEditor && (await $.fs.exists(editorPath))
    const editorNote = [
      'To edit the status line in a page, paste this into Claude Code:',
      '',
      `\`${editorAsk(editorPath)}\``,
    ]

    const hasJq = !usesScript || (await run(['jq', '--version'])).exitCode === 0

    if (!hasJq) {
      notes.push('Warning: jq is not installed. The status line needs it.')
    }

    if (step) {
      notes.push(
        'One step left: a mod may not edit settings.json, so run this',
        'at the Claude Code prompt (drop the "! " to run it in a terminal):',
        '',
        `\`! ${step}\``,
        '',
      )
    }

    const editor = hasEditor ? ['', ...editorNote] : []

    if (notes.length === 0) {
      return { text: [`Already installed in ${dir}. Nothing changed.`, ...editor].join('\n') }
    }

    return {
      text: [...notes, 'Start a new session if the line does not show.', ...editor].join('\n'),
    }
  })

  on('command.run', { command: PREVIEW }, async ($, e) => {
    const { dir, isUsable } = await findDir($, e.args)
    const binary = `${dir}/${BINARY}`

    if (!isUsable || !(await $.fs.exists(binary))) {
      return {
        text: [
          `No status line binary in ${dir}. Run /${COMMAND} first.`,
          'Layouts need the binary: the bash fallback keeps the default layout.',
        ].join('\n'),
      }
    }

    const ran = await $.process.run([binary, '--check-config']).catch(error => ({
      exitCode: -1,
      stdout: '',
      stderr: String(error),
    }))

    return { text: [ran.stdout, ran.stderr].filter(Boolean).join('\n').trimEnd() }
  })
}
