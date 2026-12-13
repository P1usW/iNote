import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { api, documentKinds, extension, titleOf, type DocumentExtension } from '@/api'
import { active } from '@/features/profiles/session'
import { documentRoute, folderRoute, homeRoute } from '@/navigation'
import { ask } from '@/ui/pageActions'
import { loadFolders } from './folders'

export function useFileActions() {
  const { t } = useI18n()
  const route = useRoute()

  function createFolder() {
    ask({
      title: t('newFolder'),
      text: '',
      confirm: t('create'),
      async submit(name) {
        await api(active.value, { op: 'createFolder', name })
        await loadFolders()

        return folderRoute(name)
      },
    })
  }

  function changeFolder(name: string, rename: boolean) {
    ask({
      title: t(rename ? 'rename' : 'remove') + ' · ' + name,
      text: rename ? name : undefined,
      description: rename ? undefined : t('folderWarning', { name }),
      danger: !rename,
      replace: true,
      confirm: t(rename ? 'apply' : 'remove'),
      async submit(to) {
        if (rename) {
          await api(active.value, { op: 'renameFolder', name, to })
        } else {
          await api(active.value, { op: 'deleteFolder', name })
        }

        await loadFolders()

        if (route.params.folder !== name) {
          return
        }

        if (rename && route.name === 'document') {
          return { ...documentRoute(to, String(route.params.name)), query: route.query }
        }

        return homeRoute(rename ? to : undefined)
      },
    })
  }

  function createDocument(folder: string, ext: DocumentExtension) {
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

  return { createFolder, changeFolder, createDocument, changeDocument }
}
