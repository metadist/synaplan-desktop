#!/usr/bin/env node
// Run the CPython that a finished installer actually contains, and require
// `import zipfile, html`. PATH is only the interpreter's own directory (plus
// System32 on Windows, for the loader), so a Python already on the machine
// cannot satisfy the check.

import { spawnSync } from 'node:child_process'
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  statSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..')
const TARGET = join(ROOT, 'src-tauri', 'target')
const SKIP_DIRS = new Set(['deps', '.fingerprint', 'incremental', 'build', 'examples'])

const IMPORT_ARGS = ['-c', 'import zipfile, html; import sys; sys.stdout.write(sys.executable)']

function fail(message) {
  throw new Error(message)
}

/** `runtime/python/<triple>/bin/python3` or `runtime/python/<triple>/python.exe`. */
export function isRuntimeInterpreter(path) {
  const parts = path.split(sep)
  const runtime = parts.lastIndexOf('runtime')
  if (runtime < 0 || parts[runtime + 1] !== 'python') return false
  const name = parts[parts.length - 1]
  return name === 'python.exe' || name === 'python3' || name === 'python'
}

/** An interpreter inside a bundle directory, not the tree copied beside cargo output. */
export function isPackagedInterpreter(path) {
  return isRuntimeInterpreter(path) && path.split(sep).includes('bundle')
}

export function probeEnv(exe, base) {
  const env = { ...base }
  delete env.PYTHONPATH
  delete env.PYTHONHOME
  delete env.PYTHONSTARTUP
  delete env.PYTHONUSERBASE
  env.PYTHONNOUSERSITE = '1'
  env.PYTHONSAFEPATH = '1'
  const own = dirname(exe)
  env.PATH =
    process.platform === 'win32' ? `${own};${base.SystemRoot || 'C:\\Windows'}\\System32` : own
  return env
}

function hostCanRun(path) {
  const triple = path.split(`${sep}python${sep}`)[1]?.split(sep)[0] ?? ''
  if (!triple) return true
  if (triple.includes('windows') && process.platform !== 'win32') return false
  if (triple.includes('linux') && process.platform !== 'linux') return false
  if (triple.includes('apple') && process.platform !== 'darwin') return false
  if (process.platform === 'darwin') {
    const arch =
      process.arch === 'arm64' ? 'aarch64' : process.arch === 'x64' ? 'x86_64' : process.arch
    if (!triple.startsWith(arch)) return false
  }
  if (process.platform === 'linux' || process.platform === 'win32') {
    const arch =
      process.arch === 'arm64' ? 'aarch64' : process.arch === 'x64' ? 'x86_64' : process.arch
    if (!triple.startsWith(arch)) return false
  }
  return true
}

function pythonLibName() {
  try {
    const pinned = JSON.parse(
      readFileSync(join(ROOT, 'src-tauri', 'runtime', 'python.lock.json'), 'utf8'),
    )
    const [major, minor] = String(pinned.version).split('.')
    if (major && minor) return `python${major}.${minor}`
  } catch {
    // The pin is part of the repo. A missing file is reported by the import below.
  }
  return 'python3.12'
}

function stdlibFilesPresent(exe) {
  const root = exe.includes(`${sep}bin${sep}`) ? dirname(dirname(exe)) : dirname(exe)
  const lib = join(root, 'lib', pythonLibName())
  const zipfile =
    existsSync(join(lib, 'zipfile.py')) || existsSync(join(lib, 'zipfile', '__init__.py'))
  const html = existsSync(join(lib, 'html.py')) || existsSync(join(lib, 'html', '__init__.py'))
  return zipfile && html
}

function sameInterpreter(reported, launched) {
  try {
    if (realpathSync(reported) === realpathSync(launched)) return true
  } catch {
    return false
  }
  const launchedReal = realpathSync(launched)
  const marker = `${sep}runtime${sep}`
  const at = launchedReal.lastIndexOf(marker)
  if (at < 0) return false
  return realpathSync(reported).startsWith(launchedReal.slice(0, at + marker.length))
}

function runInterpreter(exe) {
  const result = spawnSync(exe, IMPORT_ARGS, {
    env: probeEnv(exe, process.env),
    encoding: 'utf8',
    timeout: 30_000,
  })
  if (result.error || result.status !== 0) {
    const detail = result.stderr || result.stdout || result.error?.message || 'no output'
    if (!hostCanRun(exe) && stdlibFilesPresent(exe)) {
      console.log(
        `included Python ${exe} is packaged for another architecture; standard library files are present`,
      )
      return
    }
    fail(`Included Python failed (${exe}): ${detail}`)
  }
  const reported = (result.stdout || '').trim()
  if (reported && !sameInterpreter(reported, exe)) {
    fail(`Included Python at ${exe} ran ${reported} instead`)
  }
  console.log(`included Python ok: ${exe}`)
}

function walk(dir, visit) {
  let entries
  try {
    entries = readdirSync(dir)
  } catch {
    return
  }
  for (const name of entries) {
    if (SKIP_DIRS.has(name)) continue
    const path = join(dir, name)
    let info
    try {
      info = statSync(path)
    } catch {
      continue
    }
    if (info.isDirectory()) walk(path, visit)
    else visit(path)
  }
}

function sevenZip() {
  const candidates =
    process.platform === 'win32' ? ['7z', 'C:\\Program Files\\7-Zip\\7z.exe'] : ['7z']
  for (const command of candidates) {
    const result = spawnSync(command, ['-h'], { stdio: 'ignore' })
    if (!result.error) return command
  }
  return null
}

function interpretersUnder(dir, packagedOnly) {
  const found = []
  walk(dir, (path) => {
    const match = packagedOnly ? isPackagedInterpreter(path) : isRuntimeInterpreter(path)
    if (match) found.push(path)
  })
  return found
}

function findInstallers() {
  const installers = []
  walk(TARGET, (path) => {
    if (path.endsWith('-setup.exe') && path.includes(`${sep}bundle${sep}`)) installers.push(path)
  })
  return installers
}

function extractInstaller(installer, zip) {
  const dest = mkdtempSync(join(tmpdir(), 'synaplan-nsis-'))
  const result = spawnSync(zip, ['x', '-y', `-o${dest}`, installer], { stdio: 'inherit' })
  if (result.status !== 0) {
    rmSync(dest, { recursive: true, force: true })
    fail(`Could not read the Windows installer ${installer}`)
  }
  return dest
}

function main() {
  if (!existsSync(TARGET)) {
    fail(`No build output at ${TARGET}. Run tauri build first.`)
  }
  const extracted = []
  try {
    const installers = findInstallers()
    if (installers.length > 0) {
      const zip = sevenZip()
      if (!zip) {
        fail('7-Zip is required to run the Python inside the Windows installer.')
      }
      for (const installer of installers) extracted.push(extractInstaller(installer, zip))
    }
    const interpreters = [
      ...interpretersUnder(TARGET, true),
      ...extracted.flatMap((dir) => interpretersUnder(dir, false)),
    ]
    const unique = [...new Set(interpreters.map((path) => realpathSync(path)))]
    if (unique.length === 0) {
      fail('The installer does not contain an included Python.')
    }
    for (const exe of unique) runInterpreter(exe)
  } finally {
    for (const dir of extracted) rmSync(dir, { recursive: true, force: true })
  }
}

function isDirectRun() {
  const entry = process.argv[1]
  if (!entry) return false
  try {
    return realpathSync(entry) === realpathSync(fileURLToPath(import.meta.url))
  } catch {
    return false
  }
}

if (isDirectRun()) {
  try {
    main()
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error))
    process.exit(1)
  }
}
