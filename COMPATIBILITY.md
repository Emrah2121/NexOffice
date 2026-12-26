# Compatibility

What NexOffice reads and writes, and what it cannot do. "Kept" means that the content is written back unchanged when the file is saved, even though NexOffice does not show it or cannot edit it.

## How this was checked
- **WPS Office 12.1** opens the original fixtures and the files NexOffice saved, and reports the same content for both (`scripts/office-verify.ps1`).
- **Microsoft Word 16** opened an original and a resaved DOCX identically once. The Microsoft 365 licence on the test computer has expired, so Word, Excel and PowerPoint could not be checked further.
- Every saved package passes our own structure check (relationships, content types, well-formed XML).
- The fixtures are few and were made with WPS. Files with unusual features may show problems that these checks did not reveal.

## Formats

| Format | Open | Save | Notes |
|---|---|---|---|
| DOCX, DOCM | yes | yes | Macros are kept and never run |
| TXT | yes | yes | UTF-8, UTF-16 and Windows-1252 are recognised |
| XLSX, XLSM | yes | yes | Macros are kept and never run |
| ODS | yes | yes | The file is rebuilt. See below. Not checked with another program |
| CSV | yes | yes | Separator and decimal comma are recognised and kept |
| PPTX, PPTM | yes | yes | Macros are kept and never run |
| PDF | view | copy | Every editor also exports to PDF |
| DOC, XLS, PPT | no | no | The old binary formats are refused with a clear message |

## Writer (DOCX)
Kept but not editable: footnotes and endnotes, fields, drawings and shapes, content controls, equations, comments, tracked changes. They appear as labelled placeholders or as their last text.

- The editor shows one continuous page. Page breaks are placed when printing or exporting.
- Footnote text is not included in the exported PDF.
- A table of contents is inserted without page numbers.
- Tracked changes cannot be accepted or rejected.
- Several sections, columns and different first pages are kept, but the export uses the last section's page.

## Slides (PPTX)
Shown and kept, but not editable inside: tables, charts, SmartArt, groups, equations and embedded objects. They can be moved, copied within the file and deleted.

Kept but not shown: speaker notes, transitions, animations, shadows and other effects, sound and video (a still picture is shown). Slides change without transitions in the show.

- Charts, SmartArt and pictures in the formats EMF, WMF, TIFF and SVG appear as labelled boxes where the file holds no picture that can be shown.
- Deleting an object that is part of an animation removes that slide's animations. The program says so.
- Hidden slides are skipped in the show, in print and in the PDF.
- Copying to another presentation works for text, shapes and pictures only.
- Letters and lines may be a few pixels away from other programs, because text is measured by a different engine.

## PDF
Pages, text selection, search, links, table of contents, comments (read only), password-protected files, rotation of the view and printing work.

- PDFs cannot be edited. Form fields show their values but cannot be filled in.
- Rotation changes only the view and the printout, not the file.
- JavaScript in PDFs never runs. Web links ask before they open in the browser. XFA forms are not shown.
- Printing sends pages as pictures at up to 200 dots per inch.
- Search finds nothing in scanned pages that hold no text.
- Checked with files made by NexOffice, by WPS Office and by our own test generator.

## Sheets (XLSX)
Kept but not shown: rotated text, outlines, hyperlinks, comments, conditional formatting, data validation, pivot tables, slicers, sparklines, protection (not enforced), print areas and print titles (not applied).

- Formulas with functions NexOffice cannot calculate, and array formulas, keep their text and last value. They do not update.
- Rows and columns cannot be inserted or deleted where that would damage a table or pivot table. The program says so and changes nothing.
- A chart that combines types is shown with its first type. Imported charts stay untouched until edited. Editing one rebuilds it, after a warning.
- Copying between two workbooks transfers text only.
- Typed numbers use a point as decimal sign. A decimal comma is only recognised in CSV files.

### ODS
Values, formulas, cell formats, sizes and merged cells are supported. Charts, frozen panes, filters, conditional formats and page settings are lost when saving. The program says so when it happens.

### CSV
One sheet, values only. The program warns when formulas, formatting, charts or other sheets are left out. Text in the file that looks like a formula stays text.
