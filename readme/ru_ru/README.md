<div align="center">
  <a href="https://blockera.space/"><img src="../../packages/assets/icons/blockera-logo.svg" width="104" alt="Логотип BlockEra"></a>
  <h1>BlockEra Launcher</h1>
  <p><strong>Твой Minecraft. Твои правила. Твоя эра.</strong></p>
  <p>Бесплатный лаунчер Minecraft Java Edition с открытым исходным кодом для Windows, macOS и Linux.<br>Сборки, моды, миры и собственные скины в одном приложении.</p>

  [![Релиз](https://img.shields.io/github/v/release/dw1rf/BlockEra-Launcher?style=flat-square&color=913CFF&label=release)](https://github.com/dw1rf/BlockEra-Launcher/releases/latest)
  [![Загрузки](https://img.shields.io/github/downloads/dw1rf/BlockEra-Launcher/total?style=flat-square&color=7654C4&label=downloads)](https://github.com/dw1rf/BlockEra-Launcher/releases)
  [![Лицензия](https://img.shields.io/badge/license-GPL--3.0--only-28213A?style=flat-square)](../../apps/app/LICENSE)

  [![Скачать](https://img.shields.io/badge/%D0%A1%D0%BA%D0%B0%D1%87%D0%B0%D1%82%D1%8C-BlockEra-913CFF?style=for-the-badge&logo=github&logoColor=white)](https://github.com/dw1rf/BlockEra-Launcher/releases/latest)
  [![Сайт](https://img.shields.io/badge/%D0%9E%D1%84%D0%B8%D1%86%D0%B8%D0%B0%D0%BB%D1%8C%D0%BD%D1%8B%D0%B9-%D0%A1%D0%B0%D0%B9%D1%82-28213A?style=for-the-badge)](https://blockera.space/)
  [![English README](https://img.shields.io/badge/Language-English-28213A?style=for-the-badge)](../../README.md)

  [Возможности](#возможности) · [Интерфейс](#интерфейс) · [Установка](#установка) · [Разработка](#разработка) · [Сообщество](#сообщество)
</div>

<p align="center">
  <img src="../../docs/screenshots/home.webp" width="100%" alt="Главный экран BlockEra Launcher с активной сборкой, скином и кнопкой запуска">
</p>

## Возможности

BlockEra создан, чтобы меньше времени уходило на настройку Minecraft, а больше на игру. Играй в своих мирах, на любых совместимых серверах или на BlockEra. Лаунчер работает независимо от сервера.

| Играй по-своему | Создавай свой стиль |
| --- | --- |
| **Сборки.** Vanilla, Fabric, Forge, NeoForge и Quilt. Независимые профили для разных конфигураций Minecraft. | **Редактор скинов.** Попиксельное рисование, перенос одежды и аксессуаров по частям тела, прозрачность верхнего слоя и 3D-предпросмотр. |
| **Интеграция Modrinth.** Моды, модпаки, ресурспаки, шейдеры, датапаки и импорт `.mrpack`. | **Гардероб.** Сохраняй скины, просматривай онлайн-каталог Mosaicary и комбинируй части с открытой лицензией. |
| **Папки библиотеки.** Избранное, папки и перетаскивание сборок без изменения расположения игровых файлов. | **Студия рендера.** Позы, фоны, ракурсы, экспорт PNG и видео вращения на 360° без звука. |
| **Загрузки и обновления.** Единый центр загрузок, прогресс обновления каждого мода и отдельная отмена. | **Управление игрой.** Резервные копии миров, подбор Java, настройки памяти, журналы и диагностика вылетов. |

Поддерживаются аккаунты Microsoft, Ely.by и локальные профили. Аналитика и персонализированная реклама отключены по умолчанию. Обновления лаунчера проверяются криптографической подписью Tauri.

## Интерфейс

<table>
  <tr>
    <td width="50%"><img src="../../docs/screenshots/library.webp" alt="Библиотека сборок Minecraft"></td>
    <td width="50%"><img src="../../docs/screenshots/catalog.webp" alt="Каталог Modrinth"></td>
  </tr>
  <tr>
    <td align="center"><strong>Библиотека сборок</strong></td>
    <td align="center"><strong>Каталог Modrinth</strong></td>
  </tr>
  <tr>
    <td><img src="../../docs/screenshots/instance.webp" alt="Управление установленными модами"></td>
    <td><img src="../../docs/screenshots/skins.webp" alt="Гардероб скинов Minecraft"></td>
  </tr>
  <tr>
    <td align="center"><strong>Управление сборкой</strong></td>
    <td align="center"><strong>Гардероб</strong></td>
  </tr>
</table>

### Редактор скинов

Создавай скин с нуля или собирай его по частям из других скинов. Основной скин не изменяется, пока ты не применишь выбранную деталь.

<p align="center">
  <img src="../../docs/screenshots/skin-studio.webp" width="100%" alt="Редактор скинов с 3D-предпросмотром, пиксельной текстурой, прозрачностью и инструментами рисования">
</p>
<p align="center"><sub>Экраны с официального сайта и предпросмотр редактора из тестовой сборки 1.0.4 с демонстрационным скином. Интерфейс продолжает развиваться.</sub></p>

## Установка

Выбери пакет на странице [последнего релиза](https://github.com/dw1rf/BlockEra-Launcher/releases/latest) или [официальной странице загрузки](https://blockera.space/download).

| Платформа | Файл | Как установить |
| :--- | :--- | :--- |
| Windows 10 / 11 (x64) | `*-setup.exe` | Запусти установщик |
| macOS 11+ · Apple Silicon | `*_darwin-aarch64.dmg` | Открой DMG и перенеси приложение в «Программы» |
| macOS 11+ · Intel | `*_darwin-x86_64.dmg` | Открой DMG и перенеси приложение в «Программы» |
| Linux (x64) | `*.AppImage` / `*.deb` | Сделай AppImage исполняемым или установи DEB |

**Первый запуск:** добавь аккаунт → создай или импортируй сборку → выбери версию Minecraft → нажми «Играть».

> [!NOTE]
> Windows SmartScreen и macOS Gatekeeper могут предупредить о непроверенном разработчике. Подпись автообновления Tauri не заменяет Authenticode или Apple Developer ID и нотариализацию. Загружай файлы только из официального репозитория и проверяй контрольные суммы, не отключая защиту системы. [Справка Apple](https://support.apple.com/ru-ru/102445).

<details>
  <summary>Проверка установщика (SHA-256)</summary>

  Скачай установщик и файл `SHA256SUMS` из одного релиза. Сравни результат с соответствующей строкой.

  **Windows PowerShell:** `Get-FileHash "имя_файла" -Algorithm SHA256`

  **macOS:** `shasum -a 256 "имя_файла"`

  **Linux:** `sha256sum "имя_файла"`

  Релизы содержат подписи Tauri и `latest.json`. Лаунчер устанавливает обновления по выбору пользователя.

</details>

## Разработка

[![Rust](https://img.shields.io/badge/Rust-28213A?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri_2-28213A?style=flat-square&logo=tauri)](https://tauri.app/)
[![Vue](https://img.shields.io/badge/Vue_3-28213A?style=flat-square&logo=vuedotjs)](https://vuejs.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-28213A?style=flat-square&logo=typescript)](https://www.typescriptlang.org/)

Приложение использует Rust, Vue 3, TypeScript и Tauri 2.

<details>
  <summary>Сборка из исходного кода</summary>

  Установи Node.js 22.16.0 (см. [`.nvmrc`](../../.nvmrc)), pnpm 9, Rust stable, Java 17 и [системные зависимости Tauri](https://v2.tauri.app/start/prerequisites/).

  ```bash
  git clone https://github.com/dw1rf/BlockEra-Launcher.git
  cd BlockEra-Launcher
  pnpm install --frozen-lockfile
  pnpm --filter=@modrinth/app-frontend run tsc:check
  pnpm --filter=@modrinth/app run tauri dev
  ```

  Выпуск подписанных релизов описан в [руководстве](../../docs/RELEASING.md). Автоматические сборки выполняются в [GitHub Actions](https://github.com/dw1rf/BlockEra-Launcher/actions). Приватные ключи не хранятся в Git.

</details>

## Сообщество

- [Сообщить об ошибке](https://github.com/dw1rf/BlockEra-Launcher/issues/new) — укажи ОС, версию лаунчера и шаги для воспроизведения.
- [Предложить идею](https://github.com/dw1rf/BlockEra-Launcher/discussions) — расскажи, чего не хватает в BlockEra.
- [История версий](https://github.com/dw1rf/BlockEra-Launcher/releases) — новые функции и исправления.
- [Поставь звезду](https://github.com/dw1rf/BlockEra-Launcher), если проект пригодился. Это поможет другим игрокам найти BlockEra.

## Происхождение и лицензия

BlockEra Launcher — независимый open-source форк AstralRinth, основанного на Modrinth App / Theseus. Приложение распространяется по [GPL-3.0-only](../../apps/app/LICENSE); для других компонентов и сторонних материалов могут действовать отдельные условия. См. [COPYING.md](../../COPYING.md) и [условия приложения](../../apps/app/COPYING.md).

BlockEra не аффилирован с Mojang Studios, Microsoft или Modrinth. Minecraft является товарным знаком Microsoft.

---

<div align="center">
  <strong>BLOCKERA</strong><br>
  <sub>Твоя игра начинается здесь.</sub><br><br>
  <a href="https://blockera.space/">Сайт</a> ·
  <a href="https://www.youtube.com/@blockera.official">YouTube</a> ·
  <a href="https://www.tiktok.com/@blockera.official">TikTok</a> ·
  <a href="https://github.com/dw1rf">dw1rf</a>
</div>
