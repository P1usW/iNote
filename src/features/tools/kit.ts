import { useI18n } from 'vue-i18n'
import { notice, report } from '@/ui/feedback'
import { ask } from '@/ui/pageActions'
import { invoke } from '@tauri-apps/api/core'
import { base64 } from './devModel'

export function useKit() {
  const { t, locale } = useI18n()
  const l = (key: string) => t('kit.' + key)

  async function copy(value: string | Blob) {
    try {
      if (typeof value === 'string') {
        await navigator.clipboard.writeText(value)
      } else {
        await navigator.clipboard.write([new ClipboardItem({ [value.type]: value })])
      }

      notice.value = l('copied')
    } catch {
      report(l('error'))
    }
  }

  async function download(name: string, data: string | Blob) {
    try {
      const blob = typeof data === 'string' ? new Blob([data]) : data
      const bytes = new Uint8Array(await blob.arrayBuffer())

      await invoke('save_export', { name, base64: base64(bytes) })
    } catch {
      report(l('error'))
    }
  }

  function confirmRemove(submit: () => Promise<void>) {
    ask({ title: l('confirm'), danger: true, confirm: l('remove'), submit })
  }

  return { l, locale, copy, download, confirmRemove }
}
