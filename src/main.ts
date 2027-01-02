import { createApp } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { i18n } from './i18n'
import './style.css'
import './ui/motion.css'

document.addEventListener('contextmenu', (event) => event.preventDefault(), true)

async function start() {
  const label = isTauri() ? getCurrentWindow().label : 'main'

  if (label === 'audience' || label.startsWith('pin-')) {
    const { default: Aux } = await import('./features/tools/AuxiliaryWindow.vue')

    createApp(Aux).use(i18n).mount('#app')

    return
  }

  if (label.startsWith('desktop-widget-')) {
    const { default: Widget } = await import('./features/tools/DesktopWidget.vue')

    createApp(Widget).use(i18n).mount('#app')

    return
  }

  if (isTauri() && getCurrentWindow().label === 'quick') {
    const { default: Quick } = await import('./features/system/QuickNote.vue')

    createApp(Quick).use(i18n).mount('#app')

    return
  }

  const [{ default: App }, { router }] = await Promise.all([
    import('./App.vue'),
    import('./router'),
  ])

  const { connectWindows } = await import('./features/workspace/tabs')

  await connectWindows(router)
  createApp(App).use(i18n).use(router).mount('#app')
}

start().catch(console.error)
