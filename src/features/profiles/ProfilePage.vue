<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { Camera, Star, Trash2 } from '@lucide/vue'
import { api, type ToolId } from '@/api'
import { Button } from '@/components/ui/button'
import { categories, favoriteTools, tools } from '@/features/tools/registry'
import { personalRoute } from '@/navigation'
import { run } from '@/ui/feedback'
import { active, applySnapshot, user } from './session'
import ProfileAvatar from './ProfileAvatar.vue'

const { t } = useI18n()
const router = useRouter()
const picker = ref<HTMLInputElement>()
const search = ref('')
const groups = computed(() => {
  const query = search.value.trim().toLowerCase()
  const visible = tools.filter((tool) =>
    [tool.id, tool.keywords, t(tool.label)].join(' ').toLowerCase().includes(query),
  )

  return [
    {
      title: 'favorites',
      favorite: true,
      items: visible.filter((tool) => favoriteTools.value.includes(tool)),
    },
    ...categories.map((category) => ({
      title: 'kit.' + category,
      favorite: false,
      items: visible.filter(
        (tool) => tool.category === category && !favoriteTools.value.includes(tool),
      ),
    })),
  ].filter((group) => group.items.length)
})

function favorite(tool: ToolId, value: boolean) {
  return run(async () => {
    applySnapshot(
      await api(active.value, { op: 'setToolFavorite', tool, favorite: value }),
    )
  })
}

async function crop(file: File) {
  if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type)) {
    throw 'invalidAvatar'
  }

  const url = URL.createObjectURL(file)

  try {
    const image = new Image()

    image.src = url
    await image.decode()

    const size = Math.min(image.naturalWidth, image.naturalHeight)
    const canvas = document.createElement('canvas')

    canvas.width = canvas.height = 256

    const ctx = canvas.getContext('2d')!

    ctx.imageSmoothingQuality = 'high'
    ctx.drawImage(
      image,
      (image.naturalWidth - size) / 2,
      (image.naturalHeight - size) / 2,
      size,
      size,
      0,
      0,
      256,
      256,
    )

    return canvas.toDataURL('image/png').split(',')[1]
  } catch {
    throw 'invalidAvatar'
  } finally {
    URL.revokeObjectURL(url)
  }
}

function updatePhoto(file: File | null) {
  return run(async () => {
    const profile = active.value
    const avatar = file ? await crop(file) : null

    applySnapshot(await api(profile, { op: 'setAvatar', avatar }))
  })
}

function choosePhoto() {
  const file = picker.value?.files?.[0]

  if (file) {
    picker.value!.value = ''

    return updatePhoto(file)
  }
}
</script>

<template>
  <section v-if="user" class="profile-page min-h-0 flex-1 overflow-y-auto">
    <div class="page">
      <header>
        <ProfileAvatar :profile="user" class="photo" />
        <div class="min-w-0">
          <h1>{{ user.login }}</h1>
          <div class="actions mt-3">
            <input
              ref="picker"
              hidden
              type="file"
              accept="image/png,image/jpeg,image/webp"
              @change="choosePhoto"
            />
            <Button size="sm" variant="outline" @click="picker?.click()">
              <Camera />
              {{ t(user.avatar ? 'changePhoto' : 'addPhoto') }}
            </Button>
            <Button
              v-if="user.avatar"
              size="icon-sm"
              variant="ghost"
              :aria-label="t('removePhoto')"
              :title="t('removePhoto')"
              data-sound="remove"
              @click="updatePhoto(null)"
            >
              <Trash2 />
            </Button>
          </div>
        </div>
      </header>
      <input
        v-model="search"
        type="search"
        class="mt-6 w-full rounded-lg border bg-background px-4 py-2"
        :aria-label="t('kit.search')"
        :placeholder="t('kit.search') + '…'"
      />
      <p v-if="!groups.length" class="muted mt-6">{{ t('kit.empty') }}</p>
      <template v-for="group in groups" :key="group.title">
        <section v-if="group.items.length" class="tool-section">
          <h2>{{ t(group.title) }}</h2>
          <div class="tool-grid">
            <div
              v-for="tool in group.items"
              :key="tool.id"
              class="tool-tile"
              :class="tool.category"
            >
              <button
                class="tool-open"
                data-sound="open"
                @click="router.push(personalRoute(tool.id))"
              >
                <span><component :is="tool.icon" /></span>
                {{ t(tool.label) }}
              </button>
              <Button
                class="tool-star"
                size="icon-sm"
                variant="ghost"
                :aria-pressed="group.favorite"
                :aria-label="
                  t(group.favorite ? 'removeFavorite' : 'addFavorite', {
                    name: t(tool.label),
                  })
                "
                :title="
                  t(group.favorite ? 'removeFavorite' : 'addFavorite', {
                    name: t(tool.label),
                  })
                "
                data-sound="pin"
                @click="favorite(tool.id, !group.favorite)"
              >
                <Star :fill="group.favorite ? 'currentColor' : 'none'" />
              </Button>
            </div>
          </div>
        </section>
      </template>
    </div>
  </section>
</template>

<style scoped>
.profile-page header {
  display: flex;
  align-items: center;
  gap: 22px;
  padding-bottom: 32px;
  border-bottom: 1px solid var(--border);
}
.photo {
  width: 96px;
  height: 96px;
  border-radius: 24px;
  font-size: 38px;
}
.tool-section {
  margin-top: 30px;
}
.tool-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(144px, 1fr));
  gap: 14px;
  margin-top: 14px;
}
.tool-tile {
  position: relative;
  border-radius: 16px;
  border: 1px solid var(--border);
  background: var(--card);
  box-shadow: 0 2px 3px #00000005;
  transition:
    background 150ms,
    border-color 150ms;
}
.tool-tile:hover,
.tool-tile:focus-within {
  background: var(--muted);
  border-color: var(--ring);
}
.tool-open {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
  width: 100%;
  padding: 28px 8px 20px;
  border-radius: inherit;
  font-weight: 550;
}
.tool-open span {
  display: grid;
  place-items: center;
  width: 52px;
  height: 52px;
  border-radius: 15px;
  background: #e2eee8;
  color: #295f4c;
}
:global(.dark .tool-open span) {
  background: #203d34;
  color: #a4dec6;
}
.tool-open svg {
  width: 28px;
  height: 28px;
  stroke-width: 1.7;
}
.engineering .tool-open span {
  background: color-mix(in srgb, #668bed 16%, var(--card));
  color: light-dark(#3053a2, #b0c9ff);
}
.life .tool-open span {
  background: color-mix(in srgb, #ef9951 17%, var(--card));
  color: light-dark(#9e511c, #ffc898);
}
.tool-star {
  position: absolute;
  top: 5px;
  right: 5px;
  opacity: 0;
  transition: opacity 120ms;
}
.tool-tile:hover .tool-star,
.tool-tile:focus-within .tool-star,
.tool-star[aria-pressed='true'] {
  opacity: 1;
}
.tool-star[aria-pressed='true'] {
  color: #cd8b16;
}
</style>
