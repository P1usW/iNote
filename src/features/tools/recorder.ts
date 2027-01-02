import { reactive, ref, shallowRef, watch } from 'vue'
import { api, compareRecord } from '@/api'
import { active, externalGeneration } from '@/features/profiles/session'
import { notice, report } from '@/ui/feedback'
import { ask } from '@/ui/pageActions'
import { i18n } from '@/i18n'
import { base64 } from './devModel'
import { counter, elapsed } from './clockModel'
import { media } from './mediaApi'

export type ClipInfo = {
  id: string
  name: string
  at: number
  duration: number
  mime: string
}
export type Clip = ClipInfo & { data: string }
const defaults = () => ({ id: 'prefs', compact: true, desktop: true })

export const recorderPrefs = reactive(defaults())
export const voice = reactive({
  ...counter(),
  recording: false,
  saving: false,
  testing: false,
  connecting: false,
  level: 0,
  device: '',
  error: '',
  revision: 0,
})
export const microphones = shallowRef<MediaDeviceInfo[]>([])
export const pendingClip = shallowRef<{ info: ClipInfo; audio: Blob }>()
export const prefsReady = ref(false)
const t = (key: string) => i18n.global.t('kit.' + key)
const formats = ['audio/webm', 'audio/ogg', 'audio/mp4', 'audio/wav']

export function extension(mime: string) {
  return mime === 'audio/mp4' ? 'm4a' : mime.split('/')[1]
}

let stream: MediaStream | undefined
let context: AudioContext | undefined
let meter = 0
let recorder: MediaRecorder | undefined
let stopped: Promise<void> | undefined
let saving: Promise<void> | undefined
let generation = 0

export const studioTarget = ref<string>()
type Destination = {
  id: string
  asset: string
  append: (blob: Blob) => Promise<void>
  complete: () => Promise<void>
}
let studioDraft: (Destination & { drain: () => Promise<void> }) | undefined

function release() {
  generation++
  clearInterval(meter)
  context?.close().catch(report)
  context = undefined
  stream?.getTracks().forEach((track) => track.stop())
  stream = undefined
  voice.level = 0
  voice.testing = false
  voice.connecting = false
}

export function stopTest() {
  if (!voice.recording) {
    release()
  }
}

export async function listMicrophones() {
  const profile = active.value
  const devices = await navigator.mediaDevices?.enumerateDevices()

  if (profile === active.value) {
    microphones.value = devices?.filter((d) => d.kind === 'audioinput') ?? []
  }
}

export function useRecorder() {
  watch(
    [active, externalGeneration],
    async ([profile], old, cleanup) => {
      let stale = false

      cleanup(() => {
        stale = true
      })
      prefsReady.value = false

      if (profile !== old?.[0]) {
        release()
        microphones.value = []
        recorder = undefined
        pendingClip.value = undefined
        studioDraft = undefined
        studioTarget.value = undefined
        Object.assign(voice, counter(), { recording: false, device: '', error: '' })
        Object.assign(recorderPrefs, defaults())
      }

      if (!profile) {
        return
      }

      try {
        const [saved] = await api<ReturnType<typeof defaults>>(profile, {
          op: 'listRecords',
          kind: 'recorder_preferences',
        })

        if (!stale) {
          Object.assign(recorderPrefs, defaults(), saved)
          prefsReady.value = true
        }
      } catch (error) {
        report(error)
      }
    },
    { immediate: true, flush: 'sync' },
  )
}

export async function changePref(key: 'compact' | 'desktop') {
  const profile = active.value!
  const row = { ...recorderPrefs, [key]: !recorderPrefs[key] }

  await api(profile, { op: 'saveRecord', kind: 'recorder_preferences', row })

  if (active.value === profile) {
    Object.assign(recorderPrefs, row)
  }
}

function monitor(input: MediaStream) {
  context = new AudioContext()
  const analyser = context.createAnalyser()

  context.createMediaStreamSource(input).connect(analyser)
  const buffer = new Uint8Array(analyser.fftSize)

  context.resume().catch(report)
  meter = window.setInterval(() => {
    analyser.getByteTimeDomainData(buffer)
    let peak = 0

    for (const n of buffer) {
      peak = Math.max(peak, Math.abs(n - 128))
    }

    voice.level = Math.min(100, peak * 1.25)
  }, 100)
}

export async function connectMicrophone(test = false, destination?: Destination) {
  if (voice.connecting || voice.recording || voice.saving || pendingClip.value) {
    return
  }

  const owner = active.value

  if (!owner) {
    return
  }

  const token = ++generation

  voice.error = ''
  voice.connecting = true

  try {
    if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
      throw Error('micUnsupported')
    }

    if (!stream) {
      const input = await navigator.mediaDevices.getUserMedia({
        audio: voice.device ? { deviceId: { exact: voice.device } } : true,
      })

      if (token !== generation || owner !== active.value) {
        input.getTracks().forEach((track) => track.stop())

        return
      }

      stream = input
      monitor(input)
      listMicrophones().catch(report)
      input.getAudioTracks()[0].onended = () => {
        if (stream !== input) {
          return
        }

        voice.error = 'micMissing'

        if (voice.recording) {
          finishRecording().catch(report)
        } else {
          release()
        }
      }
    }

    voice.testing = test

    if (!test) {
      const mime = formats.find((type) => MediaRecorder.isTypeSupported(type))

      if (!mime) {
        throw Error('micUnsupported')
      }

      const current = new MediaRecorder(stream, {
        mimeType: mime,
        audioBitsPerSecond: 64000,
      })
      const chunks: Blob[] = []
      let draining: Promise<void> | undefined

      async function drain() {
        if (!destination) {
          return
        }

        draining ??= (async () => {
          while (chunks.length) {
            await destination.append(chunks[0])
            chunks.shift()
          }
        })().finally(() => {
          draining = undefined
        })
        await draining
      }

      let bytes = 0
      const at = Date.now()

      current.ondataavailable = ({ data }) => {
        if (!data.size || current !== recorder) {
          return
        }

        chunks.push(data)
        bytes += data.size

        if (destination) {
          if (!draining) {
            drain().catch((e) => {
              report(e)

              if (current.state === 'recording') {
                toggleRecording()
              }
            })
          }

          return
        }

        // Leave room for Base64 and the last chunk in the 16 MiB record.
        if (bytes >= 11 * 1024 * 1024 && current.state !== 'inactive') {
          voice.error = 'micLimit'
          finishRecording().catch(report)
        }
      }

      current.onerror = () => {
        voice.error = 'micInterrupted'
      }

      stopped = new Promise<void>((resolve) => {
        current.onstop = () => {
          if (current === recorder && active.value === owner) {
            const duration = elapsed(voice, Date.now())
            const info = {
              id: crypto.randomUUID(),
              name:
                t('recorder') +
                ' · ' +
                new Date(at).toLocaleString(i18n.global.locale.value),
              at,
              duration,
              mime,
            }

            recorder = undefined
            release()
            Object.assign(voice, counter(), { recording: false })

            if (bytes) {
              pendingClip.value = { info, audio: new Blob(chunks, { type: mime }) }

              if (destination) {
                studioDraft = { ...destination, drain }
              }

              if (!saving) {
                finishRecording().catch(report)
              }
            } else {
              studioTarget.value = undefined
              voice.error = 'micInterrupted'
            }
          }

          resolve()
        }
      })
      current.start(1000)
      recorder = current
      studioTarget.value = destination?.id
      Object.assign(voice, counter(), { started: at, recording: true })
    }
  } catch (error) {
    if (token === generation) {
      release()
      voice.error =
        error instanceof Error && error.message === 'micUnsupported'
          ? 'micUnsupported'
          : error instanceof DOMException && error.name === 'NotAllowedError'
            ? 'micDenied'
            : error instanceof DOMException && error.name === 'NotFoundError'
              ? 'micMissing'
              : 'micBusy'
    }
  } finally {
    if (token === generation) {
      voice.connecting = false
    }
  }
}

export function toggleRecording() {
  if (!recorder || voice.saving) {
    return
  }

  if (recorder.state === 'recording') {
    recorder.pause()
    voice.elapsed = elapsed(voice, Date.now())
    voice.started = null
  } else if (recorder.state === 'paused') {
    recorder.resume()
    voice.started = Date.now()
  }
}

async function persist() {
  const owner = active.value

  if (recorder) {
    if (recorder.state !== 'inactive') {
      voice.elapsed = elapsed(voice, Date.now())
      voice.started = null
      recorder.stop()
    }

    await stopped
  }

  const clip = pendingClip.value

  if (!owner || !clip) {
    return
  }

  const { info, audio } = clip

  if (studioDraft) {
    await studioDraft.drain()
    await studioDraft.complete()
    studioDraft = undefined
    studioTarget.value = undefined
    pendingClip.value = undefined
    voice.revision++

    return
  }

  let blob = audio

  if (info.mime === 'audio/webm') {
    const { fixWebmDuration } = await import('@fix-webm-duration/fix')

    blob = await fixWebmDuration(audio, info.duration).catch(() => audio)
  }

  const row = { ...info, data: base64(new Uint8Array(await blob.arrayBuffer())) }

  await compareRecord(owner, 'recordings', info.id, undefined, row)

  if (active.value === owner) {
    pendingClip.value = undefined
    voice.revision++
    notice.value = t('micSaved')
  }
}

export async function recoverRecording(discard: boolean) {
  const profile = active.value
  const draft = studioDraft
  const clip = pendingClip.value

  if (!profile || !draft || !clip || voice.saving) {
    return
  }

  const { id, asset } = draft

  voice.saving = true

  try {
    if (discard) {
      await media(profile, { op: 'discardRecording', id, asset })
      studioDraft = undefined
      pendingClip.value = undefined
      studioTarget.value = undefined
    } else {
      await draft.drain()
      await media(profile, {
        op: 'saveRecording',
        id,
        asset,
        ext: extension(clip.info.mime),
      })
    }
  } finally {
    voice.saving = false
  }
}

export function finishRecording() {
  if (voice.saving && !saving) {
    return Promise.reject('busy')
  }

  if (!saving) {
    voice.saving = true
    saving = persist().finally(() => {
      voice.saving = false
      saving = undefined
    })
  }

  return saving
}

export function confirmVoiceExit(action: Parameters<typeof ask>[0]['submit']) {
  stopTest()

  if (!voice.recording && !saving && !pendingClip.value) {
    return false
  }

  ask({
    title: t('stopSave'),
    description: t('micExit'),
    confirm: t('stopSave'),
    replace: true,
    async submit(value) {
      await finishRecording()

      return action(value)
    },
  })

  return true
}
