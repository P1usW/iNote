function indexOfRandom(size: number) {
  if (!Number.isSafeInteger(size) || size < 1 || size > 4294967296) {
    throw RangeError()
  }

  const limit = Math.floor(4294967296 / size) * size
  const buffer = new Uint32Array(1)

  do {
    crypto.getRandomValues(buffer)
  } while (buffer[0] >= limit)

  return buffer[0] % size
}

// A sparse Fisher-Yates shuffle also works for a large numeric range.
export function draw(size: number, count: number, repeat = false) {
  if (!Number.isSafeInteger(count) || count <= 0 || (!repeat && count > size)) {
    throw RangeError()
  }

  const map = new Map<number, number>()

  return Array.from({ length: count }, (_, i) => {
    const remaining = repeat ? size : size - i
    const index = indexOfRandom(remaining)
    const value = map.get(index) ?? index

    if (!repeat) {
      map.set(index, map.get(remaining - 1) ?? remaining - 1)
    }

    return value
  })
}

export function splitTeams(names: string[], value: number, bySize: boolean) {
  if (!Number.isInteger(value) || value <= 0 || (!bySize && value > names.length)) {
    throw RangeError()
  }

  const amount = bySize ? Math.ceil(names.length / value) : value
  const teams = Array.from({ length: amount }, () => [] as string[])

  draw(names.length, names.length).forEach((index, i) => {
    teams[bySize ? Math.floor(i / value) : i % amount].push(names[index])
  })

  return teams
}

export function participants(text: string) {
  const names = text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
  const unique = new Set<string>()
  const duplicates = new Set<string>()

  for (const name of names) {
    if (unique.has(name)) {
      duplicates.add(name)
    }

    unique.add(name)
  }

  return { names, unique: [...unique], duplicates: [...duplicates] }
}
