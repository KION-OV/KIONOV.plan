# Windows, lokales Arbeitsverzeichnis des Builds
param(
    [ValidateRange(1,65535)][int]$Reihe=41,
    [ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version="0.9.9",
    [ValidatePattern('^[A-Za-z0-9-]+$')][string]$Ausgabe="Baugrund"
)
$ErrorActionPreference='Stop'
$root=(Get-Item -LiteralPath "$PSScriptRoot\..\..").FullName
$app=Join-Path $root "KIONOV-plan-$Version-$Ausgabe.exe"
$sha=(Get-FileHash -LiteralPath $app -Algorithm SHA256).Hash
$name='{0}-{1:00}' -f $Version,$Reihe
$folder=Join-Path "$root\Test\GPU-02" $name
if(Test-Path -LiteralPath $folder){throw "Reihe $name ist belegt. Bitte eine freie Nummer mit -Reihe angeben."}
$null=New-Item -ItemType Directory -Path $folder
foreach($kind in 'Raum','Gesamt'){
    $mode=if($kind -eq 'Raum'){'--gpu-raum-komplex'}else{'--gpu-komplex'}
    foreach($conf in 'Netze'){
        if((Get-FileHash -LiteralPath $app).Hash -ne $sha){throw 'Programmdatei gewechselt.'}
        $mem=Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
        if($mem.FreeVirtualMemory -lt 4200*1024){throw 'Zu wenig freier Speicher fuer das Testmodell.'}
        $choice="$mode --instanzvergleich --messreihe=$Reihe"
        $out=Join-Path $folder "$kind\$conf"
        $at=Get-Date
        $proc=Start-Process -FilePath $app -ArgumentList $choice -WorkingDirectory $root -WindowStyle Hidden -PassThru -RedirectStandardError "$folder\$kind-$conf.log"
        $peak=0L
        while(!$proc.WaitForExit(300)){
            $proc.Refresh()
            if(!$proc.HasExited){$peak=[Math]::Max($peak,[long]$proc.PeakWorkingSet64)}
        }
        if($proc.ExitCode -ne 0){throw "$kind $conf mit Fehlercode $($proc.ExitCode) beendet."}
        $data=Get-Content -LiteralPath "$out\Messung.json" -Raw -Encoding utf8|ConvertFrom-Json
        if($data.stand -ne 'abgeschlossen' -or $data.version -ne $Version -or $peak -le 0){throw 'Unvollstaendige Messung.'}
        [pscustomobject]@{
            Stand=$Version
            EXE=$sha
            PeakWorkingSet=$peak
            Aufruf=$choice
            Zeit=$at.ToString('s')
            Laufzeit=((Get-Date)-$at).TotalSeconds
        }|ConvertTo-Json|Set-Content -LiteralPath "$out\Prozess.json" -Encoding UTF8
        Write-Output "$kind $conf abgeschlossen. Spitzenwert $([int]($peak/1MB)) MiB"
    }
}
Write-Output "Auswertung unter Plan-Rust mit python Test/GPU-04/Bildzeiten.py $name"
