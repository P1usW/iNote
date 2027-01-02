<script setup lang="ts">
import { computed, ref, watch, onBeforeUnmount, onMounted } from 'vue'
import { availableMonitors } from '@tauri-apps/api/window'
import { useRoute } from 'vue-router'
import AppSelect from '@/components/ui/select/AppSelect.vue'
import { report, run } from '@/ui/feedback'
import { ask } from '@/ui/pageActions'
import { active, session } from '../profiles/session'
import ToolPage from './ToolPage.vue'
import { useRecords } from './records'
import { draw } from './randomModel'
import {
  team,
  tournament,
  calculate,
  validSetup,
  revise,
  type Tournament,
  type Match,
} from './tournament'
import { words as w, saveQueue, auxiliary } from './newTools'
import TournamentBoard from './TournamentBoard.vue'
import { useKit } from './kit'
import { incomingTeams } from './teamTransfer'

const { l, confirmRemove } = useKit()
const { rows, save, remove, ready } = useRecords<Tournament>('tournaments')
const route = useRoute()
const item = ref<Tournament>()
const tab = ref(0)
const sections = computed(() =>
  w(
    'Участники|Формат|Матчи|Сетка|Результаты',
    'Entries|Format|Matches|Bracket|Results',
  ).split('|'),
)
const ties = computed(() => ({
  difference: w('Разница', 'Difference'),
  scored: w('Забитые', 'Scored'),
  direct: w('Личные встречи', 'Head-to-head'),
  seed: w('Посев', 'Seed'),
}))
const locked = computed(() => !!item.value && Object.keys(item.value.scores).length > 0)
const input = ref('')
const entries = computed(() =>
  input.value
    .split(/\r?\n/)
    .map((line) => line.split('\t'))
    .filter(([name]) => name.trim()),
)
const tooMany = computed(
  () => entries.value.length + (item.value?.teams.length ?? 0) > 256,
)
const monitor = ref(0)
const displays = ref<{ label: string; value: number }[]>([])
const live = ref(false)
const focus = ref<Match>()
const a = ref(0)
const b = ref(0)
const winner = ref('')
const draft = saveQueue<Tournament>(async (t) => {
  if (JSON.stringify(rows.value.find((row) => row.id === t.id)) !== JSON.stringify(t)) {
    await save(t)
  }
})
const valid = computed(() => item.value && validSetup(item.value))
const view = computed(() => (focus.value ? 5 : tab.value))

async function broadcast() {
  if (live.value && item.value && valid.value) {
    await auxiliary(
      'audience',
      {
        item: item.value,
        settings: session.value.settings,
        view: view.value,
        focus: focus.value?.id,
      },
      monitor.value,
    )
  }
}

async function stop() {
  if (live.value) {
    live.value = false
    await auxiliary('audience', null)
  }
}

onBeforeUnmount(() => stop().catch(report))

async function open(t?: Tournament) {
  await draft.flush()
  await stop()
  tab.value = 0
  focus.value = undefined
  input.value = ''
  item.value = t ? JSON.parse(JSON.stringify(t)) : undefined
}

function create() {
  const entry = tournament(l('tournaments') + ' ' + (rows.value.length + 1))
  const data = incomingTeams.value

  if (data?.profile === active.value && route.query.teams) {
    entry.teams = data.groups.map((members, i) =>
      team(l('team') + ' ' + (i + 1), members.join(', ')),
    )
    incomingTeams.value = undefined
  }

  return run(async () => {
    await save(entry)
    await open(entry)
  })
}

watch(ready, (value) => {
  if (value && incomingTeams.value && route.query.teams) {
    return create()
  }
})
watch(
  item,
  (t) => {
    if (t) {
      draft.queue(t)
    }
  },
  { deep: true },
)
watch([tab, focus, monitor], () => {
  if (tab.value >= 2) {
    return broadcast().catch(report)
  }
})
watch(tab, () => {
  focus.value = undefined
})
onMounted(() =>
  availableMonitors()
    .then((ms) => {
      displays.value = ms.map((m, i) => ({ label: m.name ?? String(i + 1), value: i }))
      monitor.value = ms.length > 1 ? 1 : 0
    })
    .catch(report),
)

function add(t: Tournament) {
  if (tooMany.value) {
    return
  }

  for (const [name, rating, ...members] of entries.value) {
    t.teams.push({
      ...team(name.trim(), members.join(', ')),
      rating: Number.isFinite(Number(rating)) ? Number(rating) : 0,
    })
  }

  input.value = ''
}

function up<T>(list: T[], i: number) {
  if (i > 0) {
    list.splice(i - 1, 0, list.splice(i, 1)[0])
  }
}

function select(m: Match) {
  focus.value = m
  a.value = m.score?.a ?? 0
  b.value = m.score?.b ?? 0
  winner.value = m.score?.winner ?? ''
}

function score(t: Tournament, m: Match, clear = false) {
  const result = revise(
    t,
    m.id,
    clear
      ? undefined
      : {
          a: a.value,
          b: b.value,
          winner: !m.group && a.value === b.value ? winner.value : undefined,
        },
  )

  async function apply() {
    await draft.flush()
    await save(result.updated)
    item.value = result.updated
    focus.value = live.value ? result.after.matches.find((x) => x.id === m.id) : undefined
  }

  if (m.score) {
    const games = result.lost.map(
      (x) =>
        x.a?.name +
        ' – ' +
        x.b?.name +
        (x.score ? ' (' + x.score.a + ':' + x.score.b + ')' : ''),
    )
    const previous = calculate(t).tables
    const changes = result.after.tables.flatMap((g, i) =>
      g.flatMap((r, j) =>
        r.team.id === previous[i][j].team.id
          ? []
          : [
              i +
                1 +
                '.' +
                (j + 1) +
                ' ' +
                previous[i][j].team.name +
                ' → ' +
                r.team.name,
            ],
      ),
    )

    ask({
      title: w('Пересчитать результаты?', 'Recalculate results?'),
      description: [
        ...changes,
        ...(games.length ? [w('Сбросятся матчи', 'Matches to reset'), ...games] : []),
      ].join(' · '),
      confirm: l('save'),
      submit: apply,
    })
  } else {
    return run(apply)
  }
}
</script>

<template>
  <ToolPage>
    <template #actions>
      <button v-if="item" @click="run(() => open())">
        ← {{ w('Все турниры', 'All tournaments') }}
      </button>
      <button v-else class="primary" :disabled="!ready" @click="create">
        + {{ w('Создать турнир', 'New tournament') }}
      </button>
    </template>
    <template v-if="!item">
      <div v-if="!rows.length" class="panel">
        <h2>
          {{
            w(
              'Соберите команды и проведите жеребьёвку',
              'Add teams and draw the fixtures',
            )
          }}
        </h2>
        <p class="hint">
          {{
            w(
              'Выберите круговой турнир, сетку на выбывание или групповой этап с плей-офф.',
              'Choose round robin, knockout or groups with a playoff.',
            )
          }}
        </p>
      </div>
      <div v-for="t in rows" :key="t.id" class="line">
        <button class="grow" @click="run(() => open(t))">
          {{ t.name }} · {{ t.teams.length }}
        </button>
        <button @click="confirmRemove(() => remove(t.id))">{{ l('remove') }}</button>
      </div>
    </template>
    <template v-else>
      <div class="line">
        <input
          v-model="item.name"
          class="grow"
          @blur="item.name = item.name.trim() || l('tournaments')"
        />
        <small>{{ item.teams.length }} {{ w('участников', 'entries') }}</small>
      </div>
      <nav class="line">
        <button
          v-for="(title, i) in sections"
          :key="i"
          :disabled="i >= 2 && (!valid || (i === 3 && item.format === 'league'))"
          :aria-pressed="tab === i"
          @click="tab = i"
        >
          {{ title }}
        </button>
      </nav>
      <div v-if="locked && tab < 2" class="line">
        <span class="grow">
          {{
            w(
              'Состав и правила зафиксированы после первого матча.',
              'Entries and rules are locked after the first match.',
            )
          }}
        </span>
        <button
          @click="
            confirmRemove(async () => {
              if (item) {
                item.scores = {}
                await stop()
              }
            })
          "
        >
          {{ w('Сбросить результаты', 'Reset scores') }}
        </button>
      </div>
      <fieldset v-if="tab === 0" class="stack" :disabled="locked">
        <div class="panel">
          <textarea
            v-model="input"
            rows="3"
            :placeholder="
              w(
                'По одному участнику в строке или столбцы из таблицы — название, рейтинг, состав',
                'One entry per line or paste columns — name, rating, roster',
              )
            "
          ></textarea>
          <p v-if="tooMany" class="bad" role="alert">
            {{
              w(
                'В турнир можно добавить до 256 участников.',
                'A tournament can have up to 256 entries.',
              )
            }}
          </p>
          <div class="line">
            <button
              class="primary"
              :disabled="!entries.length || tooMany"
              @click="add(item)"
            >
              + {{ w('Добавить', 'Add') }}
            </button>
            <button
              :disabled="!item.teams.length"
              @click="
                item.teams = draw(item.teams.length, item.teams.length).map(
                  (i) => item!.teams[i],
                )
              "
            >
              {{ w('Жеребьёвка', 'Shuffle') }}
            </button>
            <button @click="item.teams.sort((x, y) => y.rating - x.rating)">
              {{ w('Посев по рейтингу', 'Seed by rating') }}
            </button>
          </div>
        </div>
        <div v-for="(p, i) in item.teams" :key="p.id" class="line">
          <b>{{ i + 1 }}</b>
          <input v-model="p.name" class="grow" :placeholder="w('Название', 'Name')" />
          <input
            v-model.number="p.rating"
            type="number"
            class="w-24"
            :title="w('Рейтинг', 'Rating')"
          />
          <input v-model="p.members" class="grow" :placeholder="w('Состав', 'Roster')" />
          <button :disabled="!i" @click="up(item.teams, i)">↑</button>
          <button @click="item.teams.splice(i, 1)">×</button>
        </div>
      </fieldset>
      <fieldset v-else-if="tab === 1" class="panel" :disabled="locked">
        <div class="line">
          <button
            v-for="(x, k) in ['league', 'cup', 'groups'] as const"
            :key="x"
            :aria-pressed="item.format === x"
            @click="item.format = x"
          >
            {{
              w(
                'Круговая|На выбывание|Группы и плей-офф',
                'Round robin|Knockout|Groups and playoff',
              ).split('|')[k]
            }}
          </button>
        </div>
        <div v-if="item.format === 'groups'" class="fields">
          <label v-for="(k, i) in ['groups', 'qualify', 'extra'] as const" :key="k">
            {{
              w(
                'Групп|Выходят из каждой|Дополнительных мест',
                'Groups|Qualify per group|Extra places',
              ).split('|')[i]
            }}
            <input type="number" v-model.number="item[k]" min="0" />
          </label>
        </div>
        <div class="fields">
          <label v-for="(k, i) in ['win', 'draw', 'loss'] as const" :key="k">
            {{ w('Победа|Ничья|Поражение', 'Win|Draw|Loss').split('|')[i] }}
            <input type="number" v-model.number="item[k]" />
          </label>
        </div>
        <h3>{{ w('При равенстве очков', 'Tie breakers') }}</h3>
        <div class="line">
          <button
            v-for="(key, i) in item.ties"
            :key="key"
            :disabled="!i"
            @click="up(item.ties, i)"
          >
            {{ i + 1 }}. {{ ties[key] }} ↑
          </button>
        </div>
        <p v-if="!valid" class="bad">
          {{
            w(
              'Добавьте от 2 до 256 участников. В каждой группе нужно хотя бы одно место сверх проходных. Дополнительных мест не больше числа групп.',
              'Add 2–256 entries. Each group needs at least one non-qualifier. Extra places cannot exceed group count.',
            )
          }}
        </p>
      </fieldset>
      <template v-else-if="valid">
        <div class="line">
          <AppSelect v-model="monitor" :options="displays" />
          <button
            @click="
              live
                ? stop().catch(report)
                : run(async () => {
                    live = true
                    await broadcast()
                  })
            "
          >
            {{
              live
                ? w('Завершить показ', 'Stop display')
                : w('Экран зрителей', 'Audience display')
            }}
          </button>
        </div>
        <div v-if="focus" class="panel sticky top-2 z-10">
          <div class="line">
            <strong>{{ focus.a?.name }}</strong>
            <input type="number" v-model.number="a" min="0" class="w-20" />
            —
            <input type="number" v-model.number="b" min="0" class="w-20" />
            <strong>{{ focus.b?.name }}</strong>
            <AppSelect
              v-if="!focus.group && a === b"
              v-model="winner"
              :placeholder="w('Победитель', 'Winner')"
              :options="[focus.a!, focus.b!].map((x) => ({ value: x.id, label: x.name }))"
            />
            <button
              class="primary"
              :disabled="
                ![a, b].every((n) => Number.isSafeInteger(n) && n >= 0) ||
                (!focus.group && a === b && !winner)
              "
              @click="score(item, focus)"
            >
              {{ l('save') }}
            </button>
            <button v-if="focus.score" @click="score(item, focus, true)">
              {{ l('remove') }}
            </button>
            <button @click="focus = undefined">×</button>
          </div>
        </div>
        <TournamentBoard :item="item" :view="tab" @select="select" />
      </template>
    </template>
  </ToolPage>
</template>
