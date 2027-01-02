import { fromAbsolute, parseDate, toZoned } from '@internationalized/date'

export interface City {
  zone: string
  from: number
  to: number
  today: boolean
}
export interface WorldPrefs {
  id: string
  base: string
  cities: City[]
}
export const city = (zone: string): City => ({ zone, from: 540, to: 1080, today: false })

const names: Record<string, string> = {
  UTC: 'UTC',
  Novosibirsk: 'Новосибирск',
  Moscow: 'Москва',
  Tomsk: 'Томск',
  Krasnoyarsk: 'Красноярск',
  Yekaterinburg: 'Екатеринбург',
  Irkutsk: 'Иркутск',
  Vladivostok: 'Владивосток',
  Samara: 'Самара',
  Kaliningrad: 'Калининград',
  Omsk: 'Омск',
  Kamchatka: 'Камчатка',
  Barnaul: 'Барнаул',
  Yakutsk: 'Якутск',
  Sakhalin: 'Сахалин',
  Magadan: 'Магадан',
  Kemerovo: 'Кемерово',
  Novokuznetsk: 'Новокузнецк',
  Tashkent: 'Ташкент',
  Almaty: 'Алматы',
  Bishkek: 'Бишкек',
  Tbilisi: 'Тбилиси',
  Yerevan: 'Ереван',
  Baku: 'Баку',
  Minsk: 'Минск',
  Kiev: 'Киев',
  Kyiv: 'Киев',
  Berlin: 'Берлин',
  Tokyo: 'Токио',
  London: 'Лондон',
  New_York: 'Нью-Йорк',
  Los_Angeles: 'Лос-Анджелес',
  Chicago: 'Чикаго',
  Denver: 'Денвер',
  Toronto: 'Торонто',
  Paris: 'Париж',
  Rome: 'Рим',
  Madrid: 'Мадрид',
  Warsaw: 'Варшава',
  Prague: 'Прага',
  Dubai: 'Дубай',
  Istanbul: 'Стамбул',
  Shanghai: 'Шанхай',
  Hong_Kong: 'Гонконг',
  Seoul: 'Сеул',
  Singapore: 'Сингапур',
  Sydney: 'Сидней',
  Calcutta: 'Калькутта',
  Kolkata: 'Калькутта',
  Bangkok: 'Бангкок',
  Helsinki: 'Хельсинки',
  Lisbon: 'Лиссабон',
  Vienna: 'Вена',
  Amsterdam: 'Амстердам',
  Riga: 'Рига',
  Vilnius: 'Вильнюс',
  Tallinn: 'Таллин',
  Sao_Paulo: 'Сан-Паулу',
  Vancouver: 'Ванкувер',
  Auckland: 'Окленд',
}

export function cityName(zone: string, locale: string) {
  const key = zone.split('/').at(-1)!

  return (locale === 'ru' && names[key]) || key.replaceAll('_', ' ')
}

export function validZone(zone: string) {
  try {
    new Intl.DateTimeFormat('en', { timeZone: zone })

    return true
  } catch {
    return false
  }
}

export function hhmm(n: number) {
  return [Math.floor(n / 60), n % 60].map((k) => String(k).padStart(2, '0')).join(':')
}

export function localInfo(zone: string, base: string, ms: number) {
  const local = fromAbsolute(ms, zone)
  const ref = fromAbsolute(ms, base)
  const day = (d: typeof ref) => Date.UTC(d.year, d.month - 1, d.day)
  const delta = (local.offset - ref.offset) / 60000

  return {
    time: hhmm(local.hour * 60 + local.minute),
    date: local.toString().slice(0, 10),
    day: (day(local) - day(ref)) / 86400000,
    offset: (delta < 0 ? '−' : '+') + hhmm(Math.abs(delta)),
  }
}

export function working(city: City, ms: number) {
  const z = fromAbsolute(ms, city.zone)
  const minutes = z.hour * 60 + z.minute

  return city.from < city.to
    ? minutes >= city.from && minutes < city.to
    : minutes >= city.from || minutes < city.to
}

export function schedule(date: string, base: string, cities: City[]) {
  const day = parseDate(date)
  const start = +toZoned(day, base).toDate()
  const end = +toZoned(day.add({ days: 1 }), base).toDate()

  return Array.from({ length: Math.ceil((end - start) / 900000) }, (_, i) => {
    const at = start + i * 900000
    const available = cities.map((c) => working(c, at))

    return { at, available, all: available.every(Boolean) }
  })
}
