# Opens files in Microsoft Office or WPS Office and reports what it sees.
# Microsoft Office needs a valid licence for this; without one it refuses automation.
# The suite is started hidden and files are opened read-only with macros disabled.
[CmdletBinding(PositionalBinding = $false)]
param(
    [ValidateSet('Microsoft', 'WPS')][string]$Suite = 'WPS',
    [Parameter(Mandatory, Position = 0, ValueFromRemainingArguments)][string[]]$Files
)
$ErrorActionPreference = 'Stop'
$failed = 0
. (Join-Path $PSScriptRoot 'office.ps1')
try {
    foreach ($file in $Files) {
        $path = (Resolve-Path $file).Path
        try {
            $info = switch -Regex ($path) {
                '\.docx$' {
                    $d = (Get-OfficeApp Word).Documents.Open($path, $false, $true, $false)
                    "paragraphs=$($d.Paragraphs.Count) tables=$($d.Tables.Count) images=$($d.InlineShapes.Count) lists=$($d.Lists.Count) pages=$($d.ComputeStatistics(2)) footnotes=$($d.Footnotes.Count) links=$($d.Hyperlinks.Count) header='$($d.Sections.Item($d.Sections.Count).Headers.Item(1).Range.Text.Trim())'"
                    if (-not $keepOpen) { $d.Close(0) }
                }
                '\.(xlsx|ods)$' {
                    $b = (Get-OfficeApp Excel).Workbooks.Open($path, 0, $true)
                    $sheets = foreach ($w in $b.Worksheets) { "$($w.Name)[$($w.UsedRange.Address($false, $false)) charts=$($w.ChartObjects().Count)]" }
                    (Get-OfficeApp Excel).CalculateFull()
                    $errors = 0
                    foreach ($w in $b.Worksheets) { foreach ($c in $w.UsedRange.Cells) { if ($c.HasFormula -and $c.Text -like '#*') { $errors++ } } }
                    "$($sheets -join ' ') formula_errors=$errors names=$($b.Names.Count)"
                    $b.Close($false)
                }
                '\.pptx$' {
                    $p = (Get-OfficeApp PowerPoint).Presentations.Open($path, -1, 0, 0)
                    $slides = foreach ($s in $p.Slides) { "$($s.SlideIndex):$($s.Shapes.Count)" }
                    "slides=$($p.Slides.Count) shapes=[$($slides -join ' ')]"
                    $p.Close()
                }
                default { throw 'unsupported extension' }
            }
            "OK   $(Split-Path $path -Leaf)  $info"
        } catch {
            $failed++
            "FAIL $(Split-Path $path -Leaf)  $($_.Exception.Message)"
        }
    }
} finally { Close-OfficeApps }
exit $failed
