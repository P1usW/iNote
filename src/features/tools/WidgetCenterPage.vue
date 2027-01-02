<script setup lang="ts">
import { computed, ref } from 'vue'
import { emitTo } from '@tauri-apps/api/event'
import { report } from '@/ui/feedback'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import {
  appearances,
  cityList,
  hidden,
  dismissed,
  positions,
  row,
  modes,
  title,
  toggleVisibility,
  enabled,
  loaded,
  type Mode,
} from './widgets'
import { words as w } from './newTools'
import WidgetCard from './WidgetCard.vue'
import ToolPage from './ToolPage.vue'

const id = ref<Mode>('countdown')
const style = computed(() => appearances[id.value])
const desktop = computed(() =>
  enabled(id.value, true) ? (style.value.always ? 2 : 1) : 0,
)

async function change(v: number) {
  const m = id.value

  if (!!v !== enabled(m, true)) {
    await toggleVisibility(m, true)
  }

  appearances[m].always = v === 2
  dismissed.value = dismissed.value.filter((key) => key !== m)
}

function reset() {
  delete positions.value[id.value]

  return emitTo('desktop-widget-' + id.value, 'reset-widget').catch(report)
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button @click="hidden = !hidden">
        {{ hidden ? w('Показать все', 'Show all') : w('Скрыть все', 'Hide all') }}
      </button>
      <button v-if="dismissed.length" @click="dismissed = []">
        {{ w('Вернуть скрытые', 'Restore hidden') }}
      </button>
    </template>
    <div v-if="loaded" class="columns aside-grid">
      <nav class="stack">
        <button v-for="m in modes" :key="m" :aria-pressed="m === id" @click="id = m">
          {{ title(m) }}
        </button>
      </nav>
      <section class="panel">
        <div class="preview"><WidgetCard inert :row="row(id)" /></div>
        <div class="fields">
          <label>
            <input
              type="checkbox"
              :checked="enabled(id)"
              @change="toggleVisibility(id, false).catch(report)"
            />
            {{ w('Внутри iNote', 'Inside iNote') }}
          </label>
          <label>
            {{ w('На рабочем столе', 'Desktop') }}
            <AppSelect
              :model-value="desktop"
              :options="
                w('Выключен|При сворачивании|Всегда', 'Off|When minimized|Always')
                  .split('|')
                  .map((label, value) => ({ label, value }))
              "
              @change="(v) => change(v).catch(report)"
            />
          </label>
        </div>
        <label v-if="id === 'worldClock'">
          {{ w('Города из мировых часов', 'World clock cities') }}
          <AppSelect
            multiple
            v-model="style.zones"
            :options="cityList"
            :placeholder="w('Все города', 'All cities')"
          />
        </label>
        <div class="line">
          <label>
            <input v-model="style.compact" type="checkbox" />
            {{ w('Компактный', 'Compact') }}
          </label>
          <label>
            <input v-model="style.top" type="checkbox" />
            {{ w('Поверх окон', 'Always on top') }}
          </label>
          <label>
            <input v-model="style.locked" type="checkbox" />
            {{ w('Закрепить позицию', 'Lock position') }}
          </label>
        </div>
        <div class="fields">
          <label>
            {{ w('Ширина', 'Width') }} · {{ style.width }} px
            <input type="range" min="240" max="600" v-model.number="style.width" />
          </label>
          <label>
            {{ w('Непрозрачность', 'Opacity') }} · {{ style.opacity }}%
            <input type="range" min="25" max="100" v-model.number="style.opacity" />
          </label>
        </div>
        <div class="line">
          <label>
            {{ w('Фон', 'Background') }}
            <input type="color" v-model="style.bg" />
          </label>
          <label>
            {{ w('Текст', 'Text') }}
            <input type="color" v-model="style.fg" />
          </label>
          <button @click="style.bg = style.fg = ''">
            {{ w('Цвета темы', 'Theme colors') }}
          </button>
          <button @click="reset">{{ w('Сбросить положение', 'Reset position') }}</button>
        </div>
        <small>
          {{
            w(
              'Перетащите заголовок панели или используйте стрелки и Home. Скрытие не останавливает занятие.',
              'Drag the title or use arrow keys and Home. Hiding a panel keeps the session running.',
            )
          }}
        </small>
      </section>
    </div>
  </ToolPage>
</template>

<style scoped>
.preview {
  display: grid;
  place-items: center;
  min-height: 180px;
  padding: 20px;
  background: radial-gradient(var(--border) 1px, transparent 1px) 0 0/14px 14px
    var(--muted);
  border-radius: 12px;
  overflow: auto;
}
</style>
