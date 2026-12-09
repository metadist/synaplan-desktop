// @vitest-environment node
import { afterEach, describe, expect, it, vi } from 'vitest'
import { fetchTriples, requiredTriples } from '../../../scripts/python-runtime.mjs'

afterEach(() => {
  vi.unstubAllEnvs()
})

describe('python runtime triples', () => {
  it('uses the target triple Tauri passes to the bundle hook', () => {
    vi.stubEnv('SYNAPLAN_PYTHON_TRIPLES', '')
    vi.stubEnv('TAURI_ENV_TARGET_TRIPLE', 'x86_64-unknown-linux-gnu')
    expect(requiredTriples()).toEqual(['x86_64-unknown-linux-gnu'])
    expect(fetchTriples()).toEqual(['x86_64-unknown-linux-gnu'])
  })

  it('expands a universal Mac build to both slices', () => {
    vi.stubEnv('SYNAPLAN_PYTHON_TRIPLES', '')
    vi.stubEnv('TAURI_ENV_TARGET_TRIPLE', 'universal-apple-darwin')
    expect(requiredTriples()).toEqual(['aarch64-apple-darwin', 'x86_64-apple-darwin'])
  })

  it('lets an explicit list override the Tauri target', () => {
    vi.stubEnv('SYNAPLAN_PYTHON_TRIPLES', 'aarch64-apple-darwin')
    vi.stubEnv('TAURI_ENV_TARGET_TRIPLE', 'universal-apple-darwin')
    expect(requiredTriples()).toEqual(['aarch64-apple-darwin'])
  })
})
