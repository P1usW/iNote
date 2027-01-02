import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  isPermissionGranted,
  requestPermission,
  type Options,
} from '@tauri-apps/plugin-notification'

export const reminderRevision = ref(0)
export const notificationsOff = ref(false)

// The JS sendNotification helper returns before the desktop plugin reports errors.
export async function notifyReminder(options: Options) {
  try {
    await invoke('plugin:notification|notify', { options })
  } catch {
    notificationsOff.value = true
  }
}

export async function notificationPermission(request = false) {
  try {
    notificationsOff.value = !(
      (await invoke<boolean>('notifications_enabled')) &&
      ((await isPermissionGranted()) ||
        (request && (await requestPermission()) === 'granted'))
    )
  } catch {
    notificationsOff.value = true
  }

  return !notificationsOff.value
}
