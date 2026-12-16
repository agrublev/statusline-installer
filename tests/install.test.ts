import { expect, test } from 'claude-code/testing'

const RUN = {
  command: 'statusline-install',
  args: '',
  origin: { kind: 'composer' },
  presentation: { isFullscreen: false, columns: 120 },
} as const

const SETTINGS = '/cfg/settings.json'
const SCRIPT = '/cfg/statusline-command.sh'

const BINARY = '/cfg/statusline'
const SETTER = '/cfg/statusline-settings.sh'
const LAYOUT = '/cfg/statusline.json'
const EDITOR = '/cfg/statusline-editor.html'
const TEMPLATE = 'const FILE=__STATUSLINE_JSON__; const PATH=__STATUSLINE_PATH_JSON__; <code>__STATUSLINE_PATH_HTML__</code>'

/** Where the engine runs: its platform and variables. An unset one reads as undefined. */
interface Host {
  platform: string
  env: Record<string, string>
}

const UNIX: Host = { platform: 'macos', env: { CLAUDE_CONFIG_DIR: '/cfg', HOME: '/home/me' } }
/** Windows outside Git Bash: no HOME, the home folder is in USERPROFILE. */
const WINDOWS: Host = { platform: 'windows', env: { USERPROFILE: 'C:\\Users\\me' } }
const WIN = 'C:/Users/me/.claude'

/**
 * The file written at a Windows path. These tests run on a Mac or Linux
 * engine, which reads `C:/x` as a folder under the working directory, so the
 * fake's disk holds it under a longer name that ends with the path.
 */
const windowsFile = (files: Record<string, string>, path: string) =>
  files[Object.keys(files).find(name => name.endsWith(`/${path}`)) ?? '']

interface Machine {
  /** What `uname -sm` prints. */
  machine?: string
  /** What the installed binary prints on `{}`; '' when it fails to run. */
  line?: string
}

/** A path in the plugin's bin/: a shipped build, present only with `shipped`. */
const isShipped = (path: string) => /\/bin\/statusline-[\w-]+$/.test(path)

// Stands for the engine: an in-memory disk and an environment. Without
// `shipped`, uname prints nothing, so no binary is found.
const fake = (
  on: any,
  files: Record<string, string>,
  shipped?: Machine,
  host: Host = UNIX,
) => {
  const { machine = 'Darwin arm64', line = 'a status line' } = shipped ?? {}
  on('session.info', () => ({ value: { platform: host.platform } }))
  on('env.get', (_: unknown, e: { name: string }) => ({ value: host.env[e.name] }))
  on('fs.exists', (_: unknown, e: { path: string }) => ({
    value: e.path in files || (shipped !== undefined && isShipped(e.path)),
  }))
  on('fs.copy', (_: unknown, e: { from: string; to: string }) => {
    files[e.to] = isShipped(e.from) ? `BUILD ${e.from.split('/').pop()}` : files[e.from]

    return { value: undefined }
  })
  on('fs.read', (_: unknown, e: { path: string }) => ({
    value: e.path.endsWith('/customizer.html')
      ? TEMPLATE
      : e.path.includes('/scripts/')
        ? 'NEW SCRIPT'
        : files[e.path],
  }))
  on('fs.write', (_: unknown, e: { path: string; text: string }) => {
    // As the engine does: a mod may not write a settings file.
    if (e.path.endsWith('/settings.json')) {
      throw new Error('settings file is not for plugins to write')
    }
    files[e.path] = e.text

    return { value: undefined }
  })
  on('process.run', (_: unknown, e: { argv: string[] }) => {
    const [cmd, ...args] = e.argv
    const answer = (exitCode: number, stdout = '') => ({
      value: { exitCode, stdout, stderr: '' },
    })
    if (!shipped) return answer(0)
    if (cmd === 'uname') return answer(0, `${machine}\n`)
    if (cmd === 'cmp') {
      return answer(files[args[2]] === `BUILD ${args[1].split('/').pop()}` ? 0 : 1)
    }
    if (cmd === BINARY && args[0] === '--starter') return answer(0, 'STARTER')
    if (cmd === BINARY && args[0] === '--check-config') return answer(1, 'REPORT\n')
    if (cmd === BINARY) return answer(line ? 0 : 1, line)

    return answer(0)
  })

  return files
}

test('a fresh folder gets the script and the line to run', async ($, on) => {
  const files = fake(on, {})
  const ran = await $.command.run(RUN)

  expect(files[SCRIPT]).toBe('NEW SCRIPT')
  expect(files[SETTINGS]).toBe(undefined)
  expect(ran.text?.includes(`\`! sh ${SETTER}\``)).toBe(true)
  expect(files[SETTER]?.includes(`f='${SETTINGS}'`)).toBe(true)
})

test('the settings script installs jq before it uses it', async ($, on) => {
  const files = fake(on, {})
  await $.command.run(RUN)
  const setter = files[SETTER] ?? ''

  expect(setter.includes('if ! has jq; then')).toBe(true)
  expect(setter.includes('apt-get install -y jq')).toBe(true)
  expect(setter.includes('brew install jq')).toBe(true)
  expect(setter.indexOf('has jq')).toBeLessThan(setter.indexOf('jq --arg'))
})

test('settings are left to the person, an old script is kept', async ($, on) => {
  const before = '{"theme":"auto","statusLine":{"type":"command","command":"x"}}'
  const files = fake(on, { [SETTINGS]: before, [SCRIPT]: 'OLD' })
  const ran = await $.command.run(RUN)

  expect(files[SETTINGS]).toBe(before)
  expect(files[`${SCRIPT}.bak`]).toBe('OLD')
  expect(ran.text?.includes('One step left')).toBe(true)
})

test('an installed folder is left alone', async ($, on) => {
  const before = `{"statusLine":{"type":"command","command":"bash ${SCRIPT}"}}`
  const files = fake(on, { [SETTINGS]: before, [SCRIPT]: 'NEW SCRIPT' })
  const ran = await $.command.run(RUN)

  expect(ran.text).toBe('Already installed in /cfg. Nothing changed.')
  expect(Object.keys(files).length).toBe(2)
})

test('broken settings stop the install before any write', async ($, on) => {
  const files = fake(on, { [SETTINGS]: '{ nope' })
  await $.command.run(RUN)

  expect(files[SETTINGS]).toBe('{ nope')
  expect(files[SCRIPT]).toBe(undefined)
})

test('a relative folder is refused', async ($, on) => {
  const files = fake(on, {})
  await $.command.run({ ...RUN, args: 'here' })

  expect(Object.keys(files).length).toBe(0)
})

test('Windows finds the folder from USERPROFILE', async ($, on) => {
  const files = fake(on, {}, undefined, WINDOWS)
  const ran = await $.command.run(RUN)

  expect(windowsFile(files, `${WIN}/statusline-command.sh`)).toBe('NEW SCRIPT')
  expect(
    windowsFile(files, `${WIN}/statusline-settings.sh`)?.includes(`f='${WIN}/settings.json'`),
  ).toBe(true)
  expect(ran.text?.includes(`\`! sh '${WIN}/statusline-settings.sh'\``)).toBe(true)
})

test('on Windows USERPROFILE wins over a HOME set for other tools', async ($, on) => {
  const files = fake(on, {}, undefined, { ...WINDOWS, env: { ...WINDOWS.env, HOME: 'D:\\git-home' } })
  await $.command.run(RUN)

  expect(windowsFile(files, `${WIN}/statusline-command.sh`)).toBe('NEW SCRIPT')
})

test('a Windows folder argument is taken, backslashes and all', async ($, on) => {
  const files = fake(on, {}, undefined, WINDOWS)
  await $.command.run({ ...RUN, args: 'D:\\cfg\\' })

  expect(windowsFile(files, 'D:/cfg/statusline-command.sh')).toBe('NEW SCRIPT')
})

test('a tilde argument opens from the Windows home', async ($, on) => {
  const files = fake(on, {}, undefined, WINDOWS)
  await $.command.run({ ...RUN, args: '~/alt' })

  expect(windowsFile(files, 'C:/Users/me/alt/statusline-command.sh')).toBe('NEW SCRIPT')
})

test('off Windows a drive path is refused, as no folder is there', async ($, on) => {
  const files = fake(on, {})
  const ran = await $.command.run({ ...RUN, args: 'C:\\cfg' })

  expect(Object.keys(files).length).toBe(0)
  expect(ran.text?.includes('is not an absolute folder path')).toBe(true)
})

test('off Windows HOME is the home, whatever USERPROFILE says', async ($, on) => {
  const env = { HOME: '/home/me', USERPROFILE: 'C:\\Users\\me' }
  const files = fake(on, {}, undefined, { platform: 'wsl', env })
  await $.command.run(RUN)

  expect(files['/home/me/.claude/statusline-command.sh']).toBe('NEW SCRIPT')
  expect(Object.keys(files).every(name => name.startsWith('/home/me/.claude/'))).toBe(true)
})

test('no home folder at all asks for a folder', async ($, on) => {
  const files = fake(on, {}, undefined, { platform: 'windows', env: {} })
  const ran = await $.command.run(RUN)

  expect(Object.keys(files).length).toBe(0)
  expect(ran.text?.includes('/statusline-install <folder>')).toBe(true)
})

test('a Mac gets the universal binary, run without bash', async ($, on) => {
  const files = fake(on, {}, {})
  const ran = await $.command.run(RUN)

  expect(files[BINARY]).toBe('BUILD statusline-darwin')
  expect(files[LAYOUT]).toBe('STARTER')
  expect(files[SCRIPT]).toBe(undefined)
  expect(files[SETTER]?.includes(`c='${BINARY}'`)).toBe(true)
  expect(ran.text?.includes('jq is not installed')).toBe(false)
})

test('Linux on ARM gets its own build', async ($, on) => {
  const files = fake(on, {}, { machine: 'Linux aarch64' })
  await $.command.run(RUN)

  expect(files[BINARY]).toBe('BUILD statusline-linux-aarch64')
})

test('an old binary is kept as .bak, an older script install moves over', async ($, on) => {
  const before = `{"statusLine":{"type":"command","command":"bash ${SCRIPT}"}}`
  const files = fake(on, { [SETTINGS]: before, [BINARY]: 'OLD' }, {})
  const ran = await $.command.run(RUN)

  expect(files[`${BINARY}.bak`]).toBe('OLD')
  expect(files[BINARY]).toBe('BUILD statusline-darwin')
  expect(files[SETTINGS]).toBe(before)
  expect(ran.text?.includes('One step left')).toBe(true)
})

test('an installed binary is left alone', async ($, on) => {
  const before = `{"statusLine":{"type":"command","command":"${BINARY}"}}`
  const files = fake(
    on,
    { [SETTINGS]: before, [BINARY]: 'BUILD statusline-darwin', [LAYOUT]: 'MINE' },
    {},
  )
  const ran = await $.command.run(RUN)

  expect(ran.text?.startsWith('Already installed in /cfg. Nothing changed.')).toBe(true)
  expect(ran.text?.includes(`\`Publish ${EDITOR} as an artifact\``)).toBe(true)
  expect(files[EDITOR]).toBe(`const FILE=null; const PATH="${LAYOUT}"; <code>${LAYOUT}</code>`)
  expect(files[LAYOUT]).toBe('MINE')
})

test('a binary that does not run falls back to the script', async ($, on) => {
  const files = fake(on, {}, { line: '' })
  const ran = await $.command.run(RUN)

  expect(files[SCRIPT]).toBe('NEW SCRIPT')
  expect(ran.text?.includes('did not run here')).toBe(true)
  expect(files[SETTER]?.includes(`c='bash ${SCRIPT}'`)).toBe(true)
})

test('a machine with no build gets the script', async ($, on) => {
  const files = fake(on, {}, { machine: 'FreeBSD amd64' })
  await $.command.run(RUN)

  expect(files[BINARY]).toBe(undefined)
  expect(files[SCRIPT]).toBe('NEW SCRIPT')
})

const PREVIEW = { ...RUN, command: 'statusline-preview' } as const

test('the preview shows what the binary says about the layout', async ($, on) => {
  fake(on, { [BINARY]: 'BUILD statusline-darwin' }, {})
  const ran = await $.command.run(PREVIEW)

  expect(ran.text).toBe('REPORT')
})

test('the preview asks for an install when there is no binary', async ($, on) => {
  fake(on, {})
  const ran = await $.command.run(PREVIEW)

  expect(ran.text?.startsWith('No status line binary in /cfg. Run /statusline-install first.')).toBe(true)
})

test('the preview finds a Windows folder too', async ($, on) => {
  fake(on, {}, undefined, WINDOWS)
  const ran = await $.command.run(PREVIEW)

  expect(ran.text?.startsWith(`No status line binary in ${WIN}.`)).toBe(true)
})

test('the bash fallback gets no layout file and no editor', async ($, on) => {
  const files = fake(on, {}, { machine: 'FreeBSD amd64' })
  const ran = await $.command.run(RUN)

  expect(files[LAYOUT]).toBe(undefined)
  expect(files[EDITOR]).toBe(undefined)
  expect(ran.text?.includes('Publish')).toBe(false)
})

test('the editor gets the layout, made safe for a script tag', async ($, on) => {
  const layout = '{"items":[{"text":"</script>"}]}'
  const files = fake(on, { [LAYOUT]: layout }, {})
  const ran = await $.command.run(RUN)

  expect(files[EDITOR]?.includes('{"items":[{"text":"\\u003c/script>"}]}')).toBe(true)
  expect(ran.text?.includes(`\`Publish ${EDITOR} as an artifact\``)).toBe(true)
})
