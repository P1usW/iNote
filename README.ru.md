# iNote

[English](README.md) · Русский

iNote — настольное приложение для Markdown-заметок, схем и досок задач. Документы можно распределять по папкам, хранить в локальных профилях, экспортировать и импортировать через ZIP-архивы.

Кнопка **«Новая доска»** в папке создаёт файл `.todo.json`. Перетаскивайте карточки между столбцами или откройте карточку, чтобы отредактировать Markdown-описание, связать задачи и оставить комментарий. Кнопка **«Вставить из заметки»** копирует текст Markdown-файла из папки доски.

## Запуск в Windows

Если у вас есть установщик для Windows (`iNote_0.1.0_x64-setup.exe`), запустите его, а затем откройте iNote из меню «Пуск». Для отображения интерфейса приложение использует Microsoft Edge WebView2 Runtime. Node.js и Rust нужны только для работы с исходным кодом.

## Что нужно для сборки

В таблице указаны версии инструментов, с которыми собран установщик для Windows x64.

| Инструмент | Версия при сборке | Как установить |
| --- | --- | --- |
| Node.js | 24.24.0 LTS | Установите Node.js из ветки 24.x LTS. Для одной из зависимостей в lock-файле нужна версия этой ветки от 24.15.0. [Скачать Node.js](https://nodejs.org/en/download) |
| npm | 11.21.3 | Входит в установщик Node.js. |
| Rust (`rustc`) | 1.100.1 stable | Установите стабильный набор инструментов MSVC через rustup. Для Windows x64 выберите `stable-x86_64-pc-windows-msvc`. [Установщик Rust](https://rustup.rs/) |
| Cargo | 1.100.1 | Входит в комплект Rust. |
| MSVC и Windows SDK | MSVC 14.44.35207, SDK 10.0.26100.0 | В установщике Visual Studio 2022 или Build Tools 2022 выберите **«Разработка классических приложений на C++»** и включите Windows SDK. |
| Microsoft Edge WebView2 Runtime | 158.0.4370.61 | Если WebView2 отсутствует, установите Evergreen Runtime. [Настройка Tauri в Windows](https://v2.tauri.app/start/prerequisites/#windows) |

Команда `npm ci` устанавливает в проект Tauri CLI 2.13.0, Vue 3.5.47, Vite 7.3.8 и TypeScript 5.9.3 по [package-lock.json](package-lock.json). Cargo берёт версии Rust-зависимостей из [Cargo.lock](src-tauri/Cargo.lock), в том числе Tauri 2.13.0. SQLite входит в сборку.

Для разработки в macOS или Linux установите системные зависимости своей платформы. В репозитории настроена сборка установщика NSIS для Windows. [Системные зависимости Tauri](https://v2.tauri.app/start/prerequisites/)

## Запуск из исходного кода

В корне репозитория установите зависимости и запустите приложение в режиме разработки с горячей перезагрузкой.

```sh
npm ci
npm run tauri dev
```

Tauri запустит Vite на порту `1420` и откроет окно iNote. Чтобы завершить работу, нажмите `Ctrl+C` в терминале.

## Сборка установщика для Windows

После `npm ci` выполните команду из корня репозитория.

```sh
npm run tauri build
```

Tauri проверит типы и соберёт фронтенд, скомпилирует исполняемый файл на Rust и упакует приложение. При стандартной сборке для Windows x64 появятся два файла:

- Приложение — `src-tauri/target/release/inote.exe`
- Установщик NSIS — `src-tauri/target/release/bundle/nsis/iNote_0.1.0_x64-setup.exe`

## Команды для разработки

| Команда | Назначение |
| --- | --- |
| `npm run tauri info` | Показать обнаруженные версии инструментов, среды WebView2 и пакетов Tauri. |
| `npm run build` | Проверить типы Vue и собрать фронтенд в `dist/`. |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | Запустить тесты на Rust. |
| `npm run lint` | Запустить ESLint и Clippy. |
| `npm run format:check` | Проверить форматирование через Prettier и rustfmt. |
