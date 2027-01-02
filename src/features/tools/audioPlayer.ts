import { ref, onBeforeUnmount } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { active } from '../profiles/session'
import { report } from '@/ui/feedback'

export function useAudioPlayer(profile: string) {
  const cursor = ref(0)
  const playing = ref(false)
  let context: AudioContext | undefined
  let token = 0
  let raf = 0

  function stop(at = 0) {
    token++
    cancelAnimationFrame(raf)
    context?.close().catch(report)
    context = undefined
    playing.value = false
    cursor.value = at
  }

  onBeforeUnmount(() => stop())

  async function play(id: string, from: number, to: number) {
    stop(from)

    if (to <= from) {
      return
    }

    const gen = token
    const ctx = new AudioContext()

    context = ctx
    playing.value = true

    try {
      await ctx.resume()
      let offset = Math.round(from * 48000)
      const end = Math.round(to * 48000)
      let start = 0
      let next = 0

      async function schedule() {
        if (offset >= end || gen !== token || active.value !== profile) {
          return
        }

        const raw = await invoke<ArrayBuffer>('audio_chunk', {
          profile,
          id,
          start: offset,
        })

        if (gen !== token || active.value !== profile) {
          return
        }

        const pcm = new Float32Array(raw)
        const length = Math.min(pcm.length / 2, end - offset)

        if (!length) {
          stop()

          return
        }

        const buffer = ctx.createBuffer(2, length, 48000)

        for (let channel = 0; channel < 2; channel++) {
          const data = buffer.getChannelData(channel)

          for (let i = 0; i < length; i++) {
            data[i] = pcm[2 * i + channel]
          }
        }

        const node = ctx.createBufferSource()

        node.buffer = buffer
        node.connect(ctx.destination)

        if (!start) {
          start = ctx.currentTime + 0.04
          next = start
        }

        node.start(next)
        next += length / 48000
        offset += length

        if (offset >= end) {
          node.onended = () => {
            if (token === gen) {
              stop(to)
            }
          }
        } else {
          window.setTimeout(
            () => schedule().catch(fail),
            Math.max(0, (next - ctx.currentTime - 1.5) * 1000),
          )
        }
      }

      function fail(e: unknown) {
        if (gen === token) {
          stop()
          report(e)
        }
      }

      function tick() {
        if (gen !== token) {
          return
        }

        cursor.value = Math.max(from, Math.min(to, from + ctx.currentTime - start))
        raf = requestAnimationFrame(tick)
      }

      await schedule()
      tick()
    } catch (e) {
      if (gen === token) {
        stop()
        report(e)
      }
    }
  }

  return { cursor, playing, play, stop }
}
