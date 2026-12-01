import { expect, test } from 'claude-code/testing'

const RUN = {
  command: 'statusline-install',
  args: '',
  origin: { kind: 'composer' },
  presentation: { isFullscreen: false, columns: 120 },
} as const

const SETTINGS = '/cfg/settings.json'
const SCRIPT = '/cfg/statusline-command.sh'

// Stands for the engine: an in-memory disk and an environment.
const fake = (on: any, files: Record<string, string>) => {
  on('env.get', (_: unknown, e: { name: string }) => ({
    value: e.name === 'CLAUDE_CONFIG_DIR' ? '/cfg' : '/home/me',
  }))
  on('fs.exists', (_: unknown, e: { path: string }) => ({
    value: e.path in files,
  }))
  on('fs.read', (_: unknown, e: { path: string }) => ({
    value: e.path.includes('/scripts/') ? 'NEW SCRIPT' : files[e.path],
  }))
  on('fs.write', (_: unknown, e: { path: string; text: string }) => {
    // As the engine does: a mod may not write a settings file.
    if (e.path.endsWith('/settings.json')) {
      throw new Error('settings file is not for plugins to write')
    }
    files[e.path] = e.text

    return { value: undefined }
  })
  on('process.run', () => ({
    value: { exitCode: 0, stdout: '', stderr: '' },
  }))

  return files
}

test('a fresh folder gets the script and the line to run', async ($, on) => {
  const files = fake(on, {})
  const ran = await $.command.run(RUN)

  expect(files[SCRIPT]).toBe('NEW SCRIPT')
  expect(files[SETTINGS]).toBe(undefined)
  expect(ran.text?.includes(`f='${SETTINGS}';`)).toBe(true)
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
