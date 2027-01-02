<div align="center">
  <a href="https://blockera.space/"><img src="packages/assets/icons/blockera-logo.svg" width="104" alt="BlockEra logo"></a>
  <h1>BlockEra Launcher</h1>
  <p><strong>Your Minecraft. Your rules. Your era.</strong></p>
  <p>A free, open-source Minecraft Java Edition launcher for Windows, macOS and Linux.<br>Build modpacks, organize your worlds and create your own skins in one place.</p>

  [![Latest release](https://img.shields.io/github/v/release/dw1rf/BlockEra-Launcher?style=flat-square&color=913CFF&label=release)](https://github.com/dw1rf/BlockEra-Launcher/releases/latest)
  [![Downloads](https://img.shields.io/github/downloads/dw1rf/BlockEra-Launcher/total?style=flat-square&color=7654C4&label=downloads)](https://github.com/dw1rf/BlockEra-Launcher/releases)
  [![License](https://img.shields.io/badge/license-GPL--3.0--only-28213A?style=flat-square)](apps/app/LICENSE)

  [![Download BlockEra](https://img.shields.io/badge/Download-BlockEra-913CFF?style=for-the-badge&logo=github&logoColor=white)](https://github.com/dw1rf/BlockEra-Launcher/releases/latest)
  [![Official website](https://img.shields.io/badge/Visit-Website-28213A?style=for-the-badge)](https://blockera.space/)
  [![Russian README](https://img.shields.io/badge/Language-%D0%A0%D1%83%D1%81%D1%81%D0%BA%D0%B8%D0%B9-28213A?style=for-the-badge)](readme/ru_ru/README.md)

  [Features](#features) · [Screenshots](#screenshots) · [Install](#installation) · [Development](#development) · [Community](#community)
</div>

<p align="center">
  <img src="docs/screenshots/home.webp" width="100%" alt="BlockEra Launcher home with the active Minecraft instance, character preview and Play button">
</p>

## Features

BlockEra is built for people who want to spend less time managing Minecraft and more time playing it. Use it with your own worlds, any compatible multiplayer server, or the BlockEra server. The launcher is independent of the server.

| Play your way | Make it yours |
| --- | --- |
| **Instances & modpacks.** Vanilla, Fabric, Forge, NeoForge and Quilt, with separate profiles for different installations. | **Skin Studio.** Paint individual pixels, mix clothing and accessories by body part, use transparency on the outer layer, and preview in 3D. |
| **Modrinth integration.** Browse mods, modpacks, resource packs, shaders and data packs; import `.mrpack` files. | **Wardrobe.** Save and try skins, browse Mosaicary's online catalog, and use freely licensed remixable parts. |
| **Library folders.** Organize instances with folders, favorites and drag-and-drop without moving the actual game files. | **Render Studio.** Pose your character, choose backgrounds and camera angles, and export a PNG or a silent 360° turntable video. |
| **Downloads & updates.** A single download center, visible mod update progress and individual cancellation. | **Game management.** Local backups, world management, automatic Java selection, memory settings, logs and crash diagnostics. |

Microsoft, Ely.by and local profiles are supported. Analytics and personalized advertising are disabled by default; launcher updates use Tauri's cryptographic signature verification.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/library.webp" alt="Minecraft instance library"></td>
    <td width="50%"><img src="docs/screenshots/catalog.webp" alt="Modrinth project catalog"></td>
  </tr>
  <tr>
    <td align="center"><strong>Instance library</strong></td>
    <td align="center"><strong>Modrinth catalog</strong></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/instance.webp" alt="Installed mods and instance management"></td>
    <td><img src="docs/screenshots/skins.webp" alt="Minecraft skin wardrobe"></td>
  </tr>
  <tr>
    <td align="center"><strong>Instance management</strong></td>
    <td align="center"><strong>Skin wardrobe</strong></td>
  </tr>
</table>

### Skin Studio

Create a skin from scratch or combine individual parts of another skin. The original stays unchanged until you apply the selection.

<p align="center">
  <img src="docs/screenshots/skin-studio.webp" width="100%" alt="Skin Studio: 3D Minecraft skin preview, pixel canvas, opacity and painting controls">
</p>
<p align="center"><sub>Official website gallery and a Skin Studio preview from the 1.0.4 test build with a demo skin. The interface is continually evolving.</sub></p>

## Installation

Download the package for your operating system from the [latest release](https://github.com/dw1rf/BlockEra-Launcher/releases/latest) or [official download page](https://blockera.space/download).

| Platform | Package | How to install |
| :--- | :--- | :--- |
| Windows 10 / 11 (x64) | `*-setup.exe` | Run the installer |
| macOS 11+ · Apple Silicon | `*_darwin-aarch64.dmg` | Open the DMG and move the app to Applications |
| macOS 11+ · Intel | `*_darwin-x86_64.dmg` | Open the DMG and move the app to Applications |
| Linux (x64) | `*.AppImage` / `*.deb` | Make the AppImage executable or install the DEB |

**First launch:** add an account → create or import an instance → select your Minecraft version → press Play.

> [!NOTE]
> Windows SmartScreen and macOS Gatekeeper may warn about an unverified developer. Tauri updater signatures do not replace Authenticode or Apple Developer ID signing and notarization. Download only from the official repository and verify the checksum rather than disabling system protections. [Apple support](https://support.apple.com/en-us/102445).

<details>
  <summary>Verify a downloaded installer (SHA-256)</summary>

  Download the installer and `SHA256SUMS` from the same GitHub release. Compare the output with the matching filename in the file.

  **Windows PowerShell:** `Get-FileHash "filename" -Algorithm SHA256`

  **macOS:** `shasum -a 256 "filename"`

  **Linux:** `sha256sum "filename"`

  Official releases also contain Tauri updater signatures and `latest.json`. Updates are installed after the user chooses to update.

</details>

## Development

[![Rust](https://img.shields.io/badge/Rust-28213A?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri_2-28213A?style=flat-square&logo=tauri)](https://tauri.app/)
[![Vue](https://img.shields.io/badge/Vue_3-28213A?style=flat-square&logo=vuedotjs)](https://vuejs.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-28213A?style=flat-square&logo=typescript)](https://www.typescriptlang.org/)

The desktop app combines a Rust backend with a Vue 3 / TypeScript frontend in Tauri 2.

<details>
  <summary>Build from source</summary>

  Install Node.js 22.16.0 (see [`.nvmrc`](.nvmrc)), pnpm 9, Rust stable, Java 17 and the [Tauri system prerequisites](https://v2.tauri.app/start/prerequisites/).

  ```bash
  git clone https://github.com/dw1rf/BlockEra-Launcher.git
  cd BlockEra-Launcher
  pnpm install --frozen-lockfile
  pnpm --filter=@modrinth/app-frontend run tsc:check
  pnpm --filter=@modrinth/app run tauri dev
  ```

  For signed releases, see [the release guide](docs/RELEASING.md) and [GitHub Actions](https://github.com/dw1rf/BlockEra-Launcher/actions). Signing keys are not stored in Git.

</details>

## Community

- [Report a bug](https://github.com/dw1rf/BlockEra-Launcher/issues/new) — include your operating system, launcher version and steps to reproduce.
- [Share an idea](https://github.com/dw1rf/BlockEra-Launcher/discussions) — feature requests and feedback are welcome.
- [Release notes](https://github.com/dw1rf/BlockEra-Launcher/releases) — see what's new.
- [Star the repository](https://github.com/dw1rf/BlockEra-Launcher) if you find it useful. It helps more Minecraft players discover the project.

## Attribution and license

BlockEra Launcher is an independent open-source fork of AstralRinth, itself based on Modrinth App / Theseus. The launcher is licensed under [GPL-3.0-only](apps/app/LICENSE); other packages and third-party assets may have their own terms. See [COPYING.md](COPYING.md) and [the app copying guidelines](apps/app/COPYING.md).

BlockEra is not affiliated with Mojang Studios, Microsoft or Modrinth. Minecraft is a trademark of Microsoft.

---

<div align="center">
  <strong>BLOCKERA</strong><br>
  <sub>Your next adventure starts here.</sub><br><br>
  <a href="https://blockera.space/">Website</a> ·
  <a href="https://www.youtube.com/@blockera.official">YouTube</a> ·
  <a href="https://www.tiktok.com/@blockera.official">TikTok</a> ·
  <a href="https://github.com/dw1rf">dw1rf</a>
</div>
