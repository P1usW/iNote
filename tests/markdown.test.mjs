import assert from 'node:assert/strict'
import { test } from 'node:test'
import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
import { ensureSyntaxTree, highlightingFor } from '@codemirror/language'
import { EditorState } from '@codemirror/state'
import { highlightTree, tags } from '@lezer/highlight'
import { pastedUrl } from '../src/features/editors/linkUrl.ts'
import {
  codeLanguage,
  codeLanguages,
  languageLabel,
  markdownHighlighting,
  markdownOptions,
} from '../src/features/editors/markdownCode.ts'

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

test('Crepe and Markdown source resolve the same unambiguous fence names', () => {
  const aliases = new Map()

  for (const language of codeLanguages) {
    assert.doesNotMatch(language.name, /\s/)
    assert.equal(codeLanguage(language.name), language)

    for (const name of language.alias) {
      if (aliases.has(name)) {
        assert.equal(aliases.get(name), language, name)
      }

      aliases.set(name, language)
    }
  }

  for (const [alias, name] of [
    ['RS', 'rust'],
    ['py', 'python'],
    ['TS', 'typescript'],
    ['js', 'javascript'],
    ['md', 'markdown'],
    ['C++', 'cpp'],
    ['cs', 'csharp'],
    ['sh', 'shell'],
    ['yml', 'yaml'],
    ['ps1', 'powershell'],
    ['text', 'text'],
    ['', 'text'],
  ]) {
    assert.equal(codeLanguage(alias)?.name, name, alias)
    assert.equal(aliases.get(alias.toLowerCase()), codeLanguage(alias))
  }

  assert.equal(languageLabel('mssql'), 'MS SQL')
  assert.equal(codeLanguage('m'), null)
  assert.equal(codeLanguage('not-rust'), null)
})

function sourceStyles(doc) {
  const state = EditorState.create({
    doc,
    extensions: [
      markdown({ base: markdownLanguage, ...markdownOptions }),
      markdownHighlighting,
    ],
  })
  const tree = ensureSyntaxTree(state, doc.length, 1000)
  const styles = new Map()

  assert.ok(tree)
  highlightTree(
    tree,
    { style: (tokens) => highlightingFor(state, tokens) },
    (from, to, style) => styles.set(doc.slice(from, to), style),
  )

  return { styles, styleOf: (tag) => highlightingFor(state, [tag]), tree }
}

test('Markdown source distinguishes GFM, links and Rust tokens inside a fence', async () => {
  await codeLanguage('rs').load()
  const { styles, styleOf, tree } = sourceStyles(
    [
      '# Rust',
      '',
      '- [x] [Guide](https://rust-lang.org)',
      '',
      '| Column |',
      '| ------ |',
      '| Value  |',
      '',
      '```rs',
      "fn find<'a>(s: &'a str) {",
      '    println!("Rust"); // comment',
      '}',
      '```',
    ].join('\n'),
  )

  assert.match(tree.toString(), /TaskMarker/)
  assert.match(tree.toString(), /TableHeader/)
  assert.equal(styles.get('Guide'), styleOf(tags.link))
  assert.equal(styles.get('fn'), styleOf(tags.keyword))
  assert.equal(styles.get("'a"), styleOf(tags.special(tags.variableName)))
  assert.equal(styles.get('str'), styleOf(tags.typeName))
  assert.equal(styles.get('println'), styleOf(tags.macroName))
  assert.equal(styles.get('"Rust"'), styleOf(tags.string))
  assert.equal(styles.get('// comment'), styleOf(tags.comment))
  assert.notEqual(styles.get('fn'), styles.get('"Rust"'))
})

test('plain and unknown fences leave code and logs unstyled', () => {
  for (const lang of ['', 'text', 'not-rust']) {
    const { styles } = sourceStyles('```' + lang + '\nfn main() {}\n```')

    assert.deepEqual(
      [...styles.keys()].filter((text) => text !== '```' && text !== lang),
      [],
    )
  }
})
