import assert from 'node:assert/strict'
import { test } from 'node:test'
import mermaid from 'mermaid'
import { i18n } from '../src/i18n.ts'

mermaid.initialize({ startOnLoad: false, securityLevel: 'strict' })

for (const language of i18n.global.availableLocales) {
  test(`Mermaid accepts every sequence diagram example in ${language}`, async () => {
    const { examples } = i18n.global.getLocaleMessage(language).sequence

    assert.equal(examples.start.code, 'sequenceDiagram')
    assert.equal(mermaid.detectType(examples.login.code), 'sequence')

    for (const { title, code } of Object.values(examples)) {
      const source = code.startsWith('sequenceDiagram')
        ? code
        : `sequenceDiagram\n${code}`
      const result = await mermaid.parse(source)

      assert.equal(result.diagramType, 'sequence', title)
    }
  })
}
