export const units: Record<string, Record<string, number>> = {
  length: {
    m: 1,
    km: 1000,
    cm: 0.01,
    mm: 0.001,
    µm: 1e-6,
    nm: 1e-9,
    in: 0.0254,
    ft: 0.3048,
    yd: 0.9144,
    mi: 1609.344,
  },
  area: {
    'm²': 1,
    'km²': 1e6,
    'cm²': 0.0001,
    'mm²': 1e-6,
    ha: 10000,
    'ft²': 0.09290304,
    acre: 4046.8564224,
  },
  volume: { L: 1, mL: 0.001, 'm³': 1000, 'cm³': 0.001, 'gal (US)': 3.785411784 },
  mass: { kg: 1, g: 0.001, mg: 1e-6, t: 1000, lb: 0.45359237, oz: 0.028349523125 },
  temperature: { '°C': 1, '°F': 5 / 9, K: 1 },
  time: { s: 1, min: 60, h: 3600, d: 86400, ms: 0.001, µs: 1e-6, ns: 1e-9 },
  speed: { 'm/s': 1, 'km/h': 1 / 3.6, mph: 0.44704, kn: 1852 / 3600 },
  acceleration: { 'm/s²': 1, g: 9.80665, 'ft/s²': 0.3048 },
  pressure: {
    Pa: 1,
    kPa: 1000,
    MPa: 1e6,
    bar: 1e5,
    atm: 101325,
    mmHg: 133.322387415,
    psi: 6894.757293,
  },
  force: { N: 1, kN: 1000, kgf: 9.80665, lbf: 4.448221615 },
  energy: {
    J: 1,
    kJ: 1000,
    Wh: 3600,
    kWh: 36e5,
    cal: 4.184,
    kcal: 4184,
    eV: 1.602176634e-19,
  },
  power: { W: 1, kW: 1000, MW: 1e6, hp: 745.699872 },
  angle: { '°': 1, rad: 180 / Math.PI, grad: 0.9, turn: 360 },
  frequency: { Hz: 1, kHz: 1e3, MHz: 1e6, GHz: 1e9, rpm: 1 / 60 },
  information: {
    bit: 1,
    B: 8,
    kB: 8000,
    MB: 8e6,
    GB: 8e9,
    TB: 8e12,
    KiB: 8192,
    MiB: 8 * 1024 ** 2,
    GiB: 8 * 1024 ** 3,
    TiB: 8 * 1024 ** 4,
  },
  bandwidth: {
    'bit/s': 1,
    'kbit/s': 1e3,
    'Mbit/s': 1e6,
    'Gbit/s': 1e9,
    'MB/s': 8e6,
    'MiB/s': 8388608,
  },
}
export function convert(value: string, category: string, from: string, to: string) {
  const n = Number(value.replace(',', '.'))
  const factor = units[category]
  const offset = (u: string) =>
    category === 'temperature' ? (u === '°F' ? 32 : u === 'K' ? 273.15 : 0) : 0
  const base = (n - offset(from)) * factor[from]
  const result = base / factor[to] + offset(to)

  if (
    !value.trim() ||
    !Number.isFinite(result) ||
    (category === 'temperature' && base < -273.150000001) ||
    (['mass', 'area', 'volume', 'information', 'bandwidth', 'frequency'].includes(
      category,
    ) &&
      base < 0)
  ) {
    return ''
  }

  return String(Number(result.toPrecision(13)))
}

export const alphabet = {
  uppercase: 'ABCDEFGHIJKLMNOPQRSTUVWXYZ',
  lowercase: 'abcdefghijklmnopqrstuvwxyz',
  digits: '0123456789',
  symbols: '!#$%&()*+,-./:;<=>?@[]^_{|}~',
}

function index(n: number) {
  const limit = 2 ** 32 - (2 ** 32 % n)
  let sample

  do {
    sample = crypto.getRandomValues(new Uint32Array(1))[0]
  } while (sample >= limit)

  return sample % n
}

export function password(size: number, selected: string[], exclude: string) {
  const sets = selected.map((chars) => [...chars].filter((c) => !exclude.includes(c)))

  if (
    !Number.isInteger(size) ||
    size < 4 ||
    size > 256 ||
    !sets.length ||
    sets.some((s) => !s.length)
  ) {
    throw Error()
  }

  const pick = (s: string[]) => s[index(s.length)]
  const pool = sets.flat()
  const chars = sets.map(pick)

  while (chars.length < size) {
    chars.push(pick(pool))
  }

  for (let i = chars.length - 1; i > 0; i--) {
    const j = index(i + 1)

    ;[chars[i], chars[j]] = [chars[j], chars[i]]
  }

  return chars.join('')
}

export function qrContent(type: string, v: Record<string, string>) {
  const escape = (s: string) => s.replace(/([\\;,:"])/g, '\\$1').replace(/\r?\n/g, '\\n')

  if (!v.main.trim()) {
    throw Error()
  }

  switch (type) {
    case 'wifi':
      return (
        'WIFI:T:' +
        v.security +
        ';S:' +
        escape(v.main) +
        ';P:' +
        (v.security === 'nopass' ? '' : escape(v.password)) +
        ';;'
      )
    case 'phone':
      return 'tel:' + v.main
    case 'email':
      return (
        'mailto:' +
        encodeURIComponent(v.main).replace('%40', '@') +
        '?subject=' +
        encodeURIComponent(v.subject) +
        '&body=' +
        encodeURIComponent(v.body)
      )
    case 'credential':
      return [
        'BEGIN:VCARD',
        'VERSION:3.0',
        'FN:' + escape(v.main),
        'N:' + escape(v.main) + ';;;;',
        'TEL:' + escape(v.phone),
        'EMAIL:' + escape(v.email),
        'END:VCARD',
      ].join('\r\n')
    case 'url':
      if (!['http:', 'https:'].includes(new URL(v.main).protocol)) {
        throw Error()
      }
  }

  return v.main
}
