import { shallowRef } from 'vue'
import { api, type ItemProperties, type WorkspaceItem } from '@/api'
import { activeDocument } from '@/features/editors/useDocument'
import { active } from '@/features/profiles/session'
import { run } from '@/ui/feedback'
import { inBranch } from './folderModel'

export function useItemProperties(getItem: () => WorkspaceItem) {
  const properties = shallowRef<ItemProperties>()

  function showProperties() {
    return run(async () => {
      const profile = active.value
      const item = getItem()
      const doc = activeDocument.location.value

      if (
        doc &&
        (item.name
          ? doc.folder === item.folder && doc.name === item.name
          : inBranch(doc.folder, item.folder))
      ) {
        await activeDocument.flush()
      }

      properties.value = await api(profile, { op: 'properties', ...item })
    })
  }

  function reveal() {
    return run(() => api(active.value, { op: 'reveal', ...getItem() }))
  }

  return { properties, showProperties, reveal }
}
