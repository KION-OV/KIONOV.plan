# QA-05 · Großmodelle und Dauerbetrieb. Läuft lokal, ohne Netzwerk.
# Die EXE wird in die Ablage kopiert, damit parallele Builds das Programm nicht
# ersetzen. Rohdaten und die Punktdatei mit 100 Millionen Punkten bleiben in der
# Ablage außerhalb des Repositorys. Ins Repository gehört nur die Auswertung.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Programm,
    [Parameter(Mandatory)][string]$Ablage,
    [double]$Minuten = 10,
    [double]$Sekunden = 60,
    [int]$Takt = 30,
    [string]$Szenarien = '',
    [switch]$OhneKi,
    [switch]$OhneRekonstruktion
)
$ErrorActionPreference = 'Stop'
$quelle = (Resolve-Path -LiteralPath $Programm).Path
if ([IO.Path]::GetExtension($quelle) -ne '.exe') { throw 'Eine EXE angeben.' }
New-Item -ItemType Directory -Force -Path $Ablage | Out-Null
$Ablage = (Resolve-Path -LiteralPath $Ablage).Path
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
if ($Ablage.StartsWith($repo, [StringComparison]::OrdinalIgnoreCase)) { throw 'Die Ablage muss außerhalb des Quellprojekts liegen.' }
$laufwerk = (Get-Item -LiteralPath $Ablage).PSDrive
if ($laufwerk.Free -lt 10GB) { throw "Weniger als 10 GB frei auf $($laufwerk.Name):." }
$exe = Join-Path $Ablage 'KIONOV-plan-QA05.exe'
Copy-Item -LiteralPath $quelle -Destination $exe -Force
$sha = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
$argumente = @('--qa05', "--qa05-minuten=$Minuten", "--qa05-sekunden=$Sekunden", "--qa05-ablage=$Ablage")
if ($Szenarien) { $argumente += "--qa05-szenarien=$Szenarien" }
if ($OhneKi) { $argumente += '--qa05-ohne-ki' }
if ($OhneRekonstruktion) { $argumente += '--qa05-ohne-rekonstruktion' }
$vorher = @(Get-ChildItem -LiteralPath $Ablage -Directory | ForEach-Object Name)
$beginn = Get-Date
$p = Start-Process -FilePath $exe -ArgumentList $argumente -WorkingDirectory $Ablage -WindowStyle Hidden -PassThru
$dir = $null
for ($i = 0; $i -lt 120 -and -not $dir; $i++) {
    Start-Sleep -Milliseconds 500
    $dir = Get-ChildItem -LiteralPath $Ablage -Directory | Where-Object { $_.Name -notin $vorher -and (Test-Path -LiteralPath (Join-Path $_.FullName 'Abschnitte.csv')) } | Select-Object -First 1
    if ($p.HasExited) { break }
}
if (-not $dir) { throw "Kein Messordner. Exitcode $($p.ExitCode)" }
$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1)
$os = Get-CimInstance Win32_OperatingSystem
[ordered]@{
    programm_sha256 = $sha
    argumente       = $argumente
    beginn          = $beginn.ToString('o')
    prozessor       = $cpu.Name.Trim()
    logische_kerne  = $cpu.NumberOfLogicalProcessors
    arbeitsspeicher_gib = [Math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1)
    windows         = $os.Version
    grafik          = @(Get-CimInstance Win32_VideoController | ForEach-Object { "$($_.Name) · Treiber $($_.DriverVersion) · $($_.CurrentRefreshRate) Hz · $($_.CurrentHorizontalResolution) × $($_.CurrentVerticalResolution)" })
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $dir.FullName 'Herkunft.json') -Encoding utf8
$log = Join-Path $dir.FullName 'Rechner.csv'
'Sekunden;CPU_gesamt_Prozent;Frei_MiB;CAD_Arbeitssatz_MiB;CAD_Privat_MiB;CAD_CPU_s;KI_Arbeitssatz_MiB;KI_CPU_s' | Set-Content -LiteralPath $log -Encoding utf8
while (-not $p.WaitForExit($Takt * 1000)) {
    $p.Refresh()
    $m = Get-CimInstance Win32_OperatingSystem -Property FreePhysicalMemory
    $last = Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -Property PercentProcessorTime -ErrorAction SilentlyContinue
    $ki = Get-CimInstance Win32_Process -Filter "Name='llama-server.exe' AND ParentProcessId=$($p.Id)" -ErrorAction SilentlyContinue | Select-Object -First 1
    $kiProc = if ($ki) { Get-Process -Id $ki.ProcessId -ErrorAction SilentlyContinue }
    $zeile = @(
        [int]((Get-Date) - $beginn).TotalSeconds,
        $last.PercentProcessorTime,
        [int]($m.FreePhysicalMemory / 1024),
        [int]($p.WorkingSet64 / 1MB),
        [int]($p.PrivateMemorySize64 / 1MB),
        [Math]::Round($p.TotalProcessorTime.TotalSeconds, 1),
        $(if ($kiProc) { [int]($kiProc.WorkingSet64 / 1MB) } else { '' }),
        $(if ($kiProc) { [Math]::Round($kiProc.TotalProcessorTime.TotalSeconds, 1) } else { '' })
    )
    ($zeile -join ';') | Add-Content -LiteralPath $log -Encoding utf8
}
"Exitcode $($p.ExitCode) · $($dir.FullName)"
if ($p.ExitCode -ne 0) { Get-Content -LiteralPath (Join-Path $dir.FullName 'Fehler.txt') -ErrorAction SilentlyContinue; exit 1 }
