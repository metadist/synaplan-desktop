// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { dirname, sep } from 'node:path'
import {
  isPackagedInterpreter,
  isRuntimeInterpreter,
  probeEnv,
} from '../../../scripts/verify-packaged-python.mjs'

const app = ['bundle', 'macos', 'Synaplan Desktop.app', 'Contents', 'Resources'].join(sep)

describe('packaged Python paths', () => {
  it('accepts an interpreter inside a bundle and rejects the cargo copy', () => {
    const packaged = [app, 'runtime', 'python', 'aarch64-apple-darwin', 'bin', 'python3'].join(sep)
    const cargo = [
      'target',
      'release',
      'runtime',
      'python',
      'aarch64-apple-darwin',
      'bin',
      'python3',
    ].join(sep)
    expect(isRuntimeInterpreter(packaged)).toBe(true)
    expect(isPackagedInterpreter(packaged)).toBe(true)
    expect(isRuntimeInterpreter(cargo)).toBe(true)
    expect(isPackagedInterpreter(cargo)).toBe(false)
  })

  it('limits PATH to the interpreter directory', () => {
    const exe = ['/app', 'runtime', 'python', 'bin', 'python3'].join(sep)
    const env = probeEnv(exe, { PATH: '/usr/bin', PYTHONPATH: '/tmp/pwn', PYTHONHOME: '/usr' })
    expect(env.PATH?.startsWith(dirname(exe))).toBe(true)
    expect(env.PATH).not.toContain('/usr/bin')
    expect(env.PYTHONPATH).toBeUndefined()
    expect(env.PYTHONHOME).toBeUndefined()
    expect(env.PYTHONNOUSERSITE).toBe('1')
  })
})
