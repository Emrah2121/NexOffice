# Prints the memory of a program and everything it started, in bytes: private working set
# (what Task Manager shows), committed private bytes, and processor time in milliseconds.
param([Parameter(Mandatory)][int]$Root)
$children = @{}
Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId | ForEach-Object {
    $children[[int]$_.ParentProcessId] += @([int]$_.ProcessId)
}
$ids = [System.Collections.Generic.HashSet[int]]::new()
$queue = [System.Collections.Generic.Queue[int]]::new()
$queue.Enqueue($Root)
while ($queue.Count) {
    $id = $queue.Dequeue()
    if ($ids.Add($id)) { foreach ($child in $children[$id]) { $queue.Enqueue($child) } }
}
$rows = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate, PrivateBytes, PercentProcessorTime, Name |
    Where-Object { $ids.Contains([int]$_.IDProcess) }
$set = ($rows | Measure-Object WorkingSetPrivate -Sum).Sum
$private = ($rows | Measure-Object PrivateBytes -Sum).Sum
$cpu = [math]::Round(($rows | Measure-Object PercentProcessorTime -Sum).Sum / 10000)
$own = ($rows | Where-Object { $_.IDProcess -eq $Root }).WorkingSetPrivate
"{""processes"":$($rows.Count),""workingSet"":$set,""privateBytes"":$private,""core"":$own,""cpu"":$cpu}"
