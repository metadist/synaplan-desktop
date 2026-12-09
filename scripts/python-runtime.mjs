#!/usr/bin/env node
// Download the CPython trees the installer ships, or refuse to bundle without
// them. The pin (version, file name, SHA-256) lives in
// src-tauri/runtime/python.lock.json. The trees themselves are not committed.

import { createHash } from 'node:crypto'
import { spawn } from 'node:child_process'
import {
  chmodSync,
  cpSync,
  createReadStream,
  createWriteStream,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  realpathSync,
  rmSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, isAbsolute, join, relative, sep } from 'node:path'
import { Readable } from 'node:stream'
import { pipeline } from 'node:stream/promises'
import { fileURLToPath } from 'node:url'

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', 'src-tauri', 'runtime')
const LOCK_PATH = join(ROOT, 'python.lock.json')
const STAMP = '.synaplan-sha256'

function fail(message) {
  console.error(message)
  process.exit(1)
}

function lock() {
  return JSON.parse(readFileSync(LOCK_PATH, 'utf8'))
}

function hostTriple() {
  const arch =
    process.arch === 'arm64' ? 'aarch64' : process.arch === 'x64' ? 'x86_64' : process.arch
  if (process.platform === 'win32') return `${arch}-pc-windows-msvc`
  if (process.platform === 'darwin') return `${arch}-apple-darwin`
  if (process.platform === 'linux') return `${arch}-unknown-linux-gnu`
  fail(`This computer (${process.platform} ${process.arch}) has no included Python.`)
}

/** `SYNAPLAN_PYTHON_TRIPLES=a,b` when the caller names the slices. */
function explicitTriples() {
  const fromEnv = (process.env.SYNAPLAN_PYTHON_TRIPLES ?? '').trim()
  if (!fromEnv) return null
  return fromEnv
    .split(',')
    .map((item) => item.trim())
    .filter(Boolean)
}

/**
 * The triple Tauri's bundle hook puts in `TAURI_ENV_TARGET_TRIPLE`.
 * `universal-apple-darwin` is one installer that contains both Mac slices.
 */
function tauriTriples() {
  const target = (process.env.TAURI_ENV_TARGET_TRIPLE ?? '').trim()
  if (!target) return null
  if (target === 'universal-apple-darwin') {
    return ['aarch64-apple-darwin', 'x86_64-apple-darwin']
  }
  return [target]
}

/** Triples a bundle must contain. */
export function requiredTriples() {
  return explicitTriples() ?? tauriTriples() ?? [hostTriple()]
}

/**
 * Triples to download. Outside a Tauri build, a Mac checkout gets both slices
 * so a later universal installer is not missing Intel or Apple silicon.
 */
export function fetchTriples() {
  return (
    explicitTriples() ??
    tauriTriples() ??
    (process.platform === 'darwin'
      ? ['aarch64-apple-darwin', 'x86_64-apple-darwin']
      : [hostTriple()])
  )
}

function pythonBinary(triple) {
  const dir = join(ROOT, 'python', triple)
  if (triple.includes('windows')) return join(dir, 'python.exe')
  return join(dir, 'bin', 'python3')
}

function stampPath(triple) {
  return join(ROOT, 'python', triple, STAMP)
}

function targetOf(pinned, triple) {
  const target = pinned.targets[triple]
  if (!target) {
    fail(`python.lock.json has no included Python for ${triple}.`)
  }
  return target
}

function alreadyFetched(triple, sha256) {
  return existsSync(pythonBinary(triple)) && readStamp(triple) === sha256
}

function readStamp(triple) {
  const path = stampPath(triple)
  if (!existsSync(path)) return ''
  return readFileSync(path, 'utf8').trim()
}

function run(command, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { stdio: ['ignore', 'inherit', 'inherit'] })
    child.on('error', () => {
      reject(new Error(`Could not run ${command}. It is needed to unpack the included Python.`))
    })
    child.on('close', (code) => {
      if (code === 0) resolve()
      else reject(new Error(`${command} exited ${code ?? 'unknown'}`))
    })
  })
}

async function sha256File(path) {
  const hash = createHash('sha256')
  await pipeline(createReadStream(path), hash)
  return hash.digest('hex')
}

/**
 * The archives store relative symlinks. macOS tar rewrites them to absolute
 * paths in the temp folder, which break as soon as the tree is moved into
 * the app. Point each one back at its target inside this tree.
 */
function rewriteSymlinks(root) {
  // /var and /private/var are the same directory on macOS. Compare real paths
  // so a symlink into the temp folder is recognised as inside the tree.
  const absRoot = realpathSync(root)
  const pending = [absRoot]
  while (pending.length > 0) {
    const dir = pending.pop()
    for (const name of readdirSync(dir)) {
      const path = join(dir, name)
      const stat = lstatSync(path)
      if (stat.isSymbolicLink()) {
        const target = readlinkSync(path)
        if (!isAbsolute(target)) continue
        let resolved
        try {
          resolved = realpathSync(target)
        } catch {
          continue
        }
        const inside = resolved === absRoot || resolved.startsWith(`${absRoot}${sep}`)
        if (!inside) continue
        unlinkSync(path)
        symlinkSync(relative(realpathSync(dir), resolved), path)
      } else if (stat.isDirectory()) {
        pending.push(path)
      }
    }
  }
}

/** Copy a tree without turning relative symlinks into absolute ones. */
function copyTree(src, dest) {
  mkdirSync(dest, { recursive: true })
  for (const name of readdirSync(src)) {
    const from = join(src, name)
    const to = join(dest, name)
    const stat = lstatSync(from)
    if (stat.isSymbolicLink()) {
      const link = readlinkSync(from)
      try {
        symlinkSync(link, to)
      } catch {
        const target = isAbsolute(link) ? link : join(dirname(from), link)
        cpSync(target, to)
      }
    } else if (stat.isDirectory()) {
      copyTree(from, to)
    } else {
      cpSync(from, to)
    }
  }
}

async function download(url, dest) {
  const response = await fetch(url)
  if (!response.ok || !response.body) {
    throw new Error(`Download failed (${response.status}) for ${url}`)
  }
  await pipeline(Readable.fromWeb(response.body), createWriteStream(dest))
}

async function fetchOne(pinned, triple) {
  const target = targetOf(pinned, triple)
  if (alreadyFetched(triple, target.sha256)) {
    console.log(`included Python ${triple} is already present`)
    return
  }
  // A private directory, not a shared name in the temp folder. Two builds of
  // the same target must not overwrite each other's archive after the checksum.
  const work = mkdtempSync(join(tmpdir(), 'synaplan-python-'))
  try {
    const url = `https://github.com/astral-sh/python-build-standalone/releases/download/${pinned.release}/${encodeURIComponent(target.file)}`
    const archive = join(work, target.file)
    const extract = join(work, 'extract')
    console.log(`downloading included Python ${triple}`)
    await download(url, archive)
    const got = await sha256File(archive)
    if (got !== target.sha256) {
      throw new Error(
        `SHA-256 mismatch for ${target.file}.\nexpected ${target.sha256}\ngot      ${got}`,
      )
    }
    mkdirSync(extract)
    await run('tar', ['-xf', archive, '-C', extract])
    const unpacked = join(extract, 'python')
    const binary = triple.includes('windows')
      ? join(unpacked, 'python.exe')
      : join(unpacked, 'bin', 'python3')
    if (!existsSync(binary)) {
      const top = existsSync(extract) ? readdirSync(extract).join(', ') : '(empty)'
      throw new Error(
        `The Python archive for ${triple} did not contain the expected interpreter. Top entries: ${top}`,
      )
    }
    rewriteSymlinks(unpacked)
    const dest = join(ROOT, 'python', triple)
    rmSync(dest, { recursive: true, force: true })
    mkdirSync(join(ROOT, 'python'), { recursive: true })
    // Node's cp turns a relative symlink into an absolute one, which breaks
    // as soon as the temp folder is removed.
    copyTree(unpacked, dest)
    if (!triple.includes('windows')) chmodSync(realpathSync(pythonBinary(triple)), 0o755)
    writeFileSync(stampPath(triple), `${target.sha256}\n`)
    console.log(`included Python ${triple} ready`)
  } finally {
    rmSync(work, { recursive: true, force: true })
  }
}

function check() {
  const pinned = lock()
  const missing = requiredTriples().filter((triple) => {
    const target = targetOf(pinned, triple)
    return !alreadyFetched(triple, target.sha256)
  })
  if (missing.length === 0) {
    console.log('included Python is present')
    return
  }
  fail(
    `The installer has no included Python for ${missing.join(', ')}.\n` +
      'Run: node scripts/python-runtime.mjs fetch\n' +
      'For a cross-build, set SYNAPLAN_PYTHON_TRIPLES to those targets first.',
  )
}

async function main() {
  try {
    const command = process.argv[2] ?? 'fetch'
    if (command === 'check') {
      check()
      return
    }
    if (command !== 'fetch') {
      fail('Use: node scripts/python-runtime.mjs fetch|check')
    }
    const pinned = lock()
    mkdirSync(ROOT, { recursive: true })
    for (const triple of fetchTriples()) {
      await fetchOne(pinned, triple)
    }
  } catch (error) {
    fail(error instanceof Error ? error.message : String(error))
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
  await main()
}
