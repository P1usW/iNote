import { readDraft, titleOf } from '@/api'
import { catalog, focusTab } from '../workspace/tabs'
import { active } from '../profiles/session'
import type { TaskRef } from './activityModel'
import type { Task } from '../editors/studio/planModel'

export type TaskRow = TaskRef & Task & { path: string; board: string; gantt: boolean }
export const taskId = (task?: TaskRef) => (task ? task.uid + ':' + task.number : '')
export const taskRef = (task: TaskRef) => ({ uid: task.uid, number: task.number })
export function taskLabel(task: TaskRow) {
  return task.path + ' · #' + task.number + ' ' + task.title
}

export async function listTasks(gantt = false, only?: string) {
  const profile = active.value!
  const files = [...catalog.value.values()].filter(
    (f) =>
      (!only || only === f.uid) &&
      (f.name.endsWith('.todo.json') || (gantt && f.name.endsWith('.gantt.json'))),
  )
  const items: TaskRow[] = []

  for (const file of files) {
    if (active.value !== profile) {
      return []
    }

    try {
      const raw = await readDraft(profile, file.folder, file.name)

      if (raw.uid !== file.uid) {
        continue
      }

      const doc = JSON.parse(raw.content)
      const standalone = file.name.endsWith('.gantt.json')
      const tasks: Task[] = standalone
        ? doc.tasks
        : [
            ...doc.columns.flatMap((c: { cards: Task[] }) => c.cards),
            ...(doc.backlog ?? []),
          ]

      for (const { number, title, due, start, milestone, done } of tasks) {
        items.push({
          uid: file.uid,
          number,
          title,
          due,
          start,
          milestone,
          done,
          board: titleOf(file.name),
          path: file.folder + ' / ' + titleOf(file.name),
          gantt: standalone,
        })
      }
    } catch (error) {
      console.warn(error)
    }
  }

  return items
}

export function openTask(task: TaskRef) {
  return focusTab(task.uid, { card: String(task.number) })
}
