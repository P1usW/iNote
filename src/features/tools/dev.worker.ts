import { generate, matchText } from './devModel'
import { jsonData } from './jsonModel'

self.onmessage = ({ data: d }) => {
  try {
    const value =
      d.task === 'json'
        ? jsonData(d.source)
        : d.task === 'regex'
          ? matchText(d.pattern, d.flags, d.text, d.sub)
          : generate(d.fields, d.count, d.language, d.format)

    self.postMessage({ value })
  } catch (e) {
    self.postMessage({
      error: e instanceof Error && e.message === 'tooLarge' ? 'tooLarge' : 'invalid',
    })
  }
}
