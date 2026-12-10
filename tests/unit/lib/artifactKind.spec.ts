import { describe, expect, it } from 'vitest'
import { artifactFromPath, artifactKindFromPath, fileName } from '@/lib/artifactKind'

describe('artifactKind', () => {
  it('reads the kind of a written file from its name', () => {
    expect(artifactKindFromPath('/out/chart.PNG')).toBe('image')
    expect(artifactKindFromPath('/out/talk.m4a')).toBe('audio')
    expect(artifactKindFromPath('/out/clip.webm')).toBe('video')
    expect(artifactKindFromPath('/out/sites/shop/index.html')).toBe('page')
    expect(artifactKindFromPath('/out/report.docx')).toBe('document')
    expect(artifactKindFromPath('/out/data.parquet')).toBe('file')
    expect(artifactKindFromPath('/out/no-extension')).toBe('file')
  })

  it('takes the name from a path of either system', () => {
    expect(fileName('/home/u/out/report.md')).toBe('report.md')
    expect(fileName('C:\\Users\\u\\out\\report.md')).toBe('report.md')
    expect(artifactFromPath('C:\\out\\site.htm')).toEqual({
      path: 'C:\\out\\site.htm',
      name: 'site.htm',
      kind: 'page',
    })
  })
})
