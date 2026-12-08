/**
 * The value one connect-from-the-browser attempt is recognised by. The page in
 * the browser must send it back with the pairing code, so another web page
 * cannot hand this app a code for somebody else's account. 32 bytes from the
 * system's random source, as 64 hex characters.
 */
export function newConnectState(): string {
  const bytes = new Uint8Array(32)
  crypto.getRandomValues(bytes)
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('')
}
