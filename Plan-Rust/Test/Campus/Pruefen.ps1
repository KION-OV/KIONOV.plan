# Eingaben und Ergebnisse unter Test/Campus sind synthetische Testdateien.
# Ohne -Neu nur bestehende Belege vergleichen. -Neu erzeugt die Testdateien erneut.
param([switch]$Neu,[switch]$MitModell)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$exe=Join-Path $root 'KIONOV-plan-0.9.2.exe'
function Invoke-BueroProbe([string]$name) {
    $proc=Start-Process -FilePath $exe -WorkingDirectory $root -ArgumentList "--campus-test=$name" -WindowStyle Hidden -PassThru
    $peak=0.0
    while(!$proc.WaitForExit(35)){
        $proc.Refresh()
        if(!$proc.HasExited){$peak=[Math]::Max([double]$peak,[double]$proc.PeakWorkingSet64)}
    }
    if($proc.ExitCode -ne 0){throw "Fehler in $name. Details im JSON oder in Letzter-Fehler.txt."}
    [Math]::Round($peak/1MB,1).ToString([cultureinfo]::InvariantCulture) | Set-Content -LiteralPath (Join-Path $PSScriptRoot "$name-peak.txt") -Encoding ascii
}
$expected=@{
    klein=@(688,2,50,1440.5004)
    mittel=@(10176,4,366,10832.9292)
    gross=@(54144,8,972,28900.7784)
    xxl=@(107904,8,1932,57840.4584)
}
foreach($n in 'klein','mittel','gross','xxl'){
    if($Neu){Invoke-BueroProbe $n}
    $r=Get-Content -LiteralPath (Join-Path $PSScriptRoot "$n.json") -Raw -Encoding utf8|ConvertFrom-Json
    $file=Get-Item -LiteralPath (Join-Path $PSScriptRoot "Bueropark-$n.json")
    $target=$expected[$n]
    if(!$r.vollstaendig -or !$r.erneut_geoeffnet -or $r.objekte -ne $target[0] -or $r.geschosse_geprueft.Count -ne $target[1] -or $r.bytes -ne $file.Length -or $r.version -ne '0.9.2'){throw "Projektfehler $n"}
    foreach($floor in $r.geschosse_geprueft){
        if(!$floor.ok -or $floor.raeume -ne $target[2] -or [math]::Abs($floor.flaeche_m2-$target[3]) -gt 0.00001){throw "Flaechenabweichung $n Geschoss $($floor.ebene)"}
    }
    if($r.messungen.Count -ne 7){throw "Messreihe unvollstaendig $n"}
    foreach($m in $r.messungen){
        if($m.fehler.Count -ne 0 -or $m.laeufe -lt 5 -or $m.p95_ms -lt $m.median_ms){throw "Fehler in $n $($m.vorgang)"}
    }
    "$n OK - $($r.objekte) Objekte, $($r.geschosse*$r.raeume_ist_aktiv) Raeume"
}
if($MitModell){
    if($Neu){Invoke-BueroProbe 'ki'}
    $r=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'ki.json') -Raw -Encoding utf8|ConvertFrom-Json
    if(!$r.ok -or $r.faelle.Count -ne 3 -or $r.gesamt -ne $expected.xxl[0] -or $r.version -ne '0.9.2'){throw 'Modellprobe unvollstaendig'}
    foreach($f in $r.faelle){if($f.fehler -or $f.bilder -lt 1 -or $f.objekte_im_kontext -gt 24){throw 'KI-Pruefung fehlgeschlagen'}}
    if($r.faelle[0].entscheidung -notlike 'Verworfen*' -or $r.faelle[1].entscheidung -notlike '*175 mm*' -or $r.faelle[2].konflikt -notlike '*inzwischen*'){throw 'Entscheidungen unvollstaendig'}
    'Drei lokale Modellauftraege OK'
}
Get-FileHash -LiteralPath $exe -Algorithm SHA256|Select-Object -ExpandProperty Hash
