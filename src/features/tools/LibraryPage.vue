<script setup lang="ts">
import { computed, ref } from 'vue'
import { words as w } from '@/i18n'
import { report, run } from '@/ui/feedback'
import { useKit } from './kit'
import { useRecords } from './records'
import { newWork, percent, libraryUnits, statuses, type Work } from './activityModel'
import ToolPage from './ToolPage.vue'
import { imageData } from '../editors/studio/media'

const { confirmRemove } = useKit()
const { rows, save, remove } = useRecords<Work>('library_items')
const draft = ref<Work>()
const query = ref('')
const kind = ref('')
const status = ref('')
const tiles = ref(true)
const sort = ref<'name' | 'year' | 'rating'>('name')
const view = computed(() =>
  rows.value
    .filter(
      (i) =>
        (!kind.value || i.kind === kind.value) &&
        (!status.value || i.status === status.value) &&
        [i.name, i.genre, i.creator]
          .join(' ')
          .toLowerCase()
          .includes(query.value.toLowerCase()),
    )
    .sort((a, b) =>
      sort.value === 'name'
        ? a.name.localeCompare(b.name)
        : Number(b[sort.value]) - Number(a[sort.value]),
    ),
)

async function cover(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  const target = draft.value

  if (file && target) {
    try {
      target.cover = await imageData(file, 460, true)
    } catch (e) {
      report(e)
    }
  }
}

function submit() {
  const item = draft.value!

  return run(async () => {
    await save({
      ...item,
      name: item.name.trim(),
      total: item.kind === 'game' ? 100 : item.total,
    })
    draft.value = undefined
  })
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button class="primary" @click="draft = newWork()">+ {{ w.add }}</button>
    </template>
    <form v-if="draft" class="panel" @submit.prevent="submit">
      <div class="columns">
        <div class="stack">
          <label>
            {{ w.name }}
            <input v-model="draft.name" required />
          </label>
          <div class="fields">
            <label>
              {{ w.kind }}
              <select v-model="draft.kind">
                <option v-for="(_, k) in libraryUnits" :key="k" :value="k">
                  {{ w[k] }}
                </option>
              </select>
            </label>
            <label>
              {{ w.status }}
              <select v-model="draft.status">
                <option v-for="s in statuses" :key="s" :value="s">{{ w[s] }}</option>
              </select>
            </label>
          </div>
          <label>
            {{ w.creator }}
            <input v-model="draft.creator" />
          </label>
          <div class="fields">
            <label>
              {{ w.genre }}
              <input v-model="draft.genre" />
            </label>
            <label>
              {{ w.year }}
              <input v-model="draft.year" inputmode="numeric" pattern="[0-9]{1,4}" />
            </label>
          </div>
          <label>
            {{ w.cover }}
            <input type="file" accept="image/png,image/jpeg,image/webp" @change="cover" />
          </label>
          <div v-if="draft.cover" class="line">
            <img :src="draft.cover" width="82" alt="" />
            <button type="button" @click="draft.cover = ''">{{ w.remove }}</button>
          </div>
        </div>
        <div class="stack">
          <div class="fields">
            <label v-if="draft.kind === 'series'">
              {{ w.season }}
              <input v-model.number="draft.season" type="number" min="1" required />
            </label>
            <label>
              {{ w[libraryUnits[draft.kind]] }}
              <input
                v-model.number="draft.progress"
                type="number"
                min="0"
                :max="draft.kind === 'game' ? 100 : draft.total || undefined"
                required
              />
            </label>
            <label v-if="draft.kind !== 'game'">
              {{ w.total }}
              <input v-model.number="draft.total" type="number" min="0" required />
            </label>
            <label>
              {{ w.rating }}
              <select v-model="draft.rating">
                <option :value="0">—</option>
                <option v-for="i in 10" :key="i" :value="i">{{ i }} / 10</option>
              </select>
            </label>
          </div>
          <div class="fields">
            <label>
              {{ w.from }}
              <input v-model="draft.from" type="date" />
            </label>
            <label>
              {{ w.to }}
              <input v-model="draft.to" type="date" :min="draft.from" />
            </label>
          </div>
          <label>
            {{ w.details }}
            <textarea v-model="draft.details" />
          </label>
          <label>
            {{ w.review }}
            <textarea v-model="draft.review" />
          </label>
        </div>
      </div>
      <div class="line">
        <button class="primary" :disabled="!draft.name.trim()">{{ w.save }}</button>
        <button type="button" @click="draft = undefined">{{ w.cancel }}</button>
        <button
          v-if="rows.some((i) => i.id === draft?.id)"
          type="button"
          @click="
            confirmRemove(async () => {
              await remove(draft!.id)
              draft = undefined
            })
          "
        >
          {{ w.remove }}
        </button>
      </div>
    </form>
    <template v-else>
      <div class="line">
        <input v-model="query" type="search" class="grow" :placeholder="w.search" />
        <select v-model="kind">
          <option value="">{{ w.kind }} · {{ w.all }}</option>
          <option v-for="(_, k) in libraryUnits" :key="k" :value="k">{{ w[k] }}</option>
        </select>
        <select v-model="status">
          <option value="">{{ w.status }} · {{ w.all }}</option>
          <option v-for="s in statuses" :key="s" :value="s">{{ w[s] }}</option>
        </select>
        <select v-model="sort" :aria-label="w.sort">
          <option value="name">{{ w.name }}</option>
          <option value="year">{{ w.year }}</option>
          <option value="rating">{{ w.rating }}</option>
        </select>
        <button @click="tiles = !tiles">{{ tiles ? w.list : w.tiles }}</button>
      </div>
      <div class="line">
        <small>
          {{ w.finished }} · {{ rows.filter((i) => i.status === 'finished').length }} /
          {{ rows.length }}
        </small>
        <small v-for="(_, k) in libraryUnits" :key="k">
          {{ w[k] }} ·
          {{ rows.filter((i) => i.kind === k && i.status === 'finished').length }}
        </small>
      </div>
      <p v-if="!view.length" class="hint">{{ w.empty }}</p>
      <div v-if="!tiles" class="library-table panel">
        <table>
          <thead>
            <tr>
              <th>{{ w.name }}</th>
              <th>{{ w.creator }}</th>
              <th>{{ w.kind }}</th>
              <th>{{ w.status }}</th>
              <th>{{ w.progress }}</th>
              <th>{{ w.rating }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="i in view" :key="i.id" @click="draft = { ...i }">
              <td>
                <button class="bare" @click="draft = { ...i }">{{ i.name }}</button>
              </td>
              <td>{{ i.creator }}</td>
              <td>{{ w[i.kind] }}</td>
              <td>{{ w[i.status] }}</td>
              <td>{{ percent(i) }}%</td>
              <td>{{ i.rating || '—' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <div v-else class="shelf">
        <button
          v-for="i in view"
          :key="i.id"
          class="bare panel work"
          @click="draft = { ...i }"
        >
          <div class="art">
            <img v-if="i.cover" loading="lazy" :src="i.cover" alt="" />
            <span v-else>{{ i.name.slice(0, 1) }}</span>
          </div>
          <div class="grow">
            <strong>{{ i.name }}</strong>
            <p>
              <small>
                {{ [i.creator, i.year, i.genre].filter(Boolean).join(' · ') }}
              </small>
            </p>
          </div>
          <span>{{ w[i.kind] }} · {{ w[i.status] }}</span>
          <small v-if="i.rating">★ {{ i.rating }} / 10</small>
          <div class="line">
            <progress :value="percent(i)" max="100" />
            {{ percent(i) }}%
          </div>
        </button>
      </div>
    </template>
  </ToolPage>
</template>

<style scoped>
.library-table {
  overflow: auto;
}
.library-table table {
  text-align: left;
  font-size: 13px;
  width: 100%;
}
.library-table :is(th, td) {
  padding: 9px;
  border-bottom: 1px solid var(--border);
}
.library-table tbody tr {
  cursor: pointer;
}
.library-table tbody tr:hover {
  background: var(--muted);
}
.shelf {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(204px, 100%), 1fr));
  gap: 15px;
}
.work {
  text-align: left;
  font-size: 13px;
  overflow-wrap: anywhere;
}
.work:hover {
  border-color: var(--ring);
}
.work strong {
  font-size: 16px;
}
.art {
  aspect-ratio: 4/5;
  width: 100%;
  display: grid;
  place-items: center;
  overflow: hidden;
  border-radius: 9px;
  font-size: 64px;
  color: white;
  background: linear-gradient(130deg, #336e6b, #122737);
}
.art img {
  height: 100%;
  width: 100%;
  object-fit: cover;
}
progress {
  accent-color: #478d79;
  width: 110px;
  height: 7px;
}
</style>
