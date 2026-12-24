import {
  HighlightStyle,
  LanguageDescription,
  LanguageSupport,
  StreamLanguage,
  syntaxHighlighting,
} from '@codemirror/language'
import { languages } from '@codemirror/language-data'
import { tags } from '@lezer/highlight'

// Crepe writes the selected name directly into the fence. Markdown only
// reads its first word as the language, so keep labels separate from IDs.
const ids: Record<string, string> = {
  'C++': 'cpp',
  'C#': 'csharp',
  'F#': 'fsharp',
  'MariaDB SQL': 'mariadb',
  'MS SQL': 'mssql',
  'Closure Stylesheets (GSS)': 'gss',
  'Common Lisp': 'lisp',
  'Properties files': 'properties',
  'Web IDL': 'webidl',
  'Angular Template': 'angular',
}
const labels = new Map<string, string>()

// LaTeX also lists .text, which must stay unhighlighted in Markdown.
const extensions = new Map<string, LanguageDescription | null>([['text', null]])

// Don't guess when several grammars share an extension (e.g. .m).
for (const language of languages) {
  for (const extension of language.extensions) {
    const key = extension.toLowerCase()

    extensions.set(key, extensions.has(key) ? null : language)
  }
}

const plainText = StreamLanguage.define({
  token(stream) {
    stream.skipToEnd()

    return null
  },
})

export const textLanguage = LanguageDescription.of({
  name: 'text',
  alias: ['', 'txt', 'plaintext'],
  support: new LanguageSupport(plainText),
})

export const codeLanguages = [
  textLanguage,
  ...languages.map((language) => {
    const name = ids[language.name] ?? language.name.toLowerCase().replaceAll(' ', '-')
    const extra = language.extensions.filter(
      (extension) => extensions.get(extension.toLowerCase()) === language,
    )

    labels.set(name, language.name)

    return LanguageDescription.of({
      name,
      alias: [...language.alias, ...extra],
      load: () => language.load(),
    })
  }),
]

export function languageLabel(name: string) {
  return labels.get(name) ?? name
}

export function codeLanguage(name: string) {
  return LanguageDescription.matchLanguageName(codeLanguages, name, false)
}

export const markdownOptions = {
  codeLanguages: codeLanguage,
  defaultCodeLanguage: plainText,
  pasteURLAsLink: false,
  addKeymap: false,
}

export const markdownHighlighting = syntaxHighlighting(
  HighlightStyle.define([
    { tag: [tags.keyword, tags.bool, tags.null, tags.self], color: 'var(--md-keyword)' },
    {
      tag: [tags.variableName, tags.propertyName, tags.attributeName],
      color: 'var(--md-variable)',
    },
    {
      tag: [tags.typeName, tags.className, tags.namespace, tags.macroName],
      color: 'var(--md-type)',
    },
    {
      tag: [tags.function(tags.variableName), tags.function(tags.propertyName)],
      color: 'var(--md-function)',
    },
    { tag: tags.special(tags.variableName), color: 'var(--md-keyword)' },
    {
      tag: [tags.string, tags.character, tags.attributeValue],
      color: 'var(--md-string)',
    },
    { tag: [tags.number, tags.atom], color: 'var(--md-number)' },
    { tag: tags.comment, color: 'var(--md-comment)', fontStyle: 'italic' },
    { tag: [tags.tagName, tags.labelName, tags.meta], color: 'var(--md-keyword)' },
    { tag: [tags.link, tags.url], color: 'var(--md-link)', textDecoration: 'underline' },
    { tag: tags.heading, color: 'var(--md-keyword)', fontWeight: 'bold' },
    { tag: [tags.quote, tags.contentSeparator], color: 'var(--muted-foreground)' },
    { tag: tags.strong, fontWeight: 'bold' },
    { tag: tags.emphasis, fontStyle: 'italic' },
    { tag: tags.strikethrough, textDecoration: 'line-through' },
    { tag: tags.monospace, color: 'var(--md-string)' },
  ]),
)
