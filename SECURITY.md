# Security

NexOffice treats every opened document, pasted content, dropped file and launch argument as untrusted, and the interface (WebView2) as something that could be taken over by a document.

## Protections
| Risk | Protection | Tested by |
|---|---|---|
| Files with a false extension | Type and extension must match; the difference is explained | `filetype.rs`, `writer.test.mjs` |
| ZIP bombs, unsafe names in packages | At most 20,000 parts, 512 MB for one part, 1 GB in total, compression up to 1000:1; `..`, absolute and drive paths refused; nothing is unpacked to disk | `opc.rs` |
| Hostile XML | Document type definitions and own entities refused, nesting up to 256 levels | `xml.rs` |
| Damaged files | Each format is read, changed and saved with random damage. A crash in a parser ends in an error message, not in the end of the program | `crates/damage-tests` |
| Macros, OLE, ActiveX, external data | Never run and never fetched. Macros are kept only in macro formats | `crates/damage-tests/tests/macros.rs` (kept unchanged after editing) |
| Scripts in PDFs | pdf.js runs without its script engine | `vite.config.ts` |
| Access to other files | The interface can only name files the user chose, dropped, launched or opened recently; Rust checks each path after resolving `..` | `state.rs` |
| Links | Only `http`, `https` and `mailto`, opened outside NexOffice after a click | `app.rs`, `pdf.test.mjs` |
| Leaving the application | The window refuses to load any address but its own, and opens no other windows | `main.rs`, `shell.test.mjs` |
| Remote content | The content security policy names no remote address. No code from the internet, no `eval`; only WebAssembly for PDF images | `tauri.conf.json` |
| Tauri permissions | Window controls and event listening only; no shell, file system or network permission | `src-tauri/capabilities/main.json` |
| Losing a file while saving | Written beside the original, flushed, then swapped. A failed save leaves the original. Windows permissions and the "from the internet" mark stay | `fsx.rs` |

## Data on this computer
`%LOCALAPPDATA%\app.nexoffice.desktop` holds settings, the list of recent files, recovery copies of unsaved work and WebView2 data. Recovery copies are not encrypted. They are deleted when a document is saved or closed. Temporary print files are deleted when the preview closes and at the next start.

NexOffice sends nothing over the network. WebView2 is a Microsoft component with its own update service.

## Audits, 2026-12-26
- `cargo audit`: no known vulnerabilities in 453 crates. Three crates are marked unmaintained (`zbus_names`, `zvariant`, `zvariant_derive`); they belong to Linux and are not part of the Windows program.
- `npm audit`: no known vulnerabilities.
- Licences: only permissive licences and MPL-2.0; `node scripts/licences.mjs` stops at any other.
- Damaged files: 4,000 rounds for each of DOCX, XLSX, ODS and PPTX without a crash, a hang or a broken saved package. The normal test run does 400 each.

This was a review by the author of the code, not by an independent party.

## Known limits
- The installer is not signed, so Windows SmartScreen warns about it.
- Password-protected Office files cannot be opened. Password-protected PDFs can.
- Parsers run in the main process, not in a sandbox. They are written in Rust without `unsafe` code of their own; the only `unsafe` blocks call Windows, for saving and for PDF output.
- PDFs are read by pdf.js inside the WebView2 sandbox.
