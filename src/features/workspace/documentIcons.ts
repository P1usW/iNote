import {
  ArrowRightLeft,
  Columns3,
  FileText,
  Network,
  Table2,
  Waypoints,
  PencilRuler,
  ChartGantt,
  Database,
  Presentation,
  NotebookPen,
  BookOpen,
} from '@lucide/vue'
import type { DocumentExtension } from '@/api'

export const documentIcons = {
  '.notebook.json': NotebookPen,
  '.pdf.json': BookOpen,
  '.table.json': Table2,
  '.mind.json': Waypoints,
  '.canvas.json': PencilRuler,
  '.gantt.json': ChartGantt,
  '.erd.json': Database,
  '.slides.json': Presentation,
  '.md': FileText,
  '.inote.json': Network,
  '.todo.json': Columns3,
  '.mmd': ArrowRightLeft,
} satisfies Record<DocumentExtension, typeof FileText>
