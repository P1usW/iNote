import { $prose } from '@milkdown/kit/utils'
import { Plugin, PluginKey, TextSelection } from '@milkdown/kit/prose/state'
import type { EditorView } from '@milkdown/kit/prose/view'
import { linkSchema } from '@milkdown/kit/preset/commonmark'
import { pastedUrl } from './linkUrl'

// Pasting a URL over a selection inside one paragraph links the selection instead of replacing it.
// Ctrl+click (Cmd+click on macOS) opens a link in the system browser.
export function markdownLinks(open: (href: string) => void) {
  return $prose((ctx) => {
    const link = linkSchema.type(ctx)

    function linkSelection(view: EditorView, href: string) {
      const { selection } = view.state

      if (
        !(selection instanceof TextSelection) ||
        selection.empty ||
        !selection.$from.sameParent(selection.$to) ||
        !selection.$from.parent.isTextblock ||
        selection.$from.parent.type.spec.code
      ) {
        return false
      }

      const { from, to } = selection
      let code = false

      view.state.doc.nodesBetween(from, to, (node) => {
        if (
          node.marks.some(
            (mark) => mark.type.spec.code || mark.type.name === 'inlineCode',
          )
        ) {
          code = true
        }
      })

      if (code) {
        return false
      }

      view.dispatch(
        view.state.tr
          .removeMark(from, to, link)
          .addMark(from, to, link.create({ href }))
          .scrollIntoView(),
      )

      return true
    }

    return new Plugin({
      key: new PluginKey('inoteMarkdownLinks'),
      props: {
        // DOM handlers run before Milkdown's own paste parsing, so the selection is not replaced.
        handleDOMEvents: {
          paste(view, event) {
            const href = pastedUrl(event.clipboardData?.getData('text/plain') ?? '')

            if (!href || !linkSelection(view, href)) {
              return false
            }

            event.preventDefault()

            return true
          },
          click(view, event) {
            if (!(event.ctrlKey || event.metaKey) || !(event.target instanceof Element)) {
              return false
            }

            const anchor = event.target.closest('a[href]')
            const href =
              anchor && view.dom.contains(anchor) ? anchor.getAttribute('href') : null

            if (!href) {
              return false
            }

            // The webview must never navigate away from the app.
            event.preventDefault()
            open(href)

            return true
          },
        },
      },
    })
  })
}
