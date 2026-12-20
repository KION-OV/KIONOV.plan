# Windows. Jede Messung erzeugt einen eigenen Unterordner.
param(
    [ValidatePattern('^\d+\.\d+\.\d+(-[a-zA-Z0-9]+)*$')][string]$Version="0.9.9",
    [ValidateSet('XXL','Komplex','Beide')][string]$Modell='XXL',
    [ValidateSet('Frei','Markiert','Beide')][string]$Auswahl='Beide',
    [string]$Python="python"
)
$ErrorActionPreference="Stop"
$root=(Get-Item -LiteralPath (Join-Path $PSScriptRoot "..\..")).FullName
$app=Join-Path $root "KIONOV-plan-$Version.exe"
$sha=(Get-FileHash -LiteralPath $app -Algorithm SHA256).Hash
$base=$Version.Split('-')[0]
$py=Get-Command -Name $Python -CommandType Application -ErrorAction Stop|Select-Object -First 1
$qa=Join-Path $root 'target\scan-qa'
& $py.Source -I -B -X utf8 -c "import sys; sys.path.insert(0,sys.argv[1]); import cv2,numpy" $qa
if($LASTEXITCODE){throw "Python, OpenCV und NumPy werden fuer den Bildvergleich gebraucht."}
foreach($typ in 'XXL','Komplex'){
    if($Modell -ne 'Beide' -and $Modell -ne $typ){continue}
    foreach($wahl in 'Frei','Markiert'){
        if($Auswahl -ne 'Beide' -and $Auswahl -ne $wahl){continue}
        $mem=Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
        $schwelle=if($typ -eq 'XXL'){3200}else{5000}
        if($mem.FreeVirtualMemory -lt $schwelle*1024 -or $mem.FreePhysicalMemory -lt 1200*1024){throw "Zu wenig freier Speicher vor $typ $wahl."}
        if((Get-FileHash -LiteralPath $app -Algorithm SHA256).Hash -ne $sha){throw "Programmdatei gewechselt."}
        $filter="$base-$typ-$wahl-*"
        $alt=@(Get-ChildItem -LiteralPath $PSScriptRoot -Directory -Filter $filter|ForEach-Object Name)
        $arg=if($typ -eq 'XXL'){'--gpu-aenderung'}else{'--gpu-aenderung-komplex'}
        if($wahl -eq 'Markiert'){$arg+=' --gpu-markiert'}
        $at=Get-Date
        $proc=Start-Process -FilePath $app -ArgumentList $arg -WorkingDirectory $root -WindowStyle Hidden -PassThru
        $peak=0L
        while(!$proc.WaitForExit(250)){
            $proc.Refresh()
            if(!$proc.HasExited){$peak=[Math]::Max($peak,[long]$proc.PeakWorkingSet64)}
        }
        if($proc.ExitCode -ne 0){throw "$typ $wahl mit Fehlercode $($proc.ExitCode) beendet."}
        $neu=@(Get-ChildItem -LiteralPath $PSScriptRoot -Directory -Filter $filter|Where-Object {$alt -notcontains $_.Name})
        if($neu.Count -ne 1){throw "Neue Messung nicht eindeutig."}
        $d=$neu[0]
        $data=Get-Content -LiteralPath (Join-Path $d.FullName 'Messung.json') -Raw -Encoding utf8|ConvertFrom-Json
        if($data.ergebnis -ne 'abgeschlossen' -or $data.version -ne $base -or $peak -le 0 -or $data.auswahl -ne ($wahl -eq 'Markiert')){throw "Unvollstaendige oder unpassende Messung."}
        [pscustomobject]@{
            Stand=$Version
            EXE=$sha
            Modell=$typ
            Wahl=$wahl
            Aufruf=$arg
            PeakWorkingSet=$peak
            Start=$at.ToString('o')
            Ende=(Get-Date).ToString('o')
        }|ConvertTo-Json|Set-Content -Encoding utf8 -LiteralPath (Join-Path $d.FullName 'Herkunft.json')
        & $py.Source -I -B -X utf8 (Join-Path $PSScriptRoot 'Pruefen.py') $d.Name
        if($LASTEXITCODE){throw "Gegenprobe in $($d.Name) fehlgeschlagen."}
    }
}
