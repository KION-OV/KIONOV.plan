# Lokale Messung auf synthetischen Modellen. Kein Netzwerkzugriff.
param([string]$Version = '0.9')
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
$exe = Join-Path $root "KIONOV-plan-$Version.exe"
if ($Version -notmatch '^\d+\.\d+(\.\d+)?$' -or !(Test-Path -LiteralPath $exe -PathType Leaf)){throw 'Version prüfen.'}
$cpu = (Get-ItemProperty -LiteralPath 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0' -Name 'ProcessorNameString').ProcessorNameString
$system = [System.Environment]::OSVersion.Version
$sha=(Get-FileHash -LiteralPath $exe).Hash
$lines=@("# CAD NG $Version · Leistung im Entwurf", "", "$cpu · $([Environment]::ProcessorCount) logische Prozessoren · Windows $system · x64", "", "SHA-256 $sha","","Pro Ebene vier Außenwände und jeder zehnte weitere Eintrag ein Leuchtenpunkt, die übrigen Objekte sind Zeichnungslinien. Bei 50.000 Objekten verteilen sich fünf Geschosse auf dasselbe Projekt. Die aktive Ebene enthält dann 10.000 Objekte. Der IFC-Export enthält die Modellprodukte. Reine Hilfslinien bleiben im CAD.","","Je Verfahren ein Warmlauf vor den Messungen. Die Navigation umfasst die CPU-Tessellierung ohne Display. Die Änderung umfasst auch die Rücknahme. Die letzte Spalte enthält den höchsten Arbeitsspeicher des gesamten Prozesses. Die lokalen Vorgänge werden unabhängig von einer physischen Eingabe gemessen.","","| Objekte | aktiv | Vorgang | Läufe | Median ms | P95 ms | Spitze MiB |","| ---: | ---: | --- | ---: | ---: | ---: | ---: |")
function Measure-CadSample([int]$Size,[string]$Comment) {
    $proc = Start-Process -FilePath $exe -ArgumentList "--messung=$Size" -WorkingDirectory $root -WindowStyle Hidden -PassThru
    [long]$peak=0
    while(!$proc.HasExited){
        $proc.Refresh()
        if(!$proc.HasExited){$peak=[Math]::Max($peak,[long]$proc.PeakWorkingSet64)}
        Start-Sleep -Milliseconds 35
    }
    $proc.WaitForExit()
    if($proc.ExitCode -ne 0){throw "Messung $Size wurde mit $($proc.ExitCode) beendet."}
    $f=Join-Path $PSScriptRoot "$Size.json"
    $result=Get-Content -LiteralPath $f -Raw -Encoding utf8 | ConvertFrom-Json
    if($Comment){Copy-Item -LiteralPath $f -Destination (Join-Path $PSScriptRoot '10000-parallel.json') -Force}
    foreach($r in $result.messungen){
        $err = $r.fehler -join ' '
        "| $Size | $($result.aktive_ebene) | $($r.vorgang)$Comment $err | $($r.laeufe) | $($r.median_ms) | $($r.p95_ms) | $([Math]::Round($peak/1MB,1)) |"
    }
}
foreach($amount in 1000,50000,10000) {
    $lines+=Measure-CadSample $amount ''
    $lines|Set-Content -LiteralPath (Join-Path $PSScriptRoot 'Messung.md') -Encoding utf8
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '10000.json') -Destination (Join-Path $PSScriptRoot '10000-solo.json') -Force
$timer=[System.Diagnostics.Stopwatch]::StartNew()
$job=Start-Process -FilePath $exe -ArgumentList '--anschluss-ki' -WorkingDirectory $root -WindowStyle Hidden -PassThru
Start-Sleep -Milliseconds 1800
$lines+=Measure-CadSample 10000 ' · parallel'
$still=!$job.HasExited
$job.WaitForExit()
$timer.Stop()
$lines+=@("", "Der parallele Lauf startet 1,8 Sekunden nach einem separaten, lokalen CAD-Prozess für die Detaillierung von F-21. Die Messung bildet den gleichzeitigen Ressourcenbedarf zweier Prozesse ab. Der Modellprozess zählt nicht zur Speicherangabe des CAD-Messprozesses.", "", "KI-Prozess beim Ende des CAD-Messlaufs noch aktiv = $still. Exitcode $($job.ExitCode). Dauer einschließlich Modellstart und Testkorrektur $([Math]::Round($timer.Elapsed.TotalSeconds,2)) Sekunden. [Auftrag und Ergebnis](../Architektur-KI.txt)", "", "Die Zielmarke für direkte Zeichenaktionen bei 10.000 Objekten liegt bei 100 ms. Laden und IFC sind getrennte Vorgänge. Der Versuch gilt nur für die angegebene Modellmischung auf diesem PC.")
$lines|Set-Content -LiteralPath (Join-Path $PSScriptRoot 'Messung.md') -Encoding utf8
$lines | Select-Object -Last 11
if($job.ExitCode -ne 0){throw 'KI-Gegenprobe fehlgeschlagen.'}
