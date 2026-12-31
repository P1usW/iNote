import { shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import {
  api,
  documentKinds,
  extension,
  titleOf,
  writeDraft,
  type DocumentExtension,
  type WorkspaceItem,
} from '@/api'
import { flushAll } from './tabs'
import { active } from '@/features/profiles/session'
import { documentRoute, folderRoute, homeRoute } from '@/navigation'
import { ask } from '@/ui/pageActions'
import { loadFolders } from './folders'
import { inBranch, joinFolder, leafOf, parentOf } from './folderModel'

export const movingItem = shallowRef<WorkspaceItem>()

export function useFileActions() {
  const { t } = useI18n()
  const route = useRoute()

  function createFolder(parent = '') {
    ask({
      title: t('newFolder'),
      text: '',
      confirm: t('create'),
      async submit(name) {
        await api(active.value, { op: 'createFolder', parent: parent || undefined, name })
        await loadFolders()

        return folderRoute(joinFolder(parent, name))
      },
    })
  }

  function afterFolderChange(path: string, replacement?: string) {
    const current = String(route.params.folder ?? '')

    if (!inBranch(current, path)) {
      return
    }

    if (!replacement) {
      return homeRoute(parentOf(path))
    }

    const next = replacement + current.slice(path.length)

    if (route.name === 'document') {
      return { ...documentRoute(next, String(route.params.name)), query: route.query }
    }

    return folderRoute(next)
  }

  function changeFolder(path: string, rename: boolean) {
    const name = leafOf(path)

    ask({
      title: t(rename ? 'rename' : 'remove') + ' · ' + name,
      text: rename ? name : undefined,
      description: rename ? undefined : t('folderWarning', { name: path }),
      danger: !rename,
      replace: true,
      confirm: t(rename ? 'apply' : 'remove'),
      async submit(to) {
        await flushAll()

        if (rename) {
          await api(active.value, { op: 'renameFolder', name: path, to })
        } else {
          await api(active.value, { op: 'deleteFolder', name: path })
        }

        await loadFolders()

        return afterFolderChange(
          path,
          rename ? joinFolder(parentOf(path), to) : undefined,
        )
      },
    })
  }

  async function moveItem(item: WorkspaceItem, destination: string) {
    const profile = active.value

    await flushAll()
    await api(profile, { op: 'moveItem', ...item, destination: destination || null })
    movingItem.value = undefined
    await loadFolders()

    if (!item.name) {
      return afterFolderChange(item.folder, joinFolder(destination, leafOf(item.folder)))
    }

    if (route.params.folder === item.folder && route.params.name === item.name) {
      return { ...documentRoute(destination, item.name), query: route.query }
    }
  }

  function createDocument(folder: string, ext: DocumentExtension) {
    if (ext === '.pdf.json') {
      const profile = active.value
      const picker = document.createElement('input')

      picker.type = 'file'
      picker.accept = 'application/pdf,.pdf'
      picker.onchange = () => {
        const file = picker.files?.[0]

        if (!file || !profile || profile !== active.value) {
          return
        }

        ask({
          title: t('reader.import'),
          description: t('reader.copy', { folder }),
          text: file.name.replace(/\.pdf$/i, ''),
          confirm: t('reader.import'),
          async submit(base) {
            const name = base.replace(/\.pdf(?:\.json)?$/i, '') + ext
            const { importPdf } = await import('../editors/pdf/pdf')

            await writeDraft(profile, folder, name, await importPdf(file))
            await loadFolders()

            return documentRoute(folder, name)
          },
        })
      }

      picker.click()

      return
    }

    ask({
      title: t(documentKinds[ext].create),
      text: '',
      confirm: t('create'),
      async submit(base) {
        const name = base.endsWith(ext) ? base : base + ext

        await api(active.value, { op: 'createDocument', folder, name })
        await loadFolders()

        return documentRoute(folder, name)
      },
    })
  }

  function changeDocument(folder: string, name: string, rename: boolean) {
    const title = titleOf(name)

    ask({
      editor: route.name === 'document',
      title: t(rename ? 'rename' : 'remove') + ' · ' + title,
      text: rename ? title : undefined,
      description: rename ? undefined : t('docWarning', { name: title }),
      danger: !rename,
      replace: true,
      confirm: t(rename ? 'apply' : 'remove'),
      async submit(base) {
        await flushAll()
        const ext = extension(name)
        const to = base.endsWith(ext) ? base : base + ext

        if (rename) {
          await api(active.value, { op: 'renameDocument', folder, name, to })
        } else {
          await api(active.value, { op: 'deleteDocument', folder, name })
        }

        await loadFolders()

        if (route.name === 'document') {
          return rename ? documentRoute(folder, to) : folderRoute(folder)
        }
      },
    })
  }

  return { createFolder, changeFolder, createDocument, changeDocument, moveItem }
}
