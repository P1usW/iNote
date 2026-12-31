export type Page = { width: number; height: number; text: string }
export type Rect = { x: number; y: number; width: number; height: number }
export type Selection = { page: number; rects: Rect[]; text: string }
export type Mark = Selection & { id: string; color: string; comment: string }
export type Book = {
  version: 1
  data: string
  pages: Page[]
  lastPage: number
  bookmarks: { id: string; page: number; name: string }[]
  marks: Mark[]
}

export function clip(bounds: DOMRect, rect: DOMRect): Rect[] {
  const x = Math.max(bounds.left, rect.left)
  const y = Math.max(bounds.top, rect.top)
  const width = Math.min(bounds.right, rect.right) - x
  const height = Math.min(bounds.bottom, rect.bottom) - y

  if (width <= 0 || height <= 0) {
    return []
  }

  return [
    {
      x: (x - bounds.left) / bounds.width,
      y: (y - bounds.top) / bounds.height,
      width: width / bounds.width,
      height: height / bounds.height,
    },
  ]
}

export function positions(pages: Page[], query: string) {
  const term = query.trim().toLowerCase()
  const matches: { page: number; start: number; end: number }[] = []

  if (term) {
    pages.forEach(({ text }, i) => {
      const lower = text.toLowerCase()

      for (
        let start = lower.indexOf(term);
        start >= 0;
        start = lower.indexOf(term, start + term.length)
      ) {
        matches.push({ page: i + 1, start, end: start + term.length })
      }
    })
  }

  return matches
}
