<script setup lang="ts">
import { computed, ref, nextTick } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { Camera, Star, Trash2, GripVertical } from '@lucide/vue'
import { api } from '@/api'
import { Button } from '@/components/ui/button'
import { categories, toolById, tools } from '@/features/tools/registry'
import { personalRoute } from '@/navigation'
import { run } from '@/ui/feedback'
import { animate, leaveGrid } from '@/ui/motion'
import { playUiSound } from '@/ui/sounds'
import {
  groupIds,
  insertAt,
  moveTool,
  type Placement,
  type Group,
} from '@/features/tools/toolLayout'
import { useToolDrag } from './useToolDrag'
import { active, applySnapshot, user, session } from './session'
import ProfileAvatar from './ProfileAvatar.vue'

const { t } = useI18n()
const router = useRouter()
const picker = ref<HTMLInputElement>()
const search = ref('')
const page = ref<HTMLElement>()
const announcement = ref('')
const { drag, target, ghost, start, cancel } = useToolDrag(page, commit)

type Tool = (typeof tools)[number]
const groups = computed(() => {
  const query = search.value.trim().toLowerCase()

  return (['favorites', ...categories] as const)
    .map((group) => {
      let ids = groupIds(session.value, tools, group)
      const allowed =
        !!drag.value && (group === 'favorites' || group === drag.value.tool.category)

      if (ids.length && drag.value && target.value?.group === group) {
        ids = insertAt(ids, drag.value.tool.id, target.value.index)
      }

      const items = ids
        .map((id) => toolById.get(id)!)
        .filter((tool) =>
          [tool.id, tool.keywords, t(tool.label)].join(' ').toLowerCase().includes(query),
        )

      return {
        group,
        title: group === 'favorites' ? 'favorites' : 'kit.' + group,
        favorite: group === 'favorites',
        items,
        allowed,
      }
    })
    .filter((group) => group.items.length || group.allowed)
})

function tile(id: string) {
  // A leaving tile can still be mounted above its replacement in Favorites.
  return page.value?.querySelector<HTMLElement>(
    '.tool-slot:not(.tool-leave-active) > [data-tool="' + id + '"]',
  )
}

async function commit(tool: Tool, placement?: Placement) {
  const before = session.value
  const next = moveTool(before, tools, tool, placement)

  if (next === before) {
    return
  }

  const pin = next.favoriteTools.includes(tool.id)
  const crossing = pin !== before.favoriteTools.includes(tool.id)
  const source = tile(tool.id)
  const focus = source?.querySelector(':focus-visible')
    ? placement
      ? '[data-tool-grip]'
      : '.tool-star'
    : null
  const scroller = page.value
  const saved = await run(async () => {
    const snapshot = await api(before.active, {
      op: 'setToolLayout',
      toolOrder: next.toolOrder,
      favoriteTools: next.favoriteTools,
    })
    const shrink = ghost.value ?? source

    if (shrink && crossing) {
      await animate(shrink, [{ scale: 1 }, { scale: 0 }], 150)
    }

    // Anchor a visible neighbor when another section appears above this one.
    const top = scroller?.getBoundingClientRect().top ?? 0
    const anchor =
      !placement && scroller?.scrollTop
        ? Array.from(scroller.querySelectorAll<HTMLElement>('[data-tool]')).find(
            (el) => el !== source && el.getBoundingClientRect().top >= top,
          )
        : undefined
    const y = anchor?.getBoundingClientRect().top

    drag.value = undefined
    target.value = undefined
    applySnapshot(snapshot)
    await nextTick()

    if (scroller && anchor?.isConnected && y !== undefined) {
      scroller.scrollTop += anchor.getBoundingClientRect().top - y
    }

    const destination = tile(tool.id)

    if (crossing && destination) {
      animate(destination, [{ scale: 0 }, { scale: 1 }], 180).catch(console.warn)
    }

    if (placement) {
      playUiSound('pin')
    }

    const group = pin ? 'favorites' : tool.category

    announcement.value = t('movedTool', {
      name: t(tool.label),
      group: t(pin ? 'favorites' : 'kit.' + group),
      position: groupIds(snapshot, tools, group).indexOf(tool.id) + 1,
    })

    return true
  })

  if (focus && saved) {
    await nextTick()
    tile(tool.id)?.querySelector<HTMLElement>(focus)?.focus({ preventScroll: !placement })
  }
}

function moveKey(e: KeyboardEvent, tool: Tool, group: Group) {
  if (
    !['ArrowUp', 'ArrowDown', 'ArrowRight', 'ArrowLeft'].includes(e.key) ||
    drag.value
  ) {
    return
  }

  e.preventDefault()
  const grid = (e.currentTarget as HTMLElement).closest('.tool-grid')!
  const columns = getComputedStyle(grid).gridTemplateColumns.split(' ').length
  const ids = groupIds(session.value, tools, group)
  const offset =
    e.key === 'ArrowRight'
      ? 1
      : e.key === 'ArrowLeft'
        ? -1
        : e.key === 'ArrowDown'
          ? columns
          : -columns
  const index = Math.max(0, Math.min(ids.length - 1, ids.indexOf(tool.id) + offset))

  return commit(tool, { group, index })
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
  <section
    ref="page"
    v-if="user"
    @lostpointercapture.self="cancel"
    :class="{ dragging: drag }"
    class="profile-page min-h-0 flex-1 overflow-y-auto"
  >
    <div
      class="page"
      :class="{ 'empty-favorites': drag && !session.favoriteTools.length }"
    >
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
      <span class="sr-only" aria-live="polite">{{ announcement }}</span>
      <template v-for="group in groups" :key="group.title">
        <section
          class="tool-section"
          :data-group="group.group"
          :class="{ eligible: group.allowed, over: target?.group === group.group }"
        >
          <h2>{{ t(group.title) }}</h2>
          <TransitionGroup
            tag="div"
            name="tool"
            class="tool-grid"
            @before-leave="leaveGrid"
          >
            <div v-if="!group.items.length" class="drop-here" key="empty">
              {{ t('moveHere') }}
            </div>
            <div
              class="tool-slot"
              v-for="tool in group.items"
              :key="tool.id"
              :class="{
                placeholder: drag?.tool.id === tool.id,
                destination: drag?.tool.id === tool.id && target?.group === group.group,
              }"
            >
              <div
                :data-tool="tool.id"
                @pointerdown="!search.trim() && start($event, tool, group.group)"
                @dragstart.prevent
                class="tool-tile"
                :class="[tool.category, { sortable: !search.trim() }]"
              >
                <button
                  class="tool-open"
                  data-sound="open"
                  @click="router.push(personalRoute(tool.id))"
                >
                  <span><component :is="tool.icon" /></span>
                  {{ t(tool.label) }}
                </button>
                <button
                  type="button"
                  data-tool-grip
                  v-if="!search.trim()"
                  class="tool-grip"
                  :aria-label="t('moveTool', { name: t(tool.label) })"
                  :title="t('moveTool', { name: t(tool.label) })"
                  @keydown="moveKey($event, tool, group.group)"
                >
                  <GripVertical :size="16" />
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
                  @click="commit(tool)"
                >
                  <Star :fill="group.favorite ? 'currentColor' : 'none'" />
                </Button>
              </div>
            </div>
          </TransitionGroup>
        </section>
      </template>
      <Teleport to="body">
        <div
          v-if="drag"
          ref="ghost"
          aria-hidden="true"
          class="tool-tile tool-ghost"
          :class="drag.tool.category"
          :style="{
            left: drag.rect.left + 'px',
            top: drag.rect.top + 'px',
            width: drag.rect.width + 'px',
            height: drag.rect.height + 'px',
          }"
        >
          <div class="tool-open">
            <span><component :is="drag.tool.icon" /></span>
            {{ t(drag.tool.label) }}
          </div>
        </div>
      </Teleport>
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
/* Use the profile header as the first drop zone without shifting the grid. */
.empty-favorites {
  position: relative;
}
.empty-favorites > :is(header, input) {
  visibility: hidden;
}
.empty-favorites [data-group='favorites'] {
  position: absolute;
  inset: clamp(30px, 5vw, 70px) clamp(30px, 5vw, 70px) auto;
  margin-top: 0;
}
.over .drop-here {
  background: var(--accent);
  color: var(--foreground);
}
.tool-grid {
  position: relative;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(144px, 1fr));
  gap: 14px;
  margin-top: 14px;
}
.tool-slot {
  min-width: 0;
  border-radius: 16px;
}
.tool-leave-active {
  visibility: hidden;
}
.tool-move {
  transition: transform var(--motion-page) var(--motion-ease);
}
.tool-tile {
  height: 100%;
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

.profile-page {
  overflow-anchor: none;
}
.tool-open {
  height: 100%;
  text-align: center;
  overflow-wrap: anywhere;
}
.tool-tile.sortable .tool-open {
  cursor: grab;
}
.tool-grip {
  position: absolute;
  left: 8px;
  top: 8px;
  opacity: 0;
  color: var(--muted-foreground);
  cursor: grab;
  touch-action: none;
  padding: 4px;
  transition: opacity 150ms;
}
.tool-tile:is(:hover, :focus-within) .tool-grip {
  opacity: 1;
}
@media (hover: none) {
  .tool-grip,
  .tool-star {
    opacity: 1;
  }
}
.tool-section {
  border-radius: 16px;
}
.dragging {
  cursor: grabbing;
  user-select: none;
}
.dragging .tool-section:not(.eligible) {
  opacity: 0.5;
}
.dragging .tool-tile {
  pointer-events: none;
}
.eligible h2 {
  color: var(--muted-foreground);
}
.over h2 {
  color: var(--foreground);
}
.placeholder .tool-tile {
  visibility: hidden;
}
.destination,
.drop-here {
  outline: 2px dashed var(--ring);
  outline-offset: -2px;
  background: color-mix(in srgb, var(--accent) 55%, transparent);
}
.drop-here {
  grid-column: 1/-1;
  min-height: 110px;
  border-radius: 16px;
  display: grid;
  place-items: center;
  color: var(--muted-foreground);
}
.tool-ghost {
  position: fixed;
  pointer-events: none;
  z-index: 90;
  box-shadow: 0 12px 30px #0002;
  border-color: var(--ring);
}
</style>
