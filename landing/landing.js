const screens = [
  {
    id: 'today',
    en: ['Today', 'See your schedule, recent files and time tracking at a glance.'],
    ru: [
      'Сегодня',
      'Сверьтесь с расписанием, откройте недавние файлы и проверьте учёт времени.',
    ],
  },
  {
    id: 'markdown',
    en: ['Markdown notes', 'Combine text, quotes and checklists in a single note.'],
    ru: ['Заметки Markdown', 'Соберите текст, цитаты и списки дел в одной заметке.'],
  },
  {
    id: 'board',
    en: ['Task board', 'Move cards between columns and keep an eye on deadlines.'],
    ru: ['Доска задач', 'Перемещайте карточки между колонками и следите за сроками.'],
  },
  {
    id: 'mind',
    en: ['Mind map', 'Start with one idea and explore how the pieces fit together.'],
    ru: [
      'Интеллект-карта',
      'Начните с одной идеи и покажите связи между частями проекта.',
    ],
  },
  {
    id: 'calendar',
    en: ['Calendar', 'Make time for meetings, hobbies and friends.'],
    ru: ['Календарь', 'Выделите время на встречи, увлечения и отдых.'],
  },
]
const tour = document.querySelector('#tour')
const stage = tour.querySelector('.stage')
const track = tour.querySelector('.track')
const dialog = document.querySelector('dialog')
const zoomView = dialog.querySelector('.zoom-view')
const zoom = zoomView.querySelector('button')
const dark = matchMedia('(prefers-color-scheme: dark)')
const reduced = matchMedia('(prefers-reduced-motion: reduce)')
const packages = document.querySelector('.downloads details')
const storageKey = 'inote.landing.language'

function initialLanguage() {
  try {
    const saved = localStorage.getItem(storageKey)

    if (saved === 'en' || saved === 'ru') {
      return saved
    }
  } catch {
    // Browsers can disallow site storage.
  }

  return (
    (navigator.languages?.length ? navigator.languages : [navigator.language])
      .map((locale) => locale?.split('-')[0].toLowerCase())
      .find((locale) => locale === 'ru' || locale === 'en') ?? 'en'
  )
}

const translations = [...document.querySelectorAll('[data-ru], [data-label-ru]')].map(
  (element) => {
    const attribute = element.hasAttribute('data-label-ru')
      ? 'aria-label'
      : element.tagName === 'META'
        ? 'content'
        : null

    return {
      element,
      attribute,
      en: attribute ? element.getAttribute(attribute) : element.textContent,
      ru: element.dataset.labelRu ?? element.dataset.ru,
    }
  },
)

let current = 0
const slides = screens.map((screen, index) => {
  const button = document.createElement('button')

  button.className = 'slide ' + screen.id
  button.setAttribute('aria-haspopup', 'dialog')
  button.innerHTML =
    '<span class="frame"><img alt="" width="1920" height="1230"><span class="expand" aria-hidden="true">⤢</span></span><strong></strong><span class="description"></span>'
  button.addEventListener('click', () => {
    showScreen(index)
    dialog.showModal()
  })
  button.addEventListener('focus', () => {
    if (button.matches(':focus-visible') && distance) {
      const rect = button.getBoundingClientRect()

      if (rect.left < 0 || rect.right > tour.clientWidth) {
        moveTo(position + rect.left + rect.width / 2 - tour.clientWidth / 2)
      }
    }
  })
  track.append(button)

  return button
})

function showScreen(index) {
  current = (index + screens.length) % screens.length
  zoom.setAttribute('aria-pressed', 'false')
  dialog.querySelector('img').src = slides[current].querySelector('img').src
  dialog.querySelector('#caption').textContent =
    slides[current].querySelector('strong').textContent
}

function updateScreens() {
  const language = document.documentElement.lang
  const folder = './screens/' + language + (dark.matches ? '-dark/' : '-light/')

  for (const [i, screen] of screens.entries()) {
    const [title, description] = screen[language]
    const slide = slides[i]

    slide.querySelector('img').src = folder + screen.id + '.webp'
    slide.querySelector('strong').textContent = title
    slide.querySelector('.description').textContent = description
  }

  if (dialog.open) {
    showScreen(current)
  }
}

function setLanguage(language) {
  document.documentElement.lang = language

  for (const item of translations) {
    if (item.attribute) {
      item.element.setAttribute(item.attribute, item[language])
    } else {
      item.element.textContent = item[language]
    }
  }

  for (const control of document.querySelectorAll('[data-lang]')) {
    control.setAttribute('aria-pressed', control.dataset.lang === language)
  }

  updateScreens()
}

for (const control of document.querySelectorAll('[data-lang]')) {
  control.addEventListener('click', () => {
    setLanguage(control.dataset.lang)

    try {
      localStorage.setItem(storageKey, control.dataset.lang)
    } catch {
      // The selected language still works for the open page.
    }
  })
}

dark.addEventListener('change', updateScreens)
setLanguage(initialLanguage())
document.querySelector('.languages').hidden = false
tour.hidden = false

document.addEventListener('click', (event) => {
  if (!event.target.closest('.downloads summary')) {
    packages.open = false
  }
})
packages.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') {
    packages.open = false
    packages.querySelector('summary').focus()
  }
})

zoom.addEventListener('click', (event) => {
  const rect = zoom.getBoundingClientRect()
  const x = event.detail ? (event.clientX - rect.left) / rect.width : 0.5
  const y = event.detail ? (event.clientY - rect.top) / rect.height : 0.5
  const enlarged = zoom.getAttribute('aria-pressed') === 'false'

  zoom.setAttribute('aria-pressed', enlarged)

  if (enlarged) {
    zoomView.scrollLeft = zoom.offsetWidth * x - zoomView.clientWidth / 2
    zoomView.scrollTop = zoom.offsetHeight * y - zoomView.clientHeight / 2
  }
})

dialog.querySelector('.close').onclick = () => dialog.close()
dialog.querySelector('.prev').onclick = () => showScreen(current - 1)
dialog.querySelector('.next').onclick = () => showScreen(current + 1)
dialog.addEventListener('click', (event) => {
  if (event.target === dialog) {
    dialog.close()
  }
})
dialog.addEventListener('keydown', (event) => {
  if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
    showScreen(current + (event.key === 'ArrowLeft' ? -1 : 1))
  }
})

// The sticky stage travels exactly as far vertically as the track overflows horizontally.
const previous = stage.querySelector('.prev')
const next = stage.querySelector('.next')
const progress = stage.querySelector('.progress div')
let distance = 0
let position = 0
let inset = 0
let pending = false

function updateTrack() {
  pending = false

  if (!distance) {
    return
  }

  position = Math.max(0, Math.min(distance, inset - tour.getBoundingClientRect().top))
  track.style.transform = 'translate3d(' + -position + 'px, 0, 0)'
  progress.style.transform =
    'scaleX(' + (position + tour.clientWidth) / track.scrollWidth + ')'
  previous.disabled = position < 1
  next.disabled = position >= distance - 1
}

function layout() {
  const height = stage.offsetHeight
  const canPin = !reduced.matches && height <= window.innerHeight

  distance = canPin ? Math.max(0, track.scrollWidth - tour.clientWidth) : 0
  tour.classList.toggle('pinned', distance > 0)
  inset = Math.max(0, Math.floor((window.innerHeight - stage.offsetHeight) / 2))
  stage.style.top = inset + 'px'
  tour.style.height = distance ? stage.offsetHeight + distance + 'px' : ''
  tour.style.scrollMarginTop = inset + 'px'

  if (!distance) {
    track.style.transform = ''
  }

  updateTrack()
}

function moveTo(destination) {
  const start = scrollY + tour.getBoundingClientRect().top - inset

  window.scrollTo({ top: start + Math.min(distance, Math.max(0, destination)) })
}

function step(direction) {
  const width = slides[1].offsetLeft - slides[0].offsetLeft

  moveTo(position + direction * width)
}

previous.onclick = () => step(-1)
next.onclick = () => step(1)
window.addEventListener(
  'scroll',
  () => {
    if (distance && !pending) {
      pending = true
      requestAnimationFrame(updateTrack)
    }
  },
  { passive: true },
)
window.addEventListener('resize', layout)
reduced.addEventListener('change', layout)
new ResizeObserver(layout).observe(stage)
layout()
