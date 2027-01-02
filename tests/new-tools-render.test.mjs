import test from 'node:test'
import assert from 'node:assert/strict'
import { createServer } from 'vite'
import vue from '@vitejs/plugin-vue'
import { createSSRApp } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { createRouter, createMemoryHistory } from 'vue-router'
import { fileURLToPath, URL } from 'node:url'

test('all four personal tools render in an empty profile in both locales', async (ctx) => {
  const server = await createServer({
    configFile: false,
    plugins: [vue()],
    resolve: { alias: { '@': fileURLToPath(new URL('../src', import.meta.url)) } },
    server: { middlewareMode: true, hmr: false, watch: null },
    optimizeDeps: { noDiscovery: true },
  })

  ctx.after(() => server.close())
  const { i18n } = await server.ssrLoadModule('/src/i18n.ts')
  const { session } = await server.ssrLoadModule('/src/features/profiles/session.ts')

  session.value.active = 'demo'
  const { tools } = await server.ssrLoadModule('/src/features/tools/registry.ts')
  const { loaded } = await server.ssrLoadModule('/src/features/tools/widgets.ts')

  loaded.value = true
  const entries = tools.slice(-4)

  assert.deepEqual(
    entries.map((t) => t.id),
    ['screenStudio', 'widgetCenter', 'audioStudio', 'tournaments'],
  )
  globalThis.localStorage = { getItem: () => null }
  ctx.after(() => {
    delete globalThis.localStorage
  })
  const router = createRouter({
    history: createMemoryHistory(),
    routes: entries.map((t) => ({ name: t.id, path: '/' + t.id, component: {} })),
  })

  for (const tool of entries) {
    const { default: Page } = await tool.page()

    await router.push({ name: tool.id })

    for (const language of ['ru', 'en']) {
      i18n.global.locale.value = language
      const app = createSSRApp(Page)

      app.use(i18n)
      app.use(router)
      const html = await renderToString(app)

      assert.ok(html.includes(i18n.global.t(tool.label)), tool.id)
      assert.doesNotMatch(html, /kit\.[a-zA-Z]+/)
    }
  }
})
