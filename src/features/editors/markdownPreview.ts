import { Editor, parserCtx, schemaCtx } from '@milkdown/kit/core'
import { schema, remarkPlugins } from '@milkdown/kit/preset/commonmark'
import * as gfm from '@milkdown/kit/preset/gfm'

// Share the editor's Markdown rules without mounting an editable view per example.
export async function createPreviewParser() {
  const editor = await Editor.make()
    .enableView(false)
    .use([...schema, ...remarkPlugins, ...gfm.schema, ...gfm.remarkPlugins])
    .create()

  return {
    parse: editor.ctx.get(parserCtx),
    schema: editor.ctx.get(schemaCtx),
    destroy: () => editor.destroy(),
  }
}
