# Summen für den eigenen laufenden CAD-Leistungstest, keine Prozessliste, keine Nutzungsdaten
param([string]$Programm="Referenz-3",[string]$Ordner="Dauer",[int]$Takt=30)
$ErrorActionPreference="Stop"
if($Programm -notmatch '^[A-Za-z0-9.-]+$' -or $Ordner -notmatch '^[A-Za-z0-9-]+$' -or $Takt -lt 15){throw "Name oder Intervall prüfen."}
$root=Join-Path $PSScriptRoot $Ordner
$log=Join-Path $root "Rechner.csv"
$cad=Get-Process -Name $Programm -ErrorAction Stop | Where-Object { $_.Path -like "*\Plan-Rust\target\Messbuilds-*\$Programm.exe" } | Select-Object -First 1
if(!$cad){throw "Testprozess fehlt."}
if(Test-Path -LiteralPath $log){throw "Vorherige Messreihe vorhanden."}
"UTC;Sekunden_seit_Start;Frei_MiB;Zusage_frei_MiB;CPU_gesamt_Prozent;CAD_Speicher_MiB;CAD_Zusage_MiB;CAD_CPU_ms" | Set-Content -Encoding utf8 -LiteralPath $log
$start=$cad.StartTime
while(!$cad.HasExited -and ((Get-Date)-$start).TotalHours -lt 3){
    $cad.Refresh()
    $m=Get-CimInstance Win32_OperatingSystem -Property FreePhysicalMemory,FreeVirtualMemory
    $cpu=Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -Property PercentProcessorTime -ErrorAction SilentlyContinue
    if($cad.HasExited){break}
    $row=@([DateTime]::UtcNow.ToString("o"),[int]((Get-Date)-$start).TotalSeconds,[int]($m.FreePhysicalMemory/1024),[int]($m.FreeVirtualMemory/1024),$cpu.PercentProcessorTime,[int]($cad.WorkingSet64/1MB),[int]($cad.PrivateMemorySize64/1MB),[int64]$cad.TotalProcessorTime.TotalMilliseconds)
    ($row -join ";")|Add-Content -Encoding utf8 -LiteralPath $log
    if($cad.WaitForExit($Takt*1000)){break}
}
Get-Content -LiteralPath $log -Tail 2
