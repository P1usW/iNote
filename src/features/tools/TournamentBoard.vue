<script setup lang="ts">
import { computed } from 'vue'
import { calculate, type Tournament, type Match } from './tournament'
import { words as w } from './newTools'

const props = defineProps<{ item: Tournament; view: number; focus?: string }>()

defineEmits<{ select: [match: Match] }>()
const data = computed(() => calculate(props.item))
const games = computed(() =>
  data.value.matches.filter((m) =>
    props.view === 5 ? m.id === props.focus : props.view !== 3 || !m.group,
  ),
)
const rounds = computed(() =>
  [...new Set(games.value.map((m) => m.group + '·' + m.round))].map((k) =>
    games.value.filter((m) => m.group + '·' + m.round === k),
  ),
)
</script>

<template>
  <div v-if="view === 4" class="standings">
    <section
      v-for="(table, i) in [
        ...(item.format === 'groups' ? data.tables : []),
        data.ranking,
      ]"
      :key="i"
    >
      <h3>
        {{
          item.format === 'groups' && i < data.tables.length
            ? w('Группа', 'Group') + ' ' + (i + 1)
            : w('Общий рейтинг', 'Ranking')
        }}
      </h3>
      <table>
        <thead>
          <tr>
            <th>#</th>
            <th>{{ w('Участник', 'Entry') }}</th>
            <th v-for="x in w('И В Н П РМ О', 'P W D L GD Pts').split(' ')" :key="x">
              {{ x }}
            </th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="(r, j) in table"
            :key="r.team.id"
            :class="{
              through:
                item.format === 'groups' &&
                i < data.tables.length &&
                data.qualified.some((x) => x.id === r.team.id),
            }"
          >
            <td>{{ j + 1 }}</td>
            <td>{{ r.team.name }}</td>
            <td>{{ r.played }}</td>
            <td>{{ r.wins }}</td>
            <td>{{ r.draws }}</td>
            <td>{{ r.losses }}</td>
            <td>{{ r.difference }}</td>
            <td>
              <strong>{{ r.points }}</strong>
            </td>
          </tr>
        </tbody>
      </table>
    </section>
  </div>
  <div v-else :class="['fixtures', { bracket: view === 3, spot: view === 5 }]">
    <p v-if="!games.length">
      {{
        w(
          'Сетка появится после завершения группового этапа.',
          'Finish the group stage to see the bracket.',
        )
      }}
    </p>
    <section v-for="(list, i) in rounds" :key="i">
      <h3>
        {{ list[0].group ? w('Группа ', 'Group ') + list[0].group : 'Play-off' }} ·
        {{ w('Тур', 'Round') }} {{ list[0].round }}
      </h3>
      <div v-for="(m, j) in list" :key="j" class="cell">
        <button :disabled="!m.a || !m.b" class="bare duel" @click="$emit('select', m)">
          <span
            v-for="side in ['a', 'b'] as const"
            :key="side"
            :class="{ through: m.winner && m[side]?.id === m.winner.id }"
          >
            {{ m[side]?.name ?? (m.bye ? w('Пропуск', 'Bye') : '…') }}
            <b>{{ m.score?.[side] ?? '–' }}</b>
          </span>
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.fixtures,
.standings {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 235px), 1fr));
  gap: 18px;
}
.standings {
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 400px), 1fr));
}
.bracket {
  display: flex;
  overflow: auto;
  padding-bottom: 12px;
}
section {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
  overflow: auto;
}
.bracket section {
  flex: 1 0 230px;
}
.cell {
  flex: 1;
  display: grid;
  align-items: center;
}
.duel {
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--card);
  overflow: hidden;
  width: 100%;
  text-align: left;
}
.duel:enabled:hover {
  border-color: var(--primary);
}
.duel span {
  display: flex;
  justify-content: space-between;
  padding: 9px 14px;
  gap: 8px;
  overflow-wrap: anywhere;
}
.duel span + span,
td {
  border-top: 1px solid var(--border);
}
.through {
  background: color-mix(in srgb, #22b484 16%, var(--card));
  font-weight: 600;
}
h3 {
  font-weight: 600;
}
th,
td {
  text-align: center;
  padding: 8px 4px;
}
td:nth-child(2) {
  text-align: left;
  overflow-wrap: anywhere;
}
.spot {
  font-size: clamp(22px, 4vw, 85px);
}
</style>
