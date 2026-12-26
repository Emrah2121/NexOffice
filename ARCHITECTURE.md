# Architecture

NexOffice is a Tauri 2 desktop application: a Rust core, a Svelte 5 interface in WebView2, and one Rust crate per document type.

```
src (Svelte, TypeScript)          interface, Writer and Slides editing state
  | typed IPC (src/lib/ipc.ts)
src-tauri                         commands, sessions, SQLite, dialogs, printing
  |
crates/nex-writer  nex-sheets  nex-slides     models and format adapters
  |
crates/nex-core                   file validation, atomic saves, packages, XML
```

## Decisions

### Document engines
Options considered. The size and RAM remarks for engines we did not adopt are general knowledge of those products, **not benchmarks made here**.

| Option | Fits | Against | Decision |
|---|---|---|---|
| LibreOffice (LOK or headless) | Broadest compatibility | Hundreds of MB on disk, heavy RAM, slow start, own interface | Not used. Fails the low-memory goal |
| ONLYOFFICE / Collabora | Strong fidelity | Server-style deployment, AGPL or MPL, heavy | Not used |
| `docx-rs`, `umya-spreadsheet`, `rust_xlsxwriter`, `calamine` | Permissive licences, small | Read into, or write from, their own model, so content outside that model is lost or cannot be read back | Not used |
| Own adapters over `quick-xml` and `zip` | Patch the original package, so unknown content survives; small; fast | More code to own; layout and rare features are our job | **Used** for DOCX, XLSX, PPTX, ODS |
| ProseMirror (MIT) | Mature editing model with undo and tables, small | Layout is continuous rather than paginated | **Used** for Writer editing |
| PDFium | Fast, accurate | Extra native binary to ship and update | Not used; possible later replacement |
| `pdfjs-dist` (Apache-2.0) | Text layer and search; runs inside the WebView2 sandbox; loaded only when needed | More RAM than PDFium on large files | **Used** for viewing |
| WebView2 `PrintToPdf` | Already present; real text and fonts | Windows only | **Used** for PDF export |

### Preservation
An opened Office file keeps its original package in Rust. Saving rewrites only the parts NexOffice edits. Unknown XML inside those parts is carried through the model as opaque fragments and written back.

### State ownership
Workbooks, packages, images and permissions live in Rust. The interface holds only the open document's editing state. Images are served by id through the `nexmedia` protocol.

### Sheets
The whole workbook stays in Rust. The interface asks for the cells of the visible area in blocks and paints them on a canvas, so memory in the webview does not grow with the sheet. Edits are commands sent to Rust, which recalculates only dependent formulas. Printing lays the used range out as pages of positioned text.

### Slides
Rust reads a presentation into a scene: slides hold ordered objects in points, and layouts hold the inherited places and styles. The interface edits that scene, and the same component draws the canvas, the thumbnails, the show and the printed pages. Every object remembers where it came from in the original file, so saving patches that XML. Things NexOffice cannot edit are drawn from simplified children and written back untouched.

### PDF
`pdfjs-dist` runs in its own worker and loads with the first PDF. The file is read in ranges from Rust through `nexmedia`, so a large file is never in memory as a whole. If another program changes the file, Rust refuses further ranges and the reader offers to open it again. Character maps, fonts and image decoders are bundled; the script engine is left out. `src/styles/pdf.css` holds the few rules needed from pdf.js instead of its whole stylesheet.

### File access
The webview has no filesystem permission. Rust grants individual paths when they come from a native dialog, the recent list, drag and drop, or the command line.

## Dependencies
Rust: `tauri` with the dialog, opener and single-instance plugins, `rusqlite` (bundled SQLite), `quick-xml`, `zip`, `serde`, `thiserror`, `tempfile`, `imbl` (persistent maps, so that an undo step of a large workbook is cheap). MIT or Apache-2.0, `imbl` MPL-2.0.
Frontend at run time: `svelte`, `@tauri-apps/api`, `prosemirror-*`, `pdfjs-dist`, `@lucide/svelte`. MIT, Apache-2.0 or ISC.
