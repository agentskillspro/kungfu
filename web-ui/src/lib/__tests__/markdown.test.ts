// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { renderMarkdown } from '../markdown'

describe('renderMarkdown', () => {
  it('renders ordinary Markdown', () => {
    const html = renderMarkdown('# Title\n\n**bold** and [docs](https://example.com)')
    expect(html).toContain('<h1>Title</h1>')
    expect(html).toContain('<strong>bold</strong>')
    expect(html).toContain('href="https://example.com"')
    expect(html).toContain('rel="noopener noreferrer nofollow"')
  })

  it.each([
    ['raw script tag', '<script>alert(1)</script>'],
    ['event handler', '<img src=x onerror="alert(1)">'],
    ['javascript: link', '[click](javascript:alert(1))'],
    ['encoded javascript: link', '[click](jav&#x61;script:alert(1))'],
    ['data: link', '[x](data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==)'],
    ['vbscript: link', '[x](vbscript:msgbox(1))'],
    ['svg payload', '<svg><script>alert(1)</script></svg>'],
    ['iframe', '<iframe src="https://evil.example"></iframe>'],
  ])('neutralises %s', (_name, payload) => {
    const doc = new DOMParser().parseFromString(renderMarkdown(payload), 'text/html')
    expect(doc.querySelectorAll('script, iframe, svg, object, embed, img').length).toBe(0)
    for (const el of Array.from(doc.body.querySelectorAll('*'))) {
      for (const attr of Array.from(el.attributes)) {
        expect(attr.name.startsWith('on'), `${el.tagName} ${attr.name}`).toBe(false)
      }
    }
    for (const a of Array.from(doc.querySelectorAll('a[href]'))) {
      expect(a.getAttribute('href')).toMatch(/^(https?:|mailto:|#|\/)/i)
    }
  })
})
