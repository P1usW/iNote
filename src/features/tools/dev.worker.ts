import { generate, matchText } from './devModel'
import { jsonData } from './jsonModel'
import { compareText } from './diffModel'

self.onmessage = ({ data: d }) => {
  try {
    if (d.task === 'diff') {
      const value = compareText(d.left, d.right, d.options)

      if (value.rows.length > 15000) {
        throw Error('tooLarge')
      }

      self.postMessage({ value })

      return
    }

    const value =
      d.task === 'json'
        ? jsonData(d.source)
        : d.task === 'regex'
          ? matchText(d.pattern, d.flags, d.text, d.sub)
          : generate(d.fields, d.count, d.language, d.format)

    self.postMessage({ value })
  } catch (e) {
    self.postMessage({
      error:
        d.task === 'diff' && e instanceof SyntaxError
          ? 'diffJsonError'
          : e instanceof Error && e.message === 'tooLarge'
            ? 'tooLarge'
            : 'invalid',
    })
  }
}
