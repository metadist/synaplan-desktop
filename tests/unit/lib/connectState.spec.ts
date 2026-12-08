import { afterEach, describe, expect, it, vi } from 'vitest'
import { newConnectState } from '@/lib/connectState'

describe('newConnectState', () => {
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('is 64 hex characters, which the Rust side accepts as a state', () => {
    expect(newConnectState()).toMatch(/^[0-9a-f]{64}$/)
  })

  it('differs from one attempt to the next', () => {
    const seen = new Set(Array.from({ length: 50 }, () => newConnectState()))
    expect(seen.size).toBe(50)
  })

  it('takes all 32 bytes from the system random source', () => {
    const spy = vi.spyOn(crypto, 'getRandomValues').mockImplementation((array) => {
      const bytes = array as Uint8Array
      bytes.forEach((_, index) => {
        bytes[index] = index
      })
      return array
    })

    expect(newConnectState()).toBe(
      '000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f',
    )
    expect(spy).toHaveBeenCalledTimes(1)
    expect((spy.mock.calls[0][0] as Uint8Array).length).toBe(32)
  })
})
