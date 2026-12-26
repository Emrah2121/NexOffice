# Changelog

## 0.1.1 (2026-12-26)

- PDFs with many or large pictures no longer take gigabytes of memory.
- An open PDF no longer keeps the processor busy while nobody touches it.
- Fast scrolling through a PDF frees the pages it leaves behind.

## 0.1.0 (2026-12-26)

- Tauri 2, Svelte 5 and TypeScript project with tests, lint and formatting.
- `nex-core`: file validation, atomic saves, bounded packages, XML layer.
- `scripts/app-driver.mjs`: drives the real application for end-to-end tests.
- Design tokens, light and dark themes, components, custom title bar, tabs, command search.
- File management: open, save, recent and pinned files, drag and drop, crash recovery, protection against overwriting outside changes.
- Writer: styles, lists, tables, images, headers and footers, find and replace, templates, DOCX and TXT, PDF export.
- Sheets: formula engine, grid for large sheets, formats, sort, filter, frozen panes, charts, templates, printing, XLSX, ODS and CSV.
- Slides: slides with thumbnails, text, shapes, pictures, themes, layouts, backgrounds, full-screen show, templates, PDF export, PPTX.
- PDF reader: thumbnails, contents, search, text selection, links, passwords, rotation, printing, print preview for every editor.
- Measured start time and memory; less memory for PDFs (`PERFORMANCE.md`).
- Ctrl+Tab works from every editor, also while typing in a cell or with a slide object selected.
- Tests with damaged files and with macros. Numbers that overflow no longer make a document impossible to save.
- The window cannot be led away from NexOffice. Saving keeps a file's Windows permissions, creation time and origin mark.
- Installer for the current user with "Open with" entries, shortcuts and clean removal. Licences of all libraries included.
- Two fingers on a touchpad zoom every document, around the point under the pointer. Zooming long documents is smooth.
- The pointer turns into a hand over links, with a hint to use Ctrl+click. Ctrl+click opens links on slides too.
- After a dialog closes, typing goes on where it was.
- The pointer is a hand over every button, tab, list entry, menu and switch.
- Saving or closing a workbook right after typing, or while a cell is still open, no longer misses that cell.
- New logo on the app, its window, the installer and the shortcuts. The icon is the white mark on orange; `scripts/icons.mjs` draws every size from `docs/brand/icon.svg` and `icon-small.svg`.
