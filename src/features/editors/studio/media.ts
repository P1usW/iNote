import { invoke } from '@tauri-apps/api/core'
import { base64 } from '../../tools/devModel'
import { report } from '@/ui/feedback'

export async function imageData(file: File, max = 2048, jpeg = false) {
  if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type)) {
    throw 'invalidToolData'
  }

  const img = await createImageBitmap(file)
  const scale = Math.min(1, max / Math.max(img.width, img.height))
  const canvas = document.createElement('canvas')

  canvas.width = Math.max(1, Math.round(img.width * scale))
  canvas.height = Math.max(1, Math.round(img.height * scale))
  const ctx = canvas.getContext('2d')!

  if (jpeg) {
    ctx.fillStyle = 'white'
    ctx.fillRect(0, 0, canvas.width, canvas.height)
  }

  ctx.drawImage(img, 0, 0, canvas.width, canvas.height)
  img.close()

  return canvas.toDataURL(jpeg ? 'image/jpeg' : 'image/png', 0.9)
}

export async function saveFile(name: string, data: string | Uint8Array) {
  try {
    const bytes = typeof data === 'string' ? new TextEncoder().encode(data) : data

    await invoke('save_export', { name, base64: base64(bytes) })
  } catch (e) {
    report(e)
  }
}

export function svgSource(el: SVGSVGElement, view?: number[], transparent = false) {
  const copy = el.cloneNode(true) as SVGSVGElement

  copy.querySelectorAll('[data-ui]').forEach((n) => n.remove())
  const box = view ?? [0, 0, el.viewBox.baseVal.width, el.viewBox.baseVal.height]

  copy.setAttribute('viewBox', box.join(' '))
  copy.setAttribute('width', String(box[2]))
  copy.setAttribute('height', String(box[3]))
  copy.removeAttribute('style')

  if (!transparent) {
    copy.style.background = 'white'
  }

  return new XMLSerializer().serializeToString(copy)
}

export async function raster(source: string) {
  const image = new Image()

  image.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(source)
  await image.decode()
  const canvas = document.createElement('canvas')
  const scale = Math.min(
    2,
    8192 / Math.max(image.width, image.height),
    Math.sqrt(22000000 / (image.width * image.height)),
  )

  canvas.width = Math.ceil(image.width * scale)
  canvas.height = Math.ceil(image.height * scale)
  canvas.getContext('2d')!.drawImage(image, 0, 0, canvas.width, canvas.height)

  return new Promise<Uint8Array>((resolve, reject) =>
    canvas.toBlob((blob) => {
      if (blob) {
        blob
          .arrayBuffer()
          .then((a) => resolve(new Uint8Array(a)))
          .catch(reject)
      } else {
        reject('storage')
      }
    }),
  )
}

export async function exportArt(name: string, format: string, pages: string[]) {
  try {
    if (format === 'pdf') {
      const { PDFDocument } = await import('pdf-lib')
      const pdf = await PDFDocument.create()

      for (const page of pages) {
        const picture = await pdf.embedPng(await raster(page))
        const { width, height } = picture.scale(0.5)

        pdf.addPage([width, height]).drawImage(picture, { x: 0, y: 0, width, height })
      }

      await saveFile(name + '.pdf', await pdf.save())
    } else {
      await saveFile(
        name + '.' + format,
        format === 'svg' ? pages[0] : await raster(pages[0]),
      )
    }
  } catch (e) {
    report(e)
  }
}
