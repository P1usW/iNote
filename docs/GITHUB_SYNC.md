# Подключение iNote к GitHub через Device Flow

Эта инструкция нужна тому, кто собирает iNote. Пользователь готовой сборки нажимает **Настройки → Синхронизация → Подключить GitHub**, вводит одноразовый код в браузере и подтверждает доступ. Одна регистрация GitHub App подходит для всех пользователей и обеих платформ.

## 1. Зарегистрируйте GitHub App

Откройте [частично заполненную форму GitHub для личного аккаунта](https://github.com/settings/apps/new?name=iNote%20Sync&url=https%3A%2F%2Fp1usw.github.io%2FiNote%2F&description=Sync%20encrypted%20iNote%20profiles%20in%20a%20private%20GitHub%20repository.&public=true&contents=write&webhook_active=false&request_oauth_on_install=false). Для регистрации от организации используйте её **Settings → Developer settings → GitHub Apps → New GitHub App**. Сверьте настройки с [руководством GitHub](https://docs.github.com/en/apps/creating-github-apps/registering-a-github-app/registering-a-github-app).

| Поле | Значение |
| --- | --- |
| GitHub App name | Например, `iNote Sync`. Если имя занято, выберите уникальное |
| Homepage URL | [Сайт iNote](https://p1usw.github.io/iNote/) |
| Callback URL и Setup URL | Оставьте пустыми |
| Expire user authorization tokens | Оставьте включённым, если это поле доступно. iNote обновляет истекающие токены |
| Request user authorization (OAuth) during installation | Выключите. Вход запускается из iNote |
| Enable Device Flow | **Включите вручную** |
| Webhook → Active | Выключите. Подписки на события не нужны |
| Where can this GitHub App be installed? | **Any account** для распространения iNote. Для отдельного тестового приложения только на своём аккаунте подойдёт **Only on this account** |

В **Permissions → Repository permissions** проверьте права вручную.

| Право | Уровень | Для чего нужно |
| --- | --- | --- |
| Contents | Read and write | [Чтение и запись объектов Git](https://docs.github.com/en/rest/git/blobs#create-a-blob) и публикация снимков |
| Repository creation | Write или Read and write согласно названию в форме | [Создание личного приватного репозитория](https://docs.github.com/en/rest/repos/repos#create-a-repository-for-the-authenticated-user) после подтверждения пользователя |
| Metadata | Read-only | [Проверка репозитория](https://docs.github.com/en/rest/repos/repos#get-a-repository), владельца и приватности |

Остальные права оставьте **No access**, включая Administration, Actions, Workflows, Organization permissions и Account permissions. Приложению не нужны доступ к почте пользователя и управление настройками репозиториев.

Нажмите **Create GitHub App**. Код использует [авторизацию по коду устройства](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app#using-the-device-flow-to-generate-a-user-access-token). Для этой интеграции не создавайте Client Secret, приватный ключ GitHub App или персональный токен.

## 2. Сохраните два публичных параметра

На странице созданного приложения найдите **Client ID**. Поле **App ID** содержит другой идентификатор. Откройте публичную страницу GitHub App и скопируйте только последнюю часть адреса. Например, для `https://github.com/apps/inote-sync` это `inote-sync`.

В [переменных Actions репозитория P1usW/iNote](https://github.com/P1usW/iNote/settings/variables/actions) через **New repository variable** добавьте две [переменные репозитория](https://docs.github.com/en/actions/how-tos/write-workflows/choose-what-workflows-do/use-variables#creating-configuration-variables-for-a-repository).

| Переменная | Значение |
| --- | --- |
| `INOTE_GITHUB_CLIENT_ID` | Публичный Client ID из регистрации |
| `INOTE_GITHUB_APP_SLUG` | Часть адреса после `github.com/apps/`, без слешей |

Используйте **Settings → Secrets and variables → Actions → Variables** в репозитории исходного кода iNote. Пользовательский репозиторий `inote-data` служит только для снимков. Настройки подписи Tauri остаются прежними.

[Workflow релиза](../.github/workflows/release.yml) передаёт переменные при сборке пакетов Windows, Linux и macOS. Изменения попадут в следующую сборку с обновлённым кодом. В уже установленных пакетах значения автоматически не появятся. Если параметры отсутствуют или имеют некорректный формат, iNote сообщает о недоступности подключения в этой сборке и сохраняет локальную функциональность.

В macOS приложение сохраняет данные подключения в Связке ключей через функцию `apple-native` библиотеки `keyring`. После обновления приложения с локальной подписью macOS может повторно запросить доступ к записи `iNote GitHub Sync`.

## 3. Проверьте локально до выпуска

В корне проекта рядом с `package.json` создайте `.env` по [шаблону .env.example](../.env.example). Если файл уже есть, добавьте только недостающие строки. Подставьте публичный Client ID и slug своей регистрации.

```dotenv
INOTE_GITHUB_CLIENT_ID=CLIENT_ID_FROM_GITHUB
INOTE_GITHUB_APP_SLUG=inote-sync
```

Запустите `npm run tauri dev`. Скрипт передаёт эти два параметра из `.env` в процесс Tauri только в режиме разработки. Файл игнорируется Git. После изменений остановите процесс и снова запустите `npm run tauri dev`.

Можно также задать значения в терминале. Они имеют приоритет над `.env`. Для `npm run tauri build` используйте переменные окружения или настройте GitHub Actions, как описано выше.

```powershell
$env:INOTE_GITHUB_CLIENT_ID = "CLIENT_ID_FROM_GITHUB"
$env:INOTE_GITHUB_APP_SLUG = "inote-sync"
npm run tauri dev
```

```bash
export INOTE_GITHUB_CLIENT_ID="CLIENT_ID_FROM_GITHUB"
export INOTE_GITHUB_APP_SLUG="inote-sync"
npm run tauri dev
```

Rust читает эти параметры при компиляции. После их изменения перезапустите сборку Tauri. Сборка только фронтенда через `npm run build` не обновляет параметры Rust.

## 4. Первый вход и проверка доступа

1. Откройте вкладку синхронизации, нажмите **Подключить GitHub**. Убедитесь, что браузер открыл [github.com/login/device](https://github.com/login/device). Введите только показанный iNote код, проверьте имя приложения и подтвердите вход. Не передавайте код другим людям.
2. Если GitHub App ещё не установлено, iNote откроет страницу установки в браузере. Выберите личный аккаунт и подтвердите установку. Для уже созданного хранилища используйте **Only select repositories → inote-data**. Не выдавайте доступ на запись к посторонним репозиториям. [Установка и выбор репозиториев](https://docs.github.com/en/apps/using-github-apps/installing-a-github-app-from-a-third-party).
3. Вернитесь в iNote. После установки приложение проверит доступ. Проверку можно повторить вручную. Если хранилища ещё нет и установка разрешает создание, нажмите **Создать inote-data** и подтвердите создание. Если GitHub не показывает созданный репозиторий приложению, добавьте его в разрешённые для установки.
4. Если GitHub требует выбрать существующий репозиторий ещё до установки, для теста можно заранее создать личный приватный `inote-data` с точным описанием `Encrypted iNote profile snapshots` и только автоматически созданным `README.md`. Оставьте поля лицензии и .gitignore пустыми. Это стартовая структура, которую распознаёт iNote. Не меняйте существующий репозиторий с чужими данными под этот формат.
5. Задайте пароль синхронизации, сохраните ключ восстановления отдельно от GitHub. Экспортируйте тестовый профиль. Перезапустите приложение, проверьте сохранение входа и импортируйте снимок на второй чистой установке. Данные профиля отправляются только по команде экспорта.

При недоступности GitHub проверьте, совпадает ли Client ID со slug одной регистрации, включён ли Device Flow, установлено ли приложение на личный аккаунт и выдан ли доступ к `inote-data`. Авторизация аккаунта и предоставление прав репозиторию требуют отдельных подтверждений при первом подключении.
