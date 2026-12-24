import { CodeMirrorBlock, codeBlockView } from '@milkdown/kit/component/code-block'
import { codeBlockSchema } from '@milkdown/kit/preset/commonmark'
import { $view } from '@milkdown/kit/utils'
import { codeLanguage, textLanguage } from './markdownCode'

// Crepe leaves the previous grammar active when its loader returns undefined.
// Undoing a language change to an unknown fence must explicitly restore text.
export const markdownBlocks = $view(codeBlockSchema.node, () => {
  const createBlock = codeBlockView.view

  return (...args) => {
    const block = createBlock(...args)

    if (block instanceof CodeMirrorBlock) {
      // The stock loader is shared. Scope pending imports to this block only.
      const loader: typeof block.loader = Object.create(block.loader)

      loader.load = async (name) => {
        const language = codeLanguage(name) ?? textLanguage
        const support = await language.load()

        return block.node.attrs.language === name ? support : undefined
      }

      block.loader = loader
    }

    return block
  }
})
