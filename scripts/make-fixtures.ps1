# Creates test fixtures with Microsoft Office or WPS Office. Run by hand; results are committed.
param([ValidateSet('Microsoft', 'WPS')][string]$Suite = 'WPS', [string]$Out = (Join-Path $PSScriptRoot '..\tests\fixtures'), [string[]]$Kinds = @('word', 'excel', 'powerpoint'))
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'office.ps1')
$names = if ($Suite -eq 'WPS') { 'wps-report', 'wps-sales', 'wps-launch' } else { 'word-report', 'excel-sales', 'powerpoint-launch' }
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
Add-Type -AssemblyName System.Drawing
$png = Join-Path $env:TEMP "nex-fixture-$PID.png"
$bmp = New-Object System.Drawing.Bitmap 160, 90
$g = [System.Drawing.Graphics]::FromImage($bmp); $g.Clear([System.Drawing.Color]::SteelBlue); $g.Dispose()
$bmp.Save($png); $bmp.Dispose()

if ($Kinds -contains 'word') {
    $word = Get-OfficeApp Word
    try {
        $word.Visible = $false; $word.DisplayAlerts = 0
        $d = $word.Documents.Add()
        $s = $word.Selection
        $s.Style = $d.Styles.Item(-2); $s.TypeText('Quarterly report'); $s.TypeParagraph()
        $s.Style = $d.Styles.Item(-1); $s.TypeText('Plain, '); $s.Font.Bold = 1; $s.TypeText('bold'); $s.Font.Bold = 0
        $s.TypeText(' and '); $s.Font.Italic = 1; $s.Font.Color = 255; $s.TypeText('red italic'); $s.Font.Italic = 0; $s.Font.Color = -16777216
        $s.TypeText('.'); $s.TypeParagraph()
        foreach ($item in 'First', 'Second', 'One', 'Two') { $s.TypeText($item); $s.TypeParagraph() }
        $t = $d.Tables.Add($s.Range, 3, 3); $t.Style = 'Table Grid'
        for ($r = 1; $r -le 3; $r++) { for ($c = 1; $c -le 3; $c++) { $t.Cell($r, $c).Range.Text = "R${r}C$c" } }
        $t.Cell(1, 1).Merge($t.Cell(1, 2)); $t.Cell(2, 3).Merge($t.Cell(3, 3))
        [void]$s.EndKey(6); $s.TypeParagraph()
        [void]$s.InlineShapes.AddPicture($png); $s.TypeParagraph()
        [void]$d.Hyperlinks.Add($s.Range, 'https://example.com/', '', '', 'Example link'); [void]$s.EndKey(6); $s.TypeParagraph()
        $d.Range($d.Paragraphs.Item(3).Range.Start, $d.Paragraphs.Item(4).Range.End).ListFormat.ApplyBulletDefault()
        $d.Range($d.Paragraphs.Item(5).Range.Start, $d.Paragraphs.Item(6).Range.End).ListFormat.ApplyNumberDefault()
        # Added last: it moves the selection into the footnote.
        [void]$d.Footnotes.Add($d.Paragraphs.Item(2).Range.Words.Item(1), [ref][Type]::Missing, [ref]'A footnote')
        $sec = $d.Sections.Item(1)
        $sec.Headers.Item(1).Range.Text = 'Header text'
        [void]$sec.Footers.Item(1).PageNumbers.Add(1)
        $d.RemovePersonalInformation = $true; $d.SaveAs2((Join-Path $Out "$($names[0]).docx"), 16)
        $d.Close(0)
    } finally { Close-OfficeApps }
    'word done'
}
if ($Kinds -contains 'excel') {
    $excel = Get-OfficeApp Excel
    try {
        $excel.Visible = $false; $excel.DisplayAlerts = $false
        $b = $excel.Workbooks.Add(); $w = $b.Worksheets.Item(1); $w.Name = 'Sales'
        $rows = @(@('Region', 'Units', 'Price', 'Total', 'Date'), @('North', 10, 2.5, '=B2*C2', '2026-01-05'), @('South', 7, 3.25, '=B3*C3', '2026-02-10'), @('East', 12, 1.1, '=B4*C4', '2026-03-15'))
        for ($r = 0; $r -lt $rows.Count; $r++) { for ($c = 0; $c -lt 5; $c++) { $w.Cells.Item($r + 1, $c + 1).Formula = [string]$rows[$r][$c] } }
        $w.Range('A5').Value2 = 'Sum'; $w.Range('D5').Formula = '=SUM(D2:D4)'; $w.Range('B5').Formula = '=IF(SUM(B2:B4)>20,"High","Low")'
        $w.Range('C5').Formula = '=VLOOKUP("South",A2:C4,3,FALSE)'
        $w.Range('A1:E1').Font.Bold = $true; $w.Range('A1:E1').Interior.Color = 0xF7EBDD
        $w.Range('C2:D5').NumberFormat = '#,##0.00'; $w.Range('E2:E4').NumberFormat = 'yyyy-mm-dd'
        $w.Range('A7:C7').Merge(); $w.Range('A7').Value2 = 'Merged'
        [void]$w.Range('B2:B4').FormatConditions.AddColorScale(2)
        $w.Columns.Item(1).ColumnWidth = 18
        $w.Activate(); $excel.ActiveWindow.SplitRow = 1; $excel.ActiveWindow.FreezePanes = $true
        $chart = $w.Shapes.AddChart2(201, 51, 330, 20, 360, 220).Chart; $chart.SetSourceData($w.Range('A1:B4'))
        $w2 = $b.Worksheets.Add([Type]::Missing, $w); $w2.Name = 'Notes 2'; $w2.Range('A1').Formula = "=Sales!D5*2"
        [void]$b.Names.Add('Rate', '=Sales!$C$2')
        $b.RemovePersonalInformation = $true; $b.SaveAs((Join-Path $Out "$($names[1]).xlsx"), 51); $b.Close($false)
    } finally { Close-OfficeApps }
    'excel done'
}
if ($Kinds -contains 'powerpoint') {
    $pp = Get-OfficeApp PowerPoint
    try {
        $p = $pp.Presentations.Add(0)
        $s1 = $p.Slides.Add(1, 1); $s1.Shapes.Item(1).TextFrame.TextRange.Text = 'Launch plan'; $s1.Shapes.Item(2).TextFrame.TextRange.Text = 'Team update'
        $s2 = $p.Slides.Add(2, 2); $s2.Shapes.Item(1).TextFrame.TextRange.Text = 'Goals'; $s2.Shapes.Item(2).TextFrame.TextRange.Text = "First goal`rSecond goal"
        $s3 = $p.Slides.Add(3, 12); $r = $s3.Shapes.AddShape(1, 60, 60, 200, 100); $r.Fill.ForeColor.RGB = 0x3366CC; $r.TextFrame.TextRange.Text = 'Box'
        [void]$s3.Shapes.AddShape(9, 320, 60, 120, 120); [void]$s3.Shapes.AddPicture($png, 0, -1, 60, 220, 160, 90)
        [void]$s3.Shapes.AddTable(2, 2, 320, 220, 300, 80); $s3.NotesPage.Shapes.Placeholders.Item(2).TextFrame.TextRange.Text = 'Speaker note'
        $s3.FollowMasterBackground = 0; $s3.Background.Fill.ForeColor.RGB = 0xE0F0FF
        $p.RemovePersonalInformation = -1; $p.SaveAs((Join-Path $Out "$($names[2]).pptx"), 24); $p.Close()
    } finally { Close-OfficeApps }
    'powerpoint done'
}
Remove-Item $png
