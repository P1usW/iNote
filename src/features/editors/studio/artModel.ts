const shapeKinds = [
  'pen',
  'marker',
  'rect',
  'ellipse',
  'triangle',
  'arrow',
  'line',
  'note',
  'frame',
  'text',
  'code',
  'grid',
  'image',
  'file',
] as const

export type ShapeKind = (typeof shapeKinds)[number]
export type Shape = {
  id: string
  kind: ShapeKind
  x: number
  y: number
  width: number
  height: number
  angle: number
  size: number
  stroke: string
  fill: string
  text: string
  src: string
  group: string
  link: string
  bold: boolean
  points?: string
  view?: string
}
export type Slide = { id: string; notes: string; background: string; objects: Shape[] }
export type Artwork = {
  version: 1
  objects: Shape[]
  ratio: '16:9' | '4:3'
  slides: Slide[]
}
export function shape(kind: ShapeKind, x: number, y: number, text = ''): Shape {
  const label = ['text', 'code', 'grid', 'note', 'file'].includes(kind)

  return {
    kind,
    id: crypto.randomUUID(),
    x,
    y,
    width: label ? 290 : 175,
    height: kind === 'text' ? 72 : 140,
    angle: 0,
    size: kind === 'text' ? 26 : 16,
    stroke: '#24374d',
    fill:
      kind === 'note'
        ? '#ffeb99'
        : kind === 'frame' || kind === 'text'
          ? 'none'
          : label
            ? '#e4edf7'
            : '#9bc7df',
    text,
    src: '',
    group: '',
    link: '',
    bold: false,
  }
}

export const canvasPrefix = 'iNote canvas v1: '

export function decodeShapes(text: string): Shape[] | undefined {
  if (!text.startsWith(canvasPrefix)) {
    return
  }

  try {
    const data = JSON.parse(text.slice(canvasPrefix.length))
    const color = /^#[0-9a-f]{6}$/i
    const valid = (o: Shape) =>
      o &&
      shapeKinds.includes(o.kind) &&
      [o.text, o.stroke, o.fill, o.group, o.link, o.src].every(
        (v) => typeof v === 'string',
      ) &&
      [o.x, o.y, o.angle, o.size, o.width, o.height].every(
        (v) => Number.isFinite(v) && Math.abs(v) < 1e7,
      ) &&
      o.width > 0 &&
      o.height > 0 &&
      o.size >= 1 &&
      o.size <= 110 &&
      typeof o.bold === 'boolean' &&
      color.test(o.stroke) &&
      (o.fill === 'none' || color.test(o.fill)) &&
      (o.points === undefined || typeof o.points === 'string') &&
      (o.view === undefined || typeof o.view === 'string') &&
      (o.kind !== 'image' ||
        (o.src.length <= 32 * 1024 * 1024 + 22 &&
          /^data:image\/(png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(o.src)))

    if (Array.isArray(data) && data.length && data.every(valid)) {
      return data
    }
  } catch {
    // External applications may have edited or truncated the clipboard contents.
  }
}

export function duplicateShapes(items: Shape[], dx: number, dy: number): Shape[] {
  const groups = new Map<string, string>()

  return items.map((o) => {
    if (o.group && !groups.has(o.group)) {
      groups.set(o.group, crypto.randomUUID())
    }

    return {
      ...o,
      id: crypto.randomUUID(),
      group: groups.get(o.group) ?? '',
      x: o.x + dx,
      y: o.y + dy,
    }
  })
}

export function bounds(items: Shape[], padding = 24) {
  if (!items.length) {
    return [0, 0, 1100, 650]
  }

  let left = Infinity
  let top = Infinity
  let right = -Infinity
  let bottom = -Infinity

  for (const o of items) {
    const angle = (o.angle * Math.PI) / 180
    const c = Math.abs(Math.cos(angle))
    const s = Math.abs(Math.sin(angle))
    const dx = (c * o.width + s * o.height) / 2
    const dy = (c * o.height + s * o.width) / 2
    const x = o.x + o.width / 2
    const y = o.y + o.height / 2

    left = Math.min(left, x - dx)
    top = Math.min(top, y - dy)
    right = Math.max(right, x + dx)
    bottom = Math.max(bottom, y + dy)
  }

  return [
    left - padding,
    top - padding,
    right - left + 2 * padding,
    bottom - top + 2 * padding,
  ]
}
