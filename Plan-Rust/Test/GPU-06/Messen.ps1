# Läuft lokal aus dem Projektordner. Die EXE muss ein dort gebautes CAD-Programm sein.
[CmdletBinding()]
param([string]$Programm="KIONOV-plan-0.9.7.exe")
$ErrorActionPreference="Stop"
$root=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../..")).Path
$file=(Resolve-Path -LiteralPath (Join-Path $root $Programm)).Path
if(-not $file.StartsWith($root+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase) -or [IO.Path]::GetExtension($file) -ne ".exe"){throw "Lokale EXE im CAD-Projekt auswählen."}
$before=@(Get-ChildItem -LiteralPath $PSScriptRoot -Directory | ForEach-Object Name)
$p=Start-Process -FilePath $file -ArgumentList "--wolken-test" -WindowStyle Hidden -WorkingDirectory $root -PassThru
$peak=0L
$priv=0L
$i=0
while(-not $p.WaitForExit(170)){
    $p.Refresh()
    if($p.HasExited){break}
    $peak=[Math]::Max($peak,$p.PeakWorkingSet64)
    $priv=[Math]::Max($priv,$p.PrivateMemorySize64)
    $i++
}
if($p.ExitCode -ne 0){throw "Die Anwendung hat die Punktprüfung mit $($p.ExitCode) beendet."}
$dir=@(Get-ChildItem -LiteralPath $PSScriptRoot -Directory|Where-Object {$_.Name -notin $before -and (Test-Path -LiteralPath (Join-Path $_.FullName "Messung.json"))})
if($dir.Count -ne 1){throw "Der neue Messlauf ist nicht eindeutig."}
[ordered]@{
    peak_working_set=$peak
    private_bytes_abgetastet=$priv
    abfragen=$i
    programm=(Get-FileHash -LiteralPath $file).Hash
}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $dir[0].FullName "Speicher.json") -Encoding utf8 -NoClobber
Write-Output $dir[0].FullName
