#!/usr/bin/env node
// tauri-action runs this as `node scripts/release-build.mjs build <args>`.
// The packaged Python is checked after the bundle exists. A non-zero exit
// stops the action before it uploads a release.

import { spawnSync } from 'node:child_process'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const npm = process.platform === 'win32' ? 'npm.cmd' : 'npm'

function run(command, args) {
  const result = spawnSync(command, args, {
    cwd: root,
    stdio: 'inherit',
    env: process.env,
  })
  if (result.error) {
    console.error(result.error.message)
    process.exit(1)
  }
  if (result.status !== 0) process.exit(result.status ?? 1)
}

run(npm, ['run', 'tauri', '--', ...process.argv.slice(2)])
run(process.execPath, [join(root, 'scripts', 'verify-packaged-python.mjs')])
