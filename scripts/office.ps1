# Shared by the Office scripts: finds the requested suite and closes only what was started.
# The including script sets $Suite to 'Microsoft' or 'WPS'.
$apps = @{}
$started = @()
$keepOpen = $false
$exe = @{ Word = 'WINWORD.EXE'; Excel = 'EXCEL.EXE'; PowerPoint = 'POWERPNT.EXE' }
function Get-OfficeApp($name) {
    if ($apps[$name]) { return $apps[$name] }
    if ($Suite -eq 'Microsoft') {
        # WPS Office can register itself under Microsoft's automation names. A Microsoft program
        # that is already running for automation answers first, so start it directly.
        $path = (Get-ItemProperty "HKLM:\Software\Microsoft\Windows\CurrentVersion\App Paths\$($exe[$name])").'(default)'
        $script:started += Start-Process $path -ArgumentList '/automation' -WindowStyle Hidden -PassThru
        Start-Sleep -Seconds 4
    }
    $app = New-Object -ComObject "$name.Application"
    $actual = if ($app.Path -match 'WPS|Kingsoft') { 'WPS' } else { 'Microsoft' }
    if ($actual -ne $Suite) { $app.Quit(); throw "$name automation is answered by $actual, not $Suite" }
    $app.AutomationSecurity = 3
    if ($name -ne 'PowerPoint') { $app.Visible = $false }
    if ($name -eq 'Word') {
        $app.DisplayAlerts = 0
        # Hidden Word exits when its last document closes, so keep a blank one open.
        # Word without a valid licence cannot create one; it only opens files.
        try { [void]$app.Documents.Add() } catch { $script:keepOpen = $true }
    } elseif ($name -eq 'Excel') { $app.DisplayAlerts = $false }
    Write-Output "     $Suite $name $($app.Version) build $($app.Build)" | Out-Host
    $apps[$name] = $app
    $app
}
function Close-OfficeApps {
    foreach ($app in $apps.Values) {
        try { if ($app.Name -like '*Word*') { $app.Quit([ref]0) } else { $app.Quit() } } catch { Write-Verbose 'Already closed' }
    }
    foreach ($p in $started) { if (-not $p.WaitForExit(5000)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue } }
}
