import { shallowRef } from 'vue'
import {
  createRouter,
  createWebHashHistory,
  type RouteLocationNormalized,
} from 'vue-router'
import { api, type DraftFile } from '@/api'
import { active, restoreSession } from '@/features/profiles/session'
import { folderIndex, loadFolders } from '@/features/workspace/folders'
import { currentDocument, flushLocal } from '@/features/editors/useDocument'
import {
  activateTab,
  layout,
  prepareTab,
  restoreDesk,
  tabRoute,
  selected,
  detached,
  redirectRemote,
  resetDesk,
  catalog,
} from '@/features/workspace/tabs'
import { busy, dismissFeedback, error, report } from '@/ui/feedback'
import { prompt } from '@/ui/pageActions'
import { todayPrefs, initialPrefs } from './features/tools/personal'
import { homeRoute, personalRoute } from './navigation'
import { tools } from '@/features/tools/registry'
import { flushDraft } from '@/features/tools/drafts'

declare module 'vue-router' {
  interface RouteMeta {
    initialContent?: DraftFile[]
    uid?: string
  }
}

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    {
      path: '/login',
      name: 'login',
      component: () => import('@/features/profiles/LoginPage.vue'),
    },
    {
      path: '/startup',
      name: 'startup',
      component: () => import('@/ui/StartupPage.vue'),
    },
    {
      path: '/',
      component: () => import('@/features/workspace/WorkspaceLayout.vue'),
      children: [
        {
          path: '',
          name: 'home',
          component: () => import('@/features/workspace/EmptyWorkspace.vue'),
        },
        {
          path: 'settings',
          name: 'settings',
          component: () => import('@/features/settings/SettingsPage.vue'),
        },
        {
          path: 'profiles/:profile',
          name: 'profile',
          component: () => import('@/features/profiles/ProfilePage.vue'),
        },
        {
          path: 'profiles/:profile/inbox',
          name: 'inbox',
          component: () => import('@/features/system/InboxPage.vue'),
        },
        {
          path: 'profiles/:profile/trash',
          name: 'trash',
          component: () => import('@/features/system/TrashPage.vue'),
        },
        {
          path: 'profiles/:profile/markdown-help',
          name: 'markdownHelp',
          component: () => import('@/features/editors/MarkdownHelpPage.vue'),
        },
        ...tools.map((tool) => ({
          path: 'profiles/:profile/tools/' + tool.id,
          name: tool.id,
          component: tool.page,
        })),
        {
          path: 'profiles/:profile/folders/:folder',
          name: 'folder',
          component: () => import('@/features/workspace/FolderPage.vue'),
          props: (route) => ({ folderName: route.params.folder }),
        },
        {
          path: 'profiles/:profile/folders/:folder/documents/:name',
          name: 'document',
          component: () => import('@/features/workspace/DocumentDesk.vue'),
        },
      ],
    },
    { path: '/:pathMatch(.*)*', redirect: { name: 'home' } },
  ],
})

let startup: Promise<void> | undefined
let initializedProfile: string | null = null

export const pendingRoute = shallowRef<RouteLocationNormalized | null>(null)

router.beforeEach(async (to, from) => {
  if (busy.value) {
    return false
  }

  if (to.name === 'startup') {
    return (!startup && !!error.value) || { name: 'home' }
  }

  if (!to.redirectedFrom) {
    dismissFeedback()
  }

  try {
    startup ??= restoreSession().then(loadFolders)
    await startup
  } catch (cause) {
    startup = undefined
    report(cause)

    return { name: 'startup' }
  }

  if (to.name === 'settings' && !active.value) {
    return true
  }

  const profile = active.value

  if (!profile) {
    initializedProfile = null
    resetDesk()
    todayPrefs.value = initialPrefs()

    return to.name === 'login' || { name: 'login' }
  }

  if (initializedProfile !== profile) {
    const prefs = detached
      ? undefined
      : await api<ReturnType<typeof initialPrefs>>(profile, {
          op: 'listRecords',
          kind: 'today_preferences',
        }).catch(report)

    if (active.value !== profile) {
      return false
    }

    todayPrefs.value = prefs?.[0] ?? initialPrefs()
    await restoreDesk(profile, todayPrefs.value.auto)
    initializedProfile = profile

    if (detached) {
      return selected.value ? tabRoute(selected.value) : false
    }

    // Only choose a landing page at sign-in. Preserve explicit deep links.
    if (
      todayPrefs.value.auto &&
      (from.name === 'login' || to.name === 'home' || to.name === 'login')
    ) {
      return personalRoute('today')
    }

    if (
      selected.value &&
      (to.name === 'home' || to.name === 'login' || from.name === 'login')
    ) {
      return tabRoute(selected.value)
    }
  }

  if (to.name === 'settings') {
    return true
  }

  if (to.name === 'login' || to.name === 'home') {
    const home = homeRoute()

    return home.name === to.name || home
  }

  if (to.params.profile !== active.value) {
    return homeRoute()
  }

  if (
    to.name === 'markdownHelp' ||
    to.name === 'trash' ||
    to.name === 'inbox' ||
    to.name === 'profile' ||
    tools.some((tool) => tool.id === to.name)
  ) {
    return true
  }

  const folder = folderIndex.value.byPath.get(String(to.params.folder))

  if (!folder) {
    return homeRoute()
  }

  if (
    to.name === 'document' &&
    !folder.documents.some((doc) => doc.name === to.params.name)
  ) {
    return homeRoute(folder.path)
  }
})

router.beforeResolve(async (to, from) => {
  if (busy.value) {
    return false
  }

  const visible =
    from.name === 'document' &&
    to.name === 'document' &&
    layout.panes.some((p) => {
      const doc = catalog.value.get(p.selected)

      return doc && doc.folder === to.params.folder && doc.name === to.params.name
    })

  if (!visible) {
    pendingRoute.value = to
  }

  try {
    await flushDraft()

    await flushLocal()

    if (to.name === 'document') {
      const d = [...catalog.value.values()].find(
        (d) => d.folder === to.params.folder && d.name === to.params.name,
      )

      if (!d || (await redirectRemote(d.uid, to.query))) {
        return false
      }

      to.meta.uid = d.uid
      to.meta.initialContent = await prepareTab(d.uid)
    }
  } catch (cause) {
    report(cause)

    return from.matched.length ? false : homeRoute(String(to.params.folder))
  }
})

router.afterEach((to, from, failure) => {
  if (pendingRoute.value === to) {
    pendingRoute.value = null
  }

  if (failure) {
    return
  }

  prompt.value = null

  if (to.name !== 'document') {
    currentDocument.value = undefined
  }

  if (to.name === 'document') {
    const profile = String(to.params.profile)
    const folder = String(to.params.folder)
    const name = String(to.params.name)

    activateTab(to.meta.uid!, to.query, to.meta.initialContent!)

    if (to.path === from.path) {
      return
    }

    api(profile, { op: 'markOpened', folder, name })
      .then((at) => {
        if (active.value === profile) {
          const doc = folderIndex.value.byPath
            .get(folder)
            ?.documents.find((d) => d.name === name)

          if (doc) {
            doc.openedAt = at
          }
        }
      })
      .catch(report)
  }
})

router.onError((cause, to) => {
  if (pendingRoute.value === to) {
    pendingRoute.value = null
  }

  report(cause)
})
