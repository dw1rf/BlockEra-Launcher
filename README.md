<div align="center">
  <a href="https://blockera.space/"><img src="packages/assets/icons/blockera-logo.svg" width="116" alt="BlockEra"></a>

  <h1>BlockEra Launcher</h1>
  <p><strong>Твой Minecraft. Твои правила. Твоя эра.</strong></p>
  <p>Один лаунчер для любимых сборок, новых модов и собственного стиля игры.</p>

  [![Релиз](https://img.shields.io/github/v/release/dw1rf/BlockEra-Launcher?style=for-the-badge&color=9C42EF&label=Release)](https://github.com/dw1rf/BlockEra-Launcher/releases/latest)
  [![Загрузки](https://img.shields.io/github/downloads/dw1rf/BlockEra-Launcher/total?style=for-the-badge&color=7654C4&label=Downloads)](https://github.com/dw1rf/BlockEra-Launcher/releases)
  [![Лицензия](https://img.shields.io/badge/License-GPL--3.0-28213A?style=for-the-badge)](COPYING.md)

  [![Скачать](https://img.shields.io/badge/Скачать-BlockEra-913CFF?style=for-the-badge&logo=github&logoColor=white)](https://github.com/dw1rf/BlockEra-Launcher/releases/latest)
  [![Сайт](https://img.shields.io/badge/Официальный_сайт-blockera.space-28213A?style=for-the-badge)](https://blockera.space/)

  **Windows · macOS · Linux**

  [Возможности](#возможности) · [Интерфейс](#интерфейс) · [Установка](#установка) · [Разработка](#разработка)

</div>

---

## Возможности

BlockEra создан для тех, кому хочется больше свободы в Minecraft Java Edition: отдельные сборки, удобная установка контента и контроль над своими игровыми мирами.

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>✦ Собери свою игру</h3>
      Vanilla, Fabric, Forge, NeoForge и Quilt. Отдельные профили, теги и избранное для каждой сборки.
    </td>
    <td width="50%" valign="top">
      <h3>✦ Контент без лишних окон</h3>
      Каталог Modrinth: моды, модпаки, ресурспаки, шейдеры и датапаки. Добавляй их прямо в нужную сборку.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>✦ Миры под защитой</h3>
      Локальные резервные копии миров, восстановление и управление сохранениями.
    </td>
    <td valign="top">
      <h3>✦ Твой персонаж</h3>
      Microsoft, Ely.by и локальные аккаунты. Гардероб скинов, модели Classic и Slim, отдельный скин для каждого offline-профиля.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>✦ Удобный запуск</h3>
      Двойной клик по сборке, быстрые действия, автоматический подбор Java, настройки памяти и управление файлами.
    </td>
    <td valign="top">
      <h3>✦ Контроль и диагностика</h3>
      Время игры, журналы запуска и анализ вылетов помогают понять, что пошло не так.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>✦ Свобода выбора</h3>
      Играй на любых совместимых серверах или в одиночной игре. Лаунчер не привязан к одному серверу.
    </td>
    <td valign="top">
      <h3>✦ Приватность и обновления</h3>
      Аналитика и персонализированная реклама отключены по умолчанию. Обновления проверяются криптографической подписью Tauri.
    </td>
  </tr>
</table>

## Интерфейс

<div align="center">
  <img src="docs/screenshots/mods.png" alt="Каталог модов выбранной сборки BlockEra Launcher" width="100%">
  <p><sub>Каталог контента выбранной сборки</sub></p>
</div>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/settings.png" alt="Настройки лаунчера"></td>
    <td width="50%"><img src="docs/screenshots/instance-actions.png" alt="Быстрые действия сборки"></td>
  </tr>
  <tr>
    <td align="center">Настройки</td>
    <td align="center">Управление сборкой</td>
  </tr>
</table>

<sub>Скриншоты демонстрируют основные разделы; внешний вид может отличаться в свежей версии.</sub>

## Установка

Выбери пакет на странице [последнего релиза](https://github.com/dw1rf/BlockEra-Launcher/releases/latest).

| Платформа | Файл | Как установить |
| :--- | :--- | :--- |
| **Windows 10 / 11 (x64)** | `*-setup.exe` | Запусти установщик |
| **macOS 11+ · Apple Silicon** | `*_darwin-aarch64.dmg` | Открой DMG и перенеси приложение в «Программы» |
| **macOS 11+ · Intel** | `*_darwin-x86_64.dmg` | Открой DMG и перенеси приложение в «Программы» |
| **Linux (x64)** | `*.AppImage` / `*.deb` | Сделай AppImage исполняемым или установи DEB |

> [!NOTE]
> Windows SmartScreen и macOS Gatekeeper могут предупредить о непроверенном разработчике: подпись автообновления Tauri не заменяет Authenticode или Apple Developer ID и нотариализацию. Загружай файлы только из официального репозитория и проверяй SHA-256 по `SHA256SUMS`. Если Mac сообщает о повреждении приложения, не отключай защиту системы: сначала проверь файл и подпись. [Справка Apple](https://support.apple.com/ru-ru/102445).

**Первый запуск:** добавь аккаунт → создай или импортируй сборку → выбери версию Minecraft → нажми «Играть».

### Проверка файла и обновления

Релизы содержат установщики, подписи Tauri, `latest.json` и контрольные суммы `SHA256SUMS`. Лаунчер проверяет и устанавливает обновления после действия пользователя. Отдельный сервер обновлений не нужен.

<details>
  <summary>Как проверить SHA-256?</summary>

  Скачай нужный установщик и файл `SHA256SUMS` из одного релиза.

  **Windows:** `Get-FileHash "имя_файла" -Algorithm SHA256`

  **macOS:** `shasum -a 256 "имя_файла"`

  **Linux:** `sha256sum "имя_файла"`

  Результат должен совпасть со строкой соответствующего файла в `SHA256SUMS`.

</details>

## Разработка

[![Rust](https://img.shields.io/badge/Rust-28213A?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri_2-28213A?style=flat-square&logo=tauri)](https://tauri.app/)
[![Vue](https://img.shields.io/badge/Vue_3-28213A?style=flat-square&logo=vuedotjs)](https://vuejs.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-28213A?style=flat-square&logo=typescript)](https://www.typescriptlang.org/)

<details>
  <summary>Сборка из исходного кода</summary>

  Требуются Node.js 22.16.0 (см. [`.nvmrc`](.nvmrc)), pnpm 9, Rust stable, Java 17 и [системные зависимости Tauri](https://v2.tauri.app/start/prerequisites/).

  ```bash
  git clone https://github.com/dw1rf/BlockEra-Launcher.git
  cd BlockEra-Launcher
  pnpm install --frozen-lockfile
  pnpm --filter=@modrinth/app-frontend run tsc:check
  pnpm --filter=@modrinth/app run tauri dev
  ```

  Релизная сборка Windows с настроенными переменными окружения ключа Tauri:

  ```bash
  pnpm --filter=@modrinth/app run tauri build --bundles nsis --features updater
  ```

  Приватные ключи не хранятся в Git. Все подробности — в [руководстве по релизам](docs/RELEASING.md).

</details>

Сборки и проверки выполняются в [GitHub Actions](https://github.com/dw1rf/BlockEra-Launcher/actions). Конфигурация выпуска: [release.yml](.github/workflows/release.yml).

## Сообщество и обратная связь

- [Сообщить об ошибке](https://github.com/dw1rf/BlockEra-Launcher/issues/new) — укажи ОС, версию лаунчера и шаги воспроизведения.
- [Предложить идею](https://github.com/dw1rf/BlockEra-Launcher/discussions) — расскажи, чего не хватает в BlockEra.
- [История версий](https://github.com/dw1rf/BlockEra-Launcher/releases) — новые функции, исправления и файлы релизов.

## Происхождение и лицензия

BlockEra Launcher — независимый open-source форк AstralRinth, основанного на Modrinth App / Theseus. Код приложения распространяется на условиях GPL-3.0; отдельные компоненты имеют собственные лицензии. Условия и сведения о сторонних материалах: [COPYING.md](COPYING.md).

Проект не аффилирован с Mojang Studios, Microsoft или Modrinth. Minecraft является товарным знаком Microsoft.

---

<div align="center">
  <strong>BLOCKERA</strong><br>
  <sub>Твоя игра начинается здесь.</sub><br><br>
  <a href="https://blockera.space/">Сайт</a> ·
  <a href="https://www.youtube.com/@blockera.official">YouTube</a> ·
  <a href="https://www.tiktok.com/@blockera.official">TikTok</a> ·
  <a href="https://github.com/dw1rf">dw1rf</a>
</div>
