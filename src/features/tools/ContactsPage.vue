<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { Copy } from '@lucide/vue'
import { run } from '@/ui/feedback'
import ToolPage from './ToolPage.vue'
import { useKit } from './kit'
import { useRecords } from './records'
import { newContact, fullName, type Contact } from './lifeModel'

const { l, copy, confirmRemove, locale } = useKit()
const route = useRoute()
const { rows, save, remove, ready } = useRecords<Contact>('contacts')
const search = ref('')
const contact = ref(newContact())
const fields = {
  name: 'first',
  surname: 'last',
  company: 'company',
  job: 'job',
  phone: 'phone',
  email: 'email',
  birthday: 'birthday',
  address: 'address',
  notes: 'notes',
}
const filtered = computed(() =>
  rows.value
    .filter((c) =>
      Object.values(c).join(' ').toLowerCase().includes(search.value.toLowerCase()),
    )
    .sort((a, b) => fullName(a).localeCompare(fullName(b), locale.value)),
)
const existing = computed(() => rows.value.some((c) => c.id === contact.value.id))

watch([ready, () => route.query.contact], () => {
  const found = rows.value.find((c) => c.id === route.query.contact) || rows.value[0]

  if (found) {
    contact.value = { ...found }
  }
})

function erase() {
  confirmRemove(async () => {
    await remove(contact.value.id)
    contact.value = newContact()
  })
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button @click="contact = newContact()">+ {{ l('contact') }}</button>
    </template>
    <div class="columns aside-grid" v-if="ready">
      <div class="stack">
        <input type="search" v-model="search" :placeholder="l('search')" />
        <button
          v-for="c in filtered"
          :key="c.id"
          :aria-pressed="c.id === contact.id"
          @click="contact = { ...c }"
        >
          {{ fullName(c) }}
        </button>
        <p class="hint" v-if="!filtered.length">{{ l('empty') }}</p>
      </div>
      <form class="panel" @submit.prevent="run(() => save(contact))">
        <h2 class="wrap">{{ fullName(contact) || l('new') }}</h2>
        <div class="fields">
          <div
            class="tool-field"
            v-for="(label, key) in fields"
            :key="key"
            :class="{ 'col-span-full': key === 'notes' }"
          >
            <label :for="'contact-' + key">{{ l(label) }}</label>
            <div class="flex items-center gap-2">
              <textarea
                v-if="key === 'notes'"
                :id="'contact-' + key"
                v-model="contact[key]"
              />
              <input
                v-else
                :id="'contact-' + key"
                class="flex-1"
                :aria-describedby="
                  key === 'phone' || key === 'email' ? 'hint-' + key : undefined
                "
                :type="key === 'birthday' ? 'date' : 'text'"
                v-model="contact[key]"
                :required="key === 'name'"
              />
              <button
                type="button"
                class="bare"
                v-if="contact[key]"
                @click="copy(contact[key])"
                :aria-label="l('copy') + ' · ' + l(label)"
              >
                <Copy class="size-4" />
              </button>
            </div>
            <small v-if="key === 'phone' || key === 'email'" :id="'hint-' + key">
              {{ l('phoneHint') }}
            </small>
          </div>
        </div>
        <div class="line">
          <button class="primary" :disabled="!contact.name.trim()">
            {{ l('save') }}
          </button>
          <button type="button" v-if="existing" class="bad" @click="erase">
            {{ l('remove') }}
          </button>
        </div>
      </form>
    </div>
  </ToolPage>
</template>
