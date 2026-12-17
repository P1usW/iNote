import { onUnmounted, watch } from 'vue'
import { useEventListener } from '@vueuse/core'
import { session } from '@/features/profiles/session'
import { activeDocument } from '@/features/editors/useDocument'
import { error, notice } from './feedback'
import { prompt } from './pageActions'
import * as effects from '@/assets/uisound'

type Effect = keyof typeof effects

const levels: Partial<Record<Effect, number>> = {
  caution: 0.18,
  login: 0.18,
  paste: 0.15,
  installUpdate: 0.15,
  checkUpdate: 0.2,
}
const buffers = new Map<string, Promise<AudioBuffer>>()
let audio: AudioContext | undefined

async function play(effect: Effect) {
  const url = effects[effect]
  const context = (audio ??= new AudioContext())

  if (context.state === 'suspended') {
    await context.resume()
  }

  if (context !== audio) {
    return
  }

  let buffer = buffers.get(url)

  if (!buffer) {
    buffer = fetch(url)
      .then((response) => response.arrayBuffer())
      .then((data) => context.decodeAudioData(data))
    buffers.set(url, buffer)
  }

  const decoded = await buffer

  if (context !== audio) {
    return
  }

  const source = context.createBufferSource()
  const volume = context.createGain()

  source.buffer = decoded
  volume.gain.value = levels[effect] ?? 0.35
  source.connect(volume).connect(context.destination)
  source.start()
}

export function playUiSound(effect: Effect) {
  if (!session.value.settings.uiSounds) {
    return
  }

  // Audio is optional. A failed load must never interrupt the action or trigger a toast.
  play(effect).catch(() => buffers.delete(effects[effect]))
}

function stopAudio() {
  const previous = audio

  audio = undefined
  buffers.clear()

  return previous?.close().catch(() => {})
}

// Only the application shell opts in. Editors and their portalled dialogs stay silent.
function uiTarget(event: Event) {
  const target = event.target

  return target instanceof Element &&
    !target.closest('[data-quiet]') &&
    target.closest('[data-ui-sounds]')
    ? target
    : null
}

function click(event: MouseEvent) {
  const control = uiTarget(event)?.closest<HTMLElement>(
    'button, a[href], input, textarea, [role="menuitem"], [role="button"]',
  )

  if (
    !control ||
    control.matches(
      ':disabled, [aria-disabled="true"], [role="switch"], [role="tab"], [aria-haspopup="menu"]',
    )
  ) {
    return
  }

  const effect = control.dataset.sound as Effect | undefined

  if (effect && Object.hasOwn(effects, effect)) {
    playUiSound(effect)
  } else if (control.matches('input, textarea')) {
    playUiSound('focus')
  } else if (control.matches('[role="menuitem"]')) {
    playUiSound('select')
  } else {
    playUiSound('button')
  }
}

function inputSound(inputType: string): Effect {
  if (inputType === 'insertFromPaste') {
    return 'paste'
  }

  if (inputType === 'deleteByCut') {
    return 'cut'
  }

  return inputType.startsWith('delete') ? 'erase' : 'type'
}

export function useUiSounds() {
  useEventListener(document, 'click', click, true)
  useEventListener(document, 'input', (event) => {
    if (event instanceof InputEvent && !event.isComposing && uiTarget(event)) {
      playUiSound(inputSound(event.inputType))
    }
  })
  useEventListener(document, 'change', (event) => {
    if (uiTarget(event) instanceof HTMLSelectElement) {
      playUiSound('select')
    }
  })

  watch(
    () => session.value.settings.uiSounds,
    (enabled) => {
      if (!enabled) {
        return stopAudio()
      }
    },
  )
  watch(notice, (message) => {
    if (message) {
      playUiSound('notification')
    }
  })
  watch(error, (message) => {
    if (
      message &&
      (!activeDocument.location.value || (prompt.value && !prompt.value.editor))
    ) {
      playUiSound('caution')
    }
  })
  onUnmounted(stopAudio)
}
