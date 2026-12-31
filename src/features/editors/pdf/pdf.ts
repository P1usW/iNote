import {
  GlobalWorkerOptions,
  getDocument,
  type PDFDocumentProxy,
} from 'pdfjs-dist/legacy/build/pdf.mjs'
import worker from 'pdfjs-dist/legacy/build/pdf.worker.mjs?worker&url'
import { base64 } from '../../tools/devModel'
import type { Book, Page } from './model'

GlobalWorkerOptions.workerSrc = worker

export function loadPdf(data: Uint8Array) {
  const assets = new URL('/pdfjs/', document.baseURI).href

  return getDocument({
    data,
    cMapUrl: assets + 'cmaps/',
    standardFontDataUrl: assets + 'standard_fonts/',
    wasmUrl: assets + 'wasm/',
    iccUrl: assets + 'iccs/',
    useWasm: false,
  })
}

export async function importPdf(file: File) {
  const bytes = new Uint8Array(await file.arrayBuffer())
  const data = base64(bytes)
  const task = loadPdf(bytes)

  try {
    const pdf = await task.promise
    const pages: Page[] = []

    for (let n = 1; n <= pdf.numPages; n++) {
      const page = await pdf.getPage(n)
      const { width, height } = page.getViewport({ scale: 1 })
      const content = await page.getTextContent()
      const text = content.items
        .map((item) => ('str' in item ? item.str + (item.hasEOL ? ' ' : '') : ''))
        .join('')

      pages.push({ width, height, text })
      page.cleanup()
    }

    return JSON.stringify({
      version: 1,
      data,
      pages,
      lastPage: 1,
      bookmarks: [],
      marks: [],
    } satisfies Book)
  } catch (e) {
    throw e instanceof Error && e.name === 'PasswordException'
      ? 'pdfPassword'
      : 'invalidDocument'
  } finally {
    await task.destroy()
  }
}

export type Chapter = { title: string; page: number; depth: number }

export async function outline(pdf: PDFDocumentProxy) {
  const chapters: Chapter[] = []
  const items = await pdf.getOutline()

  async function visit(entries: typeof items, depth: number) {
    for (const entry of entries ?? []) {
      try {
        const dest =
          typeof entry.dest === 'string'
            ? await pdf.getDestination(entry.dest)
            : entry.dest

        if (dest?.length) {
          const index =
            typeof dest[0] === 'number' ? dest[0] : await pdf.getPageIndex(dest[0])

          if (index >= 0 && index < pdf.numPages) {
            chapters.push({ title: entry.title, page: index + 1, depth })
          }
        }
      } catch {
        // Ignore broken destinations without losing the following chapters.
      }

      await visit(entry.items, depth + 1)
    }
  }

  await visit(items, 0)

  return chapters
}
