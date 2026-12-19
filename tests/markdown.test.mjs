import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pastedUrl } from '../src/features/editors/linkUrl.ts'

test('accepts a single http or https URL', () => {
  assert.equal(pastedUrl('https://example.com'), 'https://example.com')
  assert.equal(
    pastedUrl('  http://some-link.example/path?q=1#top\n'),
    'http://some-link.example/path?q=1#top',
  )
  assert.equal(pastedUrl('HTTPS://Example.com/Ссылка'), 'HTTPS://Example.com/Ссылка')
})

test('rejects text that is not exactly one http or https URL', () => {
  for (const text of [
    '',
    'ссылке',
    'example.com',
    'www.example.com',
    'mailto:user@example.com',
    'ftp://example.com',
    'javascript:alert(1)',
    'file:///etc/passwd',
    'http:example.com',
    'https://',
    'https://a.example https://b.example',
    'see https://example.com',
  ]) {
    assert.equal(pastedUrl(text), null, text)
  }
})
