/** What a file a turn wrote is shown as, read from its name. */

const KINDS: ReadonlyArray<[kind: string, extensions: readonly string[]]> = [
  ['image', ['png', 'jpg', 'jpeg', 'gif', 'webp', 'heic', 'heif']],
  ['audio', ['mp3', 'wav', 'ogg', 'm4a']],
  ['video', ['mp4', 'webm', 'mov', 'avi', 'mkv']],
  ['page', ['html', 'htm']],
  [
    'document',
    ['pdf', 'docx', 'doc', 'xlsx', 'xls', 'pptx', 'ppt', 'txt', 'md', 'csv', 'odt', 'rtf'],
  ],
]

export function fileName(path: string): string {
  return path.split(/[/\\]/).pop() || path
}

export function artifactKindFromPath(path: string): string {
  const extension = (path.split('.').pop() || '').toLowerCase()
  return KINDS.find(([, extensions]) => extensions.includes(extension))?.[0] ?? 'file'
}

/** The card for a file a step wrote. */
export function artifactFromPath(path: string): { path: string; name: string; kind: string } {
  return { path, name: fileName(path), kind: artifactKindFromPath(path) }
}
