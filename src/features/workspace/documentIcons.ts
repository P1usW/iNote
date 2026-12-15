import { ArrowRightLeft, Columns3, FileText, Network } from '@lucide/vue'
import type { DocumentExtension } from '@/api'

export const documentIcons = {
  '.md': FileText,
  '.inote.json': Network,
  '.todo.json': Columns3,
  '.mmd': ArrowRightLeft,
} satisfies Record<DocumentExtension, typeof FileText>
