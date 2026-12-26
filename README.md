# NexOffice

<img src="docs/brand/nexoffice-logo.webp" alt="NexOffice logo" width="420">

A lightweight, offline Windows office suite: Writer, Sheets, Slides and a PDF reader. Built with Rust, Tauri 2, Svelte and TypeScript. No account, no cloud, no telemetry.

Current status is in [ROADMAP.md](ROADMAP.md); file-format support is in [COMPATIBILITY.md](COMPATIBILITY.md).

## Install

Run `NexOffice_0.1.0_x64-setup.exe` (made by `npm run tauri build` in `target/release/bundle/nsis/`). It installs for the current user, needs no administrator, and adds NexOffice to "Open with" without changing which program opens your files. The installer is not signed, so Windows SmartScreen shows a warning. If WebView2 is missing, the installer downloads it from Microsoft; that is the only step that needs internet. Remove NexOffice in Windows Settings, Apps. Your documents stay.

Measurements are in [PERFORMANCE.md](PERFORMANCE.md), security in [SECURITY.md](SECURITY.md).

## Requirements

Windows 10 or 11 with the WebView2 runtime. To build: Rust stable (MSVC), Visual Studio Build Tools with the Windows SDK, and Node.js 22 or later.

## Commands

```powershell
npm install
npm run tauri dev      # run with live reload
npm run verify         # formatting, Clippy, type check, lint, all unit tests
npm run e2e            # drive the real application
npm run tauri build    # release build and installer
npm run install-test   # install it, use it, uninstall it, check what is left
```

## Layout

`crates/` document engines, `src-tauri/` application core, `src/` interface, `scripts/` tooling, `docs/` logo. See [ARCHITECTURE.md](ARCHITECTURE.md).

## Licence

[MIT](LICENSE). The libraries NexOffice uses keep their own licences, listed in [src-tauri/THIRD_PARTY_LICENSES.txt](src-tauri/THIRD_PARTY_LICENSES.txt).

NexOffice is an independent project. It is not connected with Microsoft or WPS Office; their names are used only to describe file compatibility.
