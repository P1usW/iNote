import { shallowRef } from 'vue'
import {
  createRouter,
  createWebHashHistory,
  type RouteLocationNormalized,
} from 'vue-router'
import { api, readDraft, type DraftFile } from '@/api'
import { active, restoreSession } from '@/features/profiles/session'
import { folderIndex, loadFolders } from '@/features/workspace/folders'
import { activeDocument } from '@/features/editors/useDocument'
import { busy, dismissFeedback, error, report } from '@/ui/feedback'
import { prompt } from '@/ui/pageActions'
import { todayPrefs, initialPrefs } from './features/tools/personal'
import { homeRoute, personalRoute } from './navigation'
import { tools } from '@/features/tools/registry'
import { flushDraft } from '@/features/tools/drafts'

declare module 'vue-router' {
  interface RouteMeta {
    initialContent?: DraftFile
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
          component: () => import('@/features/editors/DocumentPage.vue'),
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

  if (to.name === 'settings') {
    return true
  }

  const profile = active.value

  if (!profile) {
    initializedProfile = null
    todayPrefs.value = initialPrefs()

    return to.name === 'login' || { name: 'login' }
  }

  if (initializedProfile !== profile) {
    const prefs = await api<ReturnType<typeof initialPrefs>>(profile, {
      op: 'listRecords',
      kind: 'today_preferences',
    }).catch(report)

    if (active.value !== profile) {
      return false
    }

    todayPrefs.value = prefs?.[0] ?? initialPrefs()
    initializedProfile = profile

    // Only choose a landing page at sign-in. Preserve explicit deep links.
    if (
      todayPrefs.value.auto &&
      (from.name === 'login' || to.name === 'home' || to.name === 'login')
    ) {
      return personalRoute('today')
    }
  }

  if (to.name === 'login' || to.name === 'home') {
    const home = homeRoute()

    return home.name === to.name || home
  }

  if (to.params.profile !== active.value) {
    return homeRoute()
  }

  if (to.name === 'profile' || tools.some((tool) => tool.id === to.name)) {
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

  pendingRoute.value = to

  try {
    await flushDraft()

    if (to.path === from.path && from.matched.length) {
      if (
        to.name === 'document' &&
        (to.query.card !== from.query.card || to.query.view !== from.query.view)
      ) {
        await activeDocument.flush()
      }

      return
    }

    await activeDocument.flush()

    if (to.name === 'document') {
      to.meta.initialContent = await readDraft(
        String(to.params.profile),
        String(to.params.folder),
        String(to.params.name),
      )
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

  if (failure || (from.matched.length && to.path === from.path)) {
    return
  }

  prompt.value = null
  activeDocument.close()

  if (to.name === 'document') {
    const profile = String(to.params.profile)
    const folder = String(to.params.folder)
    const name = String(to.params.name)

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
    activeDocument.activate(
      {
        profile: String(to.params.profile),
        folder: String(to.params.folder),
        name: String(to.params.name),
      },
      to.meta.initialContent!,
    )
  }
})

router.onError((cause, to) => {
  if (pendingRoute.value === to) {
    pendingRoute.value = null
  }

  report(cause)
})
