export function counter() {
  return { started: null as number | null, elapsed: 0 }
}

export function elapsed(c: ReturnType<typeof counter>, now: number) {
  return c.elapsed + (c.started === null ? 0 : Math.max(0, now - c.started))
}

export function displayTime(ms: number, fine = false) {
  const n = Math.max(0, fine ? Math.floor(ms / 1000) : Math.ceil(ms / 1000))
  const pad = (i: number) => String(i).padStart(2, '0')

  return (
    [Math.floor(n / 3600), Math.floor(n / 60) % 60, n % 60].map(pad).join(':') +
    (fine ? '.' + pad(Math.floor(ms / 10) % 100) : '')
  )
}
