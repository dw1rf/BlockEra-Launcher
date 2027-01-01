# BlockEra Windows setup

The Windows installer is built by the existing Tauri 2.5.0 NSIS bundler. `installer.nsi` is the [pinned upstream template](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.5.0/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi) licensed under the accompanying MIT license; it has two changes:

- The language picker opens only on an interactive installation. `/P`, `/UPDATE` and `/S` skip it, so unattended updates cannot wait on a new dialog.
- Stock MUI completion is visually styled with a single dark canvas that covers the native footer, centered installer icon, one localized completion heading and official website. The genuine native Next control is restyled as a centered purple Finish button with its localized caption drawn using GDI; its standard keyboard handling and MUI leave event are unchanged. Standard launch and desktop-shortcut options remain native controls. High-contrast and reboot-required completions retain the stock layout. On legacy Windows the system title bar may remain light.

The header (150×57) and welcome (164×314) 24-bit BMPs use the repository's existing launcher icon and brand palette. The 15 native installer languages cover all 16 selectable launcher locales (German and Swiss German share the German installer translation). `Malay.nsh` and `Polish.nsh` translate the Tauri-specific messages not supplied by Tauri 2.5.0. Keep the upstream template synchronized whenever the pinned `@tauri-apps/cli` is updated.

The existing native `nsis/hooks.nsi` pre/post installation hooks and per-user installation remain intact. The UI completion screen does not contact the website until the user clicks its link.

Before shipping, test the full Windows installer, upgrading from 1.0.2 with the passive updater, cancelling setup, and uninstalling (with and without deleting app data). The local smoke test only compiles a minimal NSIS executable, not the complete Windows launcher.
