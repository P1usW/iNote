export type Asset = { asset: string; name: string; length: number }
export type Clip = {
  asset: string
  from: number
  to: number
  speed: number
  gain: number
  fadeIn: number
  fadeOut: number
  normalize: boolean
}
export type Cue = { from: number; to: number; text: string; review?: boolean }
export type Project = {
  id: string
  name: string
  assets: Asset[]
  clips: Clip[]
  cues: Cue[]
  marks: { at: number; name: string }[]
}
export function original(a: Asset): Clip {
  return {
    asset: a.asset,
    from: 0,
    to: a.length,
    gain: 1,
    speed: 1,
    fadeIn: 0,
    fadeOut: 0,
    normalize: false,
  }
}

export function length(c: Clip) {
  return (c.to - c.from) / c.speed
}

export function total(clips: Clip[]) {
  return clips.reduce((n, c) => n + length(c), 0)
}

export function range(clips: Clip[], from: number, to: number) {
  let offset = 0
  const list: Clip[] = []

  for (const c of clips) {
    const a = Math.max(0, from - offset)
    const b = Math.min(length(c), to - offset)

    if (b - a > 1 / 48000) {
      list.push({
        ...c,
        from: c.from + a * c.speed,
        to: Math.min(c.to, c.from + b * c.speed),
        fadeIn: a > 0 ? 0 : c.fadeIn,
        fadeOut: b < length(c) ? 0 : c.fadeOut,
      })
    }

    offset += length(c)
  }

  return list
}

// Each source occurs once; cuts retain non-overlapping intervals of that source.
export function edit(p: Project, clips: Clip[]): Project {
  const spans: { a: number; b: number; start: number; ratio: number }[] = []
  let offset = 0

  for (const c of p.clips) {
    let cursor = 0

    for (const next of clips) {
      const a = Math.max(c.from, next.from)
      const b = Math.min(c.to, next.to)

      if (c.asset === next.asset && b > a) {
        spans.push({
          a: offset + (a - c.from) / c.speed,
          b: offset + (b - c.from) / c.speed,
          start: cursor + (a - next.from) / next.speed,
          ratio: c.speed / next.speed,
        })
      }

      cursor += length(next)
    }

    offset += length(c)
  }

  const marks = p.marks.flatMap((m) => {
    const span = spans.find((s) => m.at >= s.a && m.at < s.b)

    return span ? [{ ...m, at: span.start + (m.at - span.a) * span.ratio }] : []
  })
  const cues = p.cues
    .flatMap((cue) => {
      const parts = spans.filter((s) => s.a < cue.to && s.b > cue.from)

      return parts.flatMap((s) => {
        const start = Math.max(s.a, cue.from)
        const end = Math.min(s.b, cue.to)

        if (end - start < 0.00001) {
          return []
        }

        return [
          {
            ...cue,
            from: s.start + (start - s.a) * s.ratio,
            to: s.start + (end - s.a) * s.ratio,
            review:
              cue.review ||
              parts.length > 1 ||
              start > cue.from + 0.001 ||
              end < cue.to - 0.001,
          },
        ]
      })
    })
    .sort((a, b) => a.from - b.from)

  return { ...p, clips, cues, marks }
}

export function timestamp(t: number, comma = false) {
  const n = Math.max(0, Math.round(t * 1000))
  const units = [
    Math.floor(n / 3600000),
    Math.floor(n / 60000) % 60,
    Math.floor(n / 1000) % 60,
  ]

  return (
    units.map((v) => String(v).padStart(2, '0')).join(':') +
    (comma ? ',' : '.') +
    String(n % 1000).padStart(3, '0')
  )
}

export function invalidCues(cues: Cue[], duration: number) {
  const sorted = [...cues].sort((a, b) => a.from - b.from)

  return sorted.some(
    (c, i) =>
      !c.text.trim() ||
      !Number.isFinite(c.from) ||
      !Number.isFinite(c.to) ||
      c.from < 0 ||
      c.to > duration + 0.001 ||
      Math.round(c.from * 1000) >= Math.round(c.to * 1000) ||
      (i > 0 && Math.round(sorted[i - 1].to * 1000) > Math.round(c.from * 1000)),
  )
}

export function subtitles(cues: Cue[], format: 'md' | 'srt' | 'vtt') {
  return (
    (format === 'vtt' ? 'WEBVTT\n\n' : '') +
    [...cues]
      .sort((a, b) => a.from - b.from)
      .map((c, i) => {
        if (format === 'md') {
          return '**' + timestamp(c.from) + '** ' + c.text.trim()
        }

        const srt = format === 'srt'

        return (
          (srt ? i + 1 + '\n' : '') +
          timestamp(c.from, srt) +
          ' --> ' +
          timestamp(c.to, srt) +
          '\n' +
          c.text.trim().replace(/\n\s*\n/g, '\n')
        )
      })
      .join('\n\n') +
    '\n'
  )
}
