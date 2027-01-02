export type Point = { x: number; y: number }
export type Rect = Point & { w: number; h: number }
export type Tool = 'crop' | 'arrow' | 'box' | 'text' | 'marker' | 'step' | 'cover'
export type Mark = {
  kind: Tool
  start: Point
  end: Point
  color: string
  size: number
  label: string
}
export type Frame = { image: HTMLImageElement; rect: Rect; marks: Mark[] }
export type Sheet = { frames: Frame[]; horizontal: boolean }

export function rectangle(a: Point, b: Point): Rect {
  const x = Math.floor(Math.min(a.x, b.x))
  const y = Math.floor(Math.min(a.y, b.y))

  return {
    x,
    y,
    w: Math.ceil(Math.max(a.x, b.x)) - x,
    h: Math.ceil(Math.max(a.y, b.y)) - y,
  }
}

export function dimensions(rects: Rect[], horizontal: boolean) {
  const w = rects.map((r) => r.w)
  const h = rects.map((r) => r.h)
  const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0)

  return {
    width: horizontal ? sum(w) : Math.max(0, ...w),
    height: horizontal ? Math.max(0, ...h) : sum(h),
  }
}

export function drawMark(c: CanvasRenderingContext2D, m: Mark) {
  const { start: a, end: b, color, size: s, kind } = m
  const { x, y, w, h } = rectangle(a, b)

  c.save()
  c.fillStyle = c.strokeStyle = color
  c.lineWidth = s
  c.lineCap = c.lineJoin = 'round'

  if (kind === 'cover') {
    // Integer edges and an opaque fill replace every touched pixel, even on a reversed drag.
    c.fillStyle = /^#[0-9a-f]{6}$/i.test(color) ? color : '#000000'
    c.globalAlpha = 1
    c.fillRect(x, y, w, h)
  } else if (kind === 'box' || kind === 'crop') {
    if (kind === 'crop') {
      c.setLineDash([8, 5])
      c.strokeStyle = '#158aff'
      c.lineWidth = 2
    }

    c.strokeRect(x, y, w, h)
  } else if (kind === 'text' || kind === 'step') {
    c.font = '600 ' + (14 + s * 3) + 'px Inter, sans-serif'
    c.textBaseline = 'middle'

    if (kind === 'step') {
      c.beginPath()
      c.arc(a.x, a.y, 14 + s * 2, 0, Math.PI * 2)
      c.fill()
      c.textAlign = 'center'
      c.fillStyle = '#fff'
    }

    c.fillText(m.label, a.x, a.y)
  } else {
    const angle = Math.atan2(b.y - a.y, b.x - a.x)

    if (kind === 'marker') {
      c.globalAlpha = 0.38
      c.lineWidth = s * 5
    }

    c.beginPath()
    c.moveTo(a.x, a.y)
    c.lineTo(b.x, b.y)
    c.stroke()

    if (kind === 'arrow') {
      c.beginPath()
      c.moveTo(b.x, b.y)

      for (const dir of [-1, 1]) {
        c.lineTo(
          b.x - (s * 4 + 10) * Math.cos(angle + dir * 0.42),
          b.y - (s * 4 + 10) * Math.sin(angle + dir * 0.42),
        )
      }

      c.fill()
    }
  }

  c.restore()
}

export function paint(
  canvas: HTMLCanvasElement,
  sheet: Sheet,
  active?: number,
  draft?: Mark,
) {
  const frames = sheet.frames.filter((_, i) => active === undefined || active === i)
  const { width, height } = dimensions(
    frames.map((f) => f.rect),
    sheet.horizontal,
  )

  if (
    !width ||
    !height ||
    width > 32000 ||
    height > 32000 ||
    width * height > 100000000
  ) {
    throw Error('imageSize')
  }

  canvas.width = width
  canvas.height = height
  const c = canvas.getContext('2d')!
  let x = 0
  let y = 0

  for (const f of frames) {
    c.save()
    c.beginPath()
    c.rect(x, y, f.rect.w, f.rect.h)
    c.clip()
    c.translate(x - f.rect.x, y - f.rect.y)
    c.drawImage(f.image, 0, 0)

    for (const m of f.marks) {
      drawMark(c, m)
    }

    if (draft) {
      drawMark(c, draft)
    }

    c.restore()

    if (sheet.horizontal) {
      x += f.rect.w
    } else {
      y += f.rect.h
    }
  }
}
