<script setup lang="ts">
import { ref, reactive, watchEffect } from 'vue'
import QRCode from 'qrcode'
import { qrContent } from './universal'
import ToolPage from './ToolPage.vue'
import { useKit } from './kit'

const { l, copy, download } = useKit()
const type = ref('text')
const v = reactive({
  main: '',
  security: 'WPA',
  password: '',
  phone: '',
  email: '',
  body: '',
  subject: '',
})
const size = ref(512)
const dark = ref('#101820')
const light = ref('#ffffff')
const level = ref<'L' | 'M' | 'Q' | 'H'>('M')
const canvas = ref<HTMLCanvasElement>()
const svg = ref('')
const error = ref('')

function luminance(color: string) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(color.slice(i, i + 2), 16) / 255

    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })

  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

watchEffect((cleanup) => {
  let stale = false

  cleanup(() => {
    stale = true
  })
  svg.value = ''
  error.value = ''
  const target = canvas.value

  if (!target || !v.main) {
    return
  }

  if ((luminance(light.value) + 0.05) / (luminance(dark.value) + 0.05) < 4.5) {
    error.value = 'contrast'

    return
  }

  try {
    const value = qrContent(type.value, v)

    if (value.length > 7089) {
      throw Error()
    }

    const options = {
      width: size.value,
      margin: 4,
      errorCorrectionLevel: level.value,
      color: { dark: dark.value, light: light.value },
    }

    if (QRCode.create(value, options).modules.size + 8 > size.value) {
      throw Error()
    }

    const temp = document.createElement('canvas')

    Promise.all([
      QRCode.toCanvas(temp, value, options),
      QRCode.toString(value, { ...options, type: 'svg' }),
    ])
      .then(([, markup]) => {
        if (!stale) {
          target.width = target.height = temp.width
          target.getContext('2d')!.drawImage(temp, 0, 0)
          svg.value = markup
        }
      })
      .catch(() => {
        if (!stale) {
          error.value = 'qrError'
        }
      })
  } catch {
    error.value = 'qrError'
  }
})

function image(save: boolean) {
  canvas.value?.toBlob((blob) => {
    if (blob) {
      return save ? download('qr.png', blob) : copy(blob)
    }
  })
}
</script>

<template>
  <ToolPage>
    <div class="columns">
      <div class="panel">
        <select v-model="type" :aria-label="l('type')" @change="v.main = ''">
          <option
            v-for="key in ['text', 'url', 'wifi', 'email', 'phone', 'credential']"
            :key="key"
            :value="key"
          >
            {{ key === 'wifi' ? 'Wi-Fi' : key === 'url' ? 'URL' : l(key) }}
          </option>
        </select>
        <label>
          {{
            type === 'wifi'
              ? l('networkName')
              : type === 'credential'
                ? l('name')
                : type === 'url'
                  ? 'URL'
                  : l(type)
          }}
          <textarea v-model="v.main" />
        </label>
        <template v-if="type === 'wifi'">
          <label>
            {{ l('security') }}
            <select v-model="v.security">
              <option>WPA</option>
              <option>WEP</option>
              <option value="nopass">{{ l('none') }}</option>
            </select>
          </label>
          <label v-if="v.security !== 'nopass'">
            {{ l('secret') }}
            <input type="password" v-model="v.password" />
          </label>
        </template>
        <template v-if="type === 'credential'">
          <label>
            {{ l('phone') }}
            <input v-model="v.phone" />
          </label>
          <label>
            {{ l('email') }}
            <input v-model="v.email" />
          </label>
        </template>
        <template v-if="type === 'email'">
          <label>
            {{ l('subject') }}
            <input v-model="v.subject" />
          </label>
          <label>
            {{ l('text') }}
            <textarea v-model="v.body" />
          </label>
        </template>
        <div class="fields">
          <label>
            {{ l('size') }}
            <select v-model="size">
              <option v-for="n in [256, 512, 1024, 2048]" :value="n" :key="n">
                {{ n }} px
              </option>
            </select>
          </label>
          <label>
            {{ l('correction') }}
            <select v-model="level">
              <option v-for="q in ['L', 'M', 'Q', 'H']" :key="q">{{ q }}</option>
            </select>
          </label>
          <label>
            {{ l('color') }}
            <input type="color" v-model="dark" />
          </label>
          <label>
            {{ l('background') }}
            <input type="color" v-model="light" />
          </label>
        </div>
      </div>
      <div class="panel items-center">
        <canvas v-show="svg" ref="canvas" class="w-full max-w-80 rounded-md" />
        <p v-if="error" class="bad">{{ l(error) }}</p>
        <p v-else-if="!svg" class="muted">{{ l('source') }}</p>
        <div class="line">
          <button :disabled="!svg" @click="image(false)">{{ l('copy') }}</button>
          <button :disabled="!svg" @click="image(true)">PNG</button>
          <button :disabled="!svg" @click="download('qr.svg', svg)">SVG</button>
        </div>
      </div>
    </div>
  </ToolPage>
</template>
