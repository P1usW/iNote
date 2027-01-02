export type Team = { id: string; name: string; members: string; rating: number }
export type Tie = 'difference' | 'scored' | 'direct' | 'seed'
export type Score = { a: number; b: number; winner?: string }
export type Tournament = {
  id: string
  name: string
  teams: Team[]
  format: 'cup' | 'league' | 'groups'
  groups: number
  qualify: number
  extra: number
  win: number
  draw: number
  loss: number
  ties: Tie[]
  scores: Record<string, Score>
}
export type Match = {
  id: string
  a?: Team
  b?: Team
  round: number
  group: number
  score?: Score
  winner?: Team
  bye: boolean
}
export function team(name: string, members = ''): Team {
  return { id: crypto.randomUUID(), name, members, rating: 0 }
}

export function tournament(name: string): Tournament {
  return {
    id: crypto.randomUUID(),
    name,
    teams: [],
    format: 'cup',
    groups: 2,
    qualify: 1,
    extra: 0,
    win: 3,
    draw: 1,
    loss: 0,
    ties: ['difference', 'scored', 'direct', 'seed'],
    scores: {},
  }
}

export function validSetup(t: Tournament) {
  const n = t.teams.length

  return (
    n >= 2 &&
    n <= 256 &&
    t.teams.every((p) => p.name.trim() && Number.isFinite(p.rating)) &&
    [t.win, t.draw, t.loss].every(Number.isSafeInteger) &&
    (t.format !== 'groups' ||
      ([t.groups, t.qualify, t.extra].every(Number.isInteger) &&
        t.groups >= 2 &&
        t.qualify >= 1 &&
        t.groups * (t.qualify + 1) <= n &&
        t.extra >= 0 &&
        t.extra <= t.groups))
  )
}

function fixture(
  t: Tournament,
  group: number,
  round: number,
  a?: Team,
  b?: Team,
  bye = false,
): Match {
  const id = group + '_' + round + '_' + (a?.id ?? '') + '_' + (b?.id ?? '')
  const score = a && b ? t.scores[id] : undefined
  const winner = bye
    ? (a ?? b)
    : score
      ? score.a === score.b
        ? [a, b].find((p) => p?.id === score.winner)
        : score.a > score.b
          ? a
          : b
      : undefined

  return { id, a, b, round, group, score, winner, bye }
}

function league(t: Tournament, group: number, teams: Team[]) {
  const ring: (Team | undefined)[] = [...teams]

  if (ring.length % 2) {
    ring.push(undefined)
  }

  const games: Match[] = []

  for (let round = 1; round < ring.length; round++) {
    for (let i = 0; i < ring.length / 2; i++) {
      const a = ring[i]
      const b = ring[ring.length - 1 - i]

      if (a && b) {
        games.push(fixture(t, group, round, a, b))
      }
    }

    ring.splice(1, 0, ring.pop())
  }

  return games
}

function stats(team: Team) {
  return {
    team,
    played: 0,
    wins: 0,
    draws: 0,
    losses: 0,
    points: 0,
    difference: 0,
    scored: 0,
    direct: 0,
    stage: 0,
  }
}

type Row = ReturnType<typeof stats>

function record(r: Row, a: number, b: number, t: Tournament, winner?: Team) {
  r.played++
  r.difference += a - b
  r.scored += a

  if (winner ? winner.id === r.team.id : a > b) {
    r.wins++
    r.points += t.win
  } else if (a === b && !winner) {
    r.draws++
    r.points += t.draw
  } else {
    r.losses++
    r.points += t.loss
  }
}

export function calculate(t: Tournament) {
  const seed = new Map(t.teams.map((x, i) => [x.id, i]))

  function compare(a: Row, b: Row, across = false) {
    if (a.points !== b.points) {
      return b.points - a.points
    }

    for (const key of t.ties) {
      if (across && key === 'direct') {
        continue
      }

      const d =
        key === 'seed' ? seed.get(a.team.id)! - seed.get(b.team.id)! : b[key] - a[key]

      if (d) {
        return d
      }
    }

    return seed.get(a.team.id)! - seed.get(b.team.id)!
  }

  const count = t.format === 'cup' ? 0 : t.format === 'league' ? 1 : t.groups
  const pools = Array.from({ length: count }, () => [] as Team[])

  if (count) {
    t.teams.forEach((team, i) => {
      const pos = i % count

      pools[Math.floor(i / count) % 2 ? count - 1 - pos : pos].push(team)
    })
  }

  const matches: Match[] = []
  const rows = new Map(t.teams.map((p) => [p.id, stats(p)]))

  function apply(m: Match) {
    matches.push(m)

    if (m.a && m.b && m.score) {
      record(rows.get(m.a.id)!, m.score.a, m.score.b, t, m.group ? undefined : m.winner)
      record(rows.get(m.b.id)!, m.score.b, m.score.a, t, m.group ? undefined : m.winner)
    }
  }

  const tables = pools.map((teams, i) => {
    const games = league(t, i + 1, teams)

    games.forEach(apply)

    for (const { a, b, score } of games) {
      if (!a || !b || !score) {
        continue
      }

      const left = rows.get(a.id)!
      const right = rows.get(b.id)!

      if (left.points === right.points) {
        left.direct += score.a === score.b ? t.draw : score.a > score.b ? t.win : t.loss
        right.direct += score.a === score.b ? t.draw : score.b > score.a ? t.win : t.loss
      }
    }

    return teams
      .map((x) => rows.get(x.id)!)
      .sort((a, b) => compare(a, b))
      .map((r) => ({ ...r }))
  })
  const finished = matches.every((m) => m.score)
  const qualified: Team[] = []

  if (t.format === 'cup') {
    qualified.push(...t.teams)
  }

  if (t.format === 'groups') {
    for (let rank = 0; rank <= t.qualify; rank++) {
      const list = tables.map((g) => g[rank]).sort((a, b) => compare(a, b, true))

      qualified.push(
        ...list.slice(0, rank === t.qualify ? t.extra : count).map((r) => r.team),
      )
    }
  }

  if (finished && qualified.length >= 2) {
    let order = [1, 2]

    while (order.length < qualified.length) {
      const sum = order.length * 2 + 1

      order = order.flatMap((x) => [x, sum - x])
    }

    let slots: (Team | undefined)[] = order.map((i) => qualified[i - 1])

    for (let round = 1; slots.length > 1; round++) {
      const next: (Team | undefined)[] = []

      for (let i = 0; i < slots.length; i += 2) {
        const a = slots[i]
        const b = slots[i + 1]
        const game = fixture(t, 0, round, a, b, round === 1 && (!a || !b))

        for (const entry of [a, b]) {
          if (entry) {
            rows.get(entry.id)!.stage = round
          }
        }

        if (game.winner) {
          rows.get(game.winner.id)!.stage = round + 1
        }

        apply(game)
        next.push(game.winner)
      }

      slots = next
    }
  }

  const ranking = [...rows.values()].sort(
    (a, b) => b.stage - a.stage || compare(a, b, count > 1),
  )

  return { matches, tables, ranking, qualified, finished }
}

export function revise(t: Tournament, id: string, result?: Score) {
  const before = calculate(t)
  const scores = { ...t.scores }

  if (result) {
    scores[id] = result
  } else {
    delete scores[id]
  }

  const after = calculate({ ...t, scores })
  const valid = new Set(after.matches.map((m) => m.id))
  const lost = before.matches.filter((m) => m.a && m.b && !valid.has(m.id))

  for (const m of lost) {
    delete scores[m.id]
  }

  return { lost, after, updated: { ...t, scores } }
}
