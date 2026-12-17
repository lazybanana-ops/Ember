param(
    [int]$EmberId,
    [ValidateRange(0, 600)][int]$WarmupSeconds = 60,
    [ValidateRange(1, 3600)][int]$DurationSeconds = 300
)

$ErrorActionPreference = 'Stop'
if (!$EmberId) {
    $instances = @(Get-Process -Name ember)
    if ($instances.Count -ne 1) { throw 'Specify -EmberId for one release instance.' }
    $EmberId = $instances[0].Id
}

function Get-IslandSample {
    # Include every descendant even if a future feature starts another process.
    $processes = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,CreatingProcessID,WorkingSetPrivate,PercentProcessorTime,Timestamp_Sys100NS,Name
    $ids = @($EmberId)
    do {
        $children = @($processes | Where-Object {
            $_.IDProcess -gt 0 -and $_.CreatingProcessID -in $ids -and $_.IDProcess -notin $ids
        })
        $ids += @($children | ForEach-Object IDProcess)
    } while ($children.Count)
    $tree = @($processes | Where-Object IDProcess -In $ids)
    if ($EmberId -notin $tree.IDProcess) { throw 'Ember exited during sampling.' }
    $cpu = @{}
    foreach ($process in $tree) {
        $cpu[$process.IDProcess] = [long]$process.PercentProcessorTime
    }
    [pscustomobject]@{
        Ticks = [long]$tree[0].Timestamp_Sys100NS
        Cpu = $cpu
        Bytes = ($tree | Measure-Object WorkingSetPrivate -Sum).Sum
        Children = $tree.Count - 1
    }
}

Start-Sleep -Seconds $WarmupSeconds
$previous = Get-IslandSample
$samples = @($previous.Bytes)
$start = $previous.Ticks
$busy = 0L
$maxChildren = $previous.Children
do {
    Start-Sleep -Seconds 5
    $current = Get-IslandSample
    foreach ($key in $current.Cpu.Keys) {
        if ($previous.Cpu.ContainsKey($key)) {
            $busy += $current.Cpu[$key] - $previous.Cpu[$key]
        }
    }
    $samples += $current.Bytes
    $maxChildren = [math]::Max($maxChildren, $current.Children)
    $previous = $current
} while ($current.Ticks - $start -lt $DurationSeconds * 10000000L)

$memory = $samples | Measure-Object -Average -Maximum -Minimum
[pscustomobject]@{
    Samples = $samples.Count
    MaxChildProcesses = $maxChildren
    Below15MB = $memory.Maximum -lt 15000000
    MinBytes = $memory.Minimum
    AverageBytes = [math]::Round($memory.Average)
    PeakBytes = $memory.Maximum
    CpuPercent = [math]::Round(100 * $busy / ($current.Ticks - $start) / [Environment]::ProcessorCount, 4)
    Windows = (Get-CimInstance Win32_OperatingSystem).Caption
    Processor = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
}
