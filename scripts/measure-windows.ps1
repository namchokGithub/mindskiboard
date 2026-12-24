# Measures CPU and memory of the MindsKiBoard that is already running. It asks
# you to set up each case, then reads process counters only. Does not launch,
# change or stop the app. About five minutes. Run it from the project folder:
#   powershell -ExecutionPolicy Bypass -File scripts/measure-windows.ps1
$ErrorActionPreference = 'Stop'

$name = 'mindskiboard'
$settle = 5
$found = @(Get-Process -Name $name -ErrorAction SilentlyContinue)
if ($found.Count -eq 0) { Write-Host 'Open target\release\mindskiboard.exe first.'; exit 1 }
if ($found.Count -gt 1) { Write-Host "More than one $name is running; exit all but one."; exit 1 }
$app = $found[0]
if ($app.Path -like '*\debug\*') { Write-Host 'This is a debug build; measure the release build.'; exit 1 }

$culture = [Globalization.CultureInfo]::InvariantCulture
$results = @()

function Measure-Case([string]$case, [int]$seconds, [bool]$idle, [string]$setup) {
    Write-Host ''
    Write-Host "== $case ($seconds s)"
    Write-Host $setup
    $answer = Read-Host 'Press Enter when ready, or s and Enter to skip'
    if ($answer -eq 's') { return }
    Write-Host "Starts in $settle s."
    Start-Sleep -Seconds $settle
    Write-Host 'Measuring.'
    $app.Refresh()
    if ($app.HasExited) { throw "$name has exited." }
    $before = $app.TotalProcessorTime.TotalSeconds
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $most = 0
    while ($watch.Elapsed.TotalSeconds -lt $seconds) {
        Start-Sleep -Seconds 2
        $app.Refresh()
        if ($app.HasExited) { throw "$name has exited." }
        $most = [Math]::Max($most, $app.WorkingSet64)
    }
    $app.Refresh()
    $cpu = ($app.TotalProcessorTime.TotalSeconds - $before) / $watch.Elapsed.TotalSeconds * 100
    $resident = $most / 1MB
    $private = $app.PrivateMemorySize64 / 1MB
    $verdict = '-'
    if ($idle) { $verdict = if ($cpu -lt 1 -and $resident -le 100) { 'ok' } else { 'OVER' } }
    $script:results += [string]::Format($culture,
        '| {0} | {1:F2}% | {2:F1} MiB | {3:F1} MiB | {4} |', $case, $cpu, $resident, $private, $verdict)
    [Console]::Beep()
    Write-Host 'Done.'
}

$still = 'Then do not touch the mouse or keyboard.'
$typing = 'Turn Remap on, click into an empty Notepad document, and type fast until the beep.'
Measure-Case 'Idle, visible' 60 $true "English, Key effect None, RGB off, keyboard visible. $still"
Measure-Case 'Idle, hidden' 60 $true "Hide the keyboard to the tray. $still"
Measure-Case 'Typing' 30 $false "Show the keyboard. $typing"
Measure-Case 'Typing, RGB and Glow' 30 $false "Turn on RGB lighting and Key effect Glow. $typing"
Measure-Case 'Idle after typing, RGB on' 60 $true "Keep RGB on. $still"
Measure-Case 'Idle, Japanese' 60 $true "Turn RGB off, choose Japanese and convert one word (nihongo, Space, Enter). $still"

$processor = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()
Write-Host ''
Write-Host "Windows $([Environment]::OSVersion.Version), $processor, $(Get-Date -Format 'yyyy-MM-dd')"
Write-Host 'CPU: average, 100% is one core. Resident: highest working set seen. Private: at'
Write-Host 'the end. Targets while idle: CPU < 1%, resident <= 100 MiB.'
Write-Host ''
Write-Host '| Case | CPU | Resident | Private | Target |'
Write-Host '|---|---|---|---|---|'
$results | ForEach-Object { Write-Host $_ }
