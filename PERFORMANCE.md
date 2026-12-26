# Performance

Measured on 2026-12-26 with a release build: Intel Core i5-1334U, 16 GB RAM, Intel UHD Graphics, Windows 11 Pro, WebView2 159, window 1280 x 820 at 125 % scaling. Each document gets a fresh start of the program.

Memory is the sum over `nexoffice.exe` and all WebView2 processes it starts (7 in total), read 3.5 seconds after the document is ready. "Private working set" is what Task Manager shows. Most of it belongs to WebView2; NexOffice's own process is in the last column.

| Situation | Time | Private working set | Private bytes | Own process |
|---|---|---|---|---|
| Start, new profile | 449 ms | | | |
| Start, median of 5 | 416 ms | | | |
| Idle, home screen | | 113 MB | 176 MB | 4 MB |
| Writer, new document | 79 ms | 149 MB | 211 MB | 4 MB |
| Writer, 100 pages | 139 ms | 166 MB | 227 MB | 5 MB |
| Sheets, 10,000 cells | 92 ms | 153 MB | 215 MB | 6 MB |
| Sheets, 500,000 cells | 615 ms | 206 MB | 269 MB | 56 MB |
| Slides, 3 slides | 75 ms | 139 MB | 201 MB | 4 MB |
| Slides, 50 slides | | 191 MB | 256 MB | 4 MB |
| PDF, 500 pages, 48 MB | 277 ms | 267 MB | 378 MB | 4 MB |
| The same PDF after scrolling through 80 pages | | 292 MB | 402 MB | 4 MB |

Saving: 100 pages 100 ms, 500,000 cells 385 ms. Idle processor time: 79 ms in 8 seconds, all processes together.

## Targets
| Target | Result |
|---|---|
| Idle 100-180 MB | 113 MB |
| Simple Writer document 150-250 MB | 149 MB |
| Medium documents 200-350 MB | 139-292 MB |

Judged by private bytes, which also counts memory Windows has moved out, idle is at the upper end of its target and a PDF read at length (402 MB) is above the range for medium documents.

## What was changed because of measurements
- GPU rasterisation in WebView2 is off (`additionalBrowserArgs`). After scrolling through a 200-page PDF, the graphics process fell from 375 to 101 MB. The price is 5 to 14 MB more in most other situations. Wheel scrolling stayed at 60 frames per second in all four editors (median 16.7 ms, 95th percentile at most 17.2 ms).
- Pictures in PDFs stay out of graphics memory (`src/lib/pdf/source.ts`). pdf.js handed them over as graphics memory, which was not freed in time: 60 scanned pages (50 MB) took 2,950 MB of private bytes after opening and take 407 MB now. A 59-page catalogue with 900 pictures (10 MB) went from 1,270-1,970 MB while reading to 510-570 MB, and reaches 900 MB while zooming.
- The page list frees what a small picture needed as soon as it is drawn.
- The PDF reader frees pages far from view; pdf.js alone keeps ten. The neighbours of visible pages stay: pdf.js draws them in advance, and freeing them made it draw the same page again without end. With the catalogue open and untouched, that took 140 % of one core; now it takes none. Wheel scrolling went from 125 % to 42 % of one core.
- Reading 80 pages of the 500-page PDF: 495 MB before these changes, 292 MB after. Part of the gain on opening (339 to 267 MB) comes from the test file, which now has a page tree as real files do. A PDF with one flat list of all its pages is still read completely when it opens.

## Large workbooks
The Rust engine alone, 1,000,000 cells including 100,000 formulas (`cargo run --release -p nex-sheets --example measure`): enter 1.67 s, save 1.76 s, open 2.76 s, insert a row 0.85 s, sort 1.0 s.

## Repeat
```powershell
node scripts/build-e2e.mjs --release
node scripts/measure.mjs
```
Results move by about 10 MB between runs. The measured program differs from the released one only in answering file dialogs from a file. Slower computers and other scalings were not measured.
