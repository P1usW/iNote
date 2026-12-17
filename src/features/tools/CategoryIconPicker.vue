<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  Banknote,
  Car,
  ChevronDown,
  HeartPulse,
  House,
  Leaf,
  Palette,
  Shapes,
  Smile,
  Utensils,
} from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogTitle, DialogTrigger } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { playUiSound } from '@/ui/sounds'
import { useKit } from './kit'

const icon = defineModel<string>({ required: true })
const { l } = useKit()
const open = ref(false)
const custom = ref('')

// Space-separated entries keep multi-code-point emoji together.
const groups = [
  {
    label: 'emojiMoney',
    symbol: Banknote,
    items:
      '💰 💵 💶 💷 💴 💳 🪙 💸 🧾 🏦 🏧 💎 💼 📈 📉 📊 📅 🧮 📋 📁 📌 ✏️ 🖇️ 📦 💻 🖥️ 📱 🖨️ 🛠️ 🔑',
  },
  {
    label: 'food',
    symbol: Utensils,
    items:
      '🍽️ 🛒 🍞 🥐 🥨 🥖 🍎 🍊 🍌 🍇 🥑 🥕 🍔 🍕 🍟 🍣 🍜 🍝 🥗 🍱 🍳 🥩 🧀 🍰 🍫 🍦 ☕ 🍵 🥛 🥤',
  },
  {
    label: 'emojiHome',
    symbol: House,
    items:
      '🏠 🏢 🏗️ 🛋️ 🛏️ 🛁 🚿 🪴 💡 🔌 🔋 📺 🧺 🧹 🧼 🧻 🧴 🔧 🛍️ 🎁 👕 👗 👖 👔 🧥 🧦 👟 👜 🎒 ⌚',
  },
  {
    label: 'transport',
    symbol: Car,
    items:
      '🚗 🚙 🚕 🚌 🚎 🚐 🚚 🚛 🏍️ 🛵 🚲 🛴 🚇 🚆 🚂 🚊 🚄 🚁 ✈️ 🛫 🛳️ ⛵ 🗺️ 🧭 ⛽ 🅿️ 🚦 🧳 🏨 🏝️',
  },
  {
    label: 'health',
    symbol: HeartPulse,
    items:
      '❤️ 💊 🏥 🩺 🩹 💉 🩸 🦷 👓 🦯 🧠 🫀 🧘 🏃 🚴 🏊 🏋️ ⚽ 🏀 🎾 🏐 🥊 🏓 🎿 ⛸️ 🏆 🥇 🥈 🥉 💧',
  },
  {
    label: 'emojiLeisure',
    symbol: Palette,
    items:
      '🎨 🖌️ 🧵 🧶 📷 🎥 🎬 🎭 🎪 🎫 🎮 🎲 🧩 🎳 🎯 🎸 🎹 🎻 🎧 🎤 🎵 🎓 📚 📖 🔬 🔭 🎂 🎉 🎈 🎄',
  },
  {
    label: 'emojiNature',
    symbol: Leaf,
    items:
      '🐶 🐱 🐹 🐰 🐻 🐼 🦊 🐴 🐟 🐢 🐦 🐾 🌱 🌿 🌲 🌳 🌵 🌻 🌷 🌹 🌸 🍀 ☀️ 🌙 🌈 ☔ ❄️ 🌊 🔥 🌍',
  },
  {
    label: 'emojiFaces',
    symbol: Smile,
    items:
      '😀 😄 😁 😂 😊 😇 🙂 😉 😍 😘 😋 😎 🤩 🥳 🤗 🤔 😴 🙃 😅 🥲 😢 😭 😤 🤯 😱 🤓 🤖 👋 👍 🙌',
  },
  {
    label: 'emojiSymbols',
    symbol: Shapes,
    items:
      '🔹 🔸 🔴 🟠 🟡 🟢 🔵 🟣 🟤 ⚫ ⚪ ⭐ ✨ 🌟 ⚡ 💫 📍 🏷️ 🔔 ⏰ 🔒 ✅ ❌ ❗ ❓ ♻️ 💜 💙 💚 🧡',
  },
].map((group) => ({ ...group, items: group.items.split(' ') }))
const initialGroup = computed(
  () => groups.find((g) => g.items.includes(icon.value))?.label ?? groups[0].label,
)

function choose(value: string) {
  icon.value = value
  open.value = false
}

function onOpenChange(value: boolean) {
  custom.value = ''
  open.value = value
}
</script>

<template>
  <Dialog :open="open" @update:open="onOpenChange">
    <DialogTrigger as-child>
      <button
        type="button"
        class="icon-trigger"
        data-sound="dialog"
        :aria-label="l('chooseEmoji')"
        :title="l('chooseEmoji')"
      >
        <span class="truncate">{{ icon }}</span>
        <ChevronDown class="size-4 shrink-0 text-muted-foreground" />
      </button>
    </DialogTrigger>
    <DialogContent
      data-ui-sounds
      :aria-describedby="undefined"
      class="sm:max-w-[554px] max-h-[calc(100vh-32px)] overflow-y-auto p-5"
    >
      <DialogTitle>{{ l('chooseEmoji') }}</DialogTitle>
      <Tabs
        orientation="vertical"
        :default-value="initialGroup"
        class="gap-4"
        @update:model-value="playUiSound('tab')"
      >
        <TabsList class="shrink-0" :aria-label="l('groups')">
          <TabsTrigger
            v-for="group in groups"
            :key="group.label"
            :value="group.label"
            class="min-h-8 px-2"
          >
            <component :is="group.symbol" />
            {{ l(group.label) }}
          </TabsTrigger>
        </TabsList>
        <TabsContent
          v-for="group in groups"
          :key="group.label"
          :value="group.label"
          class="grid grid-cols-6 gap-1"
        >
          <button
            v-for="item in group.items"
            :key="item"
            type="button"
            class="emoji"
            :aria-pressed="icon === item"
            data-sound="select"
            @click="choose(item)"
          >
            {{ item }}
          </button>
        </TabsContent>
      </Tabs>
      <form
        class="flex items-center gap-2 border-t pt-4"
        @submit.prevent="choose(custom.trim())"
      >
        <Input
          v-model="custom"
          :placeholder="l('customEmoji')"
          :aria-label="l('customEmoji')"
          maxlength="32"
        />
        <Button type="submit" :disabled="!custom.trim()" data-sound="select">
          {{ l('useEmoji') }}
        </Button>
      </form>
    </DialogContent>
  </Dialog>
</template>

<style scoped>
.icon-trigger {
  display: inline-flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  height: var(--control-height);
  width: 76px;
  padding: 0 10px;
  background: var(--background);
  border: 1px solid var(--border);
  border-radius: 8px;
  color: var(--foreground);
  font-size: 19px;
}
.emoji {
  display: grid;
  place-items: center;
  border-radius: var(--radius);
  font-size: 24px;
}
.icon-trigger:hover,
.emoji:hover,
.emoji[aria-pressed='true'] {
  background: var(--muted);
}
.emoji[aria-pressed='true'] {
  box-shadow: inset 0 0 0 1px var(--ring);
}
</style>
