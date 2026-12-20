import { createApp } from 'vue'
import App from './App.vue'
import { i18n } from './i18n'
import { router } from './router'
import './style.css'
import './workspace.css'
import './ui/motion.css'

document.addEventListener('contextmenu', (event) => event.preventDefault(), true)

createApp(App).use(i18n).use(router).mount('#app')
