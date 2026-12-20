# Versioniertes, nur lokal entpackbares internes Prüfpaket.
param([string]$Version = '0.9.8')
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
if ($Version -notmatch '^\d+\.\d+(\.\d+)?$'){ throw 'Versionsnummer prüfen' }
$dir=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
Push-Location -LiteralPath $dir
try{
    $exe="KIONOV-plan-$Version.exe"
    $hash=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
    $relative="CAD-NG-$Version-"+$hash.Substring(0,10)
    $out=Join-Path $PSScriptRoot $relative
    if(Test-Path -LiteralPath $out){throw 'Dieser Build ist schon als Paket vorhanden.'}
    $temp=Join-Path $PSScriptRoot ("Entwurf-"+[Guid]::NewGuid().ToString('N'))
    $null=New-Item -ItemType Directory -Path $temp,(Join-Path $temp 'Lizenzen'),(Join-Path $temp 'Beispiele'),(Join-Path $temp 'Lokal')
    $env:RUSTUP_TOOLCHAIN='stable-x86_64-pc-windows-gnu'
    $meta=cargo metadata --format-version 1 --offline --locked --filter-platform x86_64-pc-windows-gnu|ConvertFrom-Json
    if($LASTEXITCODE){throw 'Abhängigkeitsliste fehlt.'}
    $inventory=foreach($crate in $meta.packages | Sort-Object name,version){
        if($crate.name -in @('kionov-plan','aufmasskern') -and !$crate.source){continue}
        $here=Split-Path -Parent $crate.manifest_path
        $matchesLocal=@(Get-ChildItem -LiteralPath $here -File|Where-Object {$_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE)([-._].*)?$'})
        $name="$($crate.name)-$($crate.version)"
        if ($matchesLocal.Count -gt 0){
            $licenseDir=Join-Path $temp "Lizenzen/$name"
            $null=New-Item -ItemType Directory -Path $licenseDir
            foreach($f in $matchesLocal){Copy-Item -LiteralPath $f.FullName -Destination $licenseDir}
        }
        [PSCustomObject]@{Bibliothek=$crate.name;Version=$crate.version;Lizenz=$crate.license;Texte=$matchesLocal.Count}
    }
    $inventory|Export-Csv -LiteralPath (Join-Path $temp 'Lizenzen/Bibliotheken.csv') -NoTypeInformation -Encoding utf8 -Delimiter ';'
    Copy-Item -LiteralPath 'assets/Inter-Lizenz.txt','assets/Montserrat-Lizenz.txt','assets/Lucide-Lizenz.txt' -Destination (Join-Path $temp 'Lizenzen')
    Copy-Item -LiteralPath $exe -Destination $temp
    Copy-Item -LiteralPath 'Test/Pilot' -Destination $temp -Recurse
    $guide = (Get-Content -LiteralPath 'Paket/Start.md' -Raw -Encoding UTF8) -replace 'KIONOV-plan-[0-9.]+\.exe',$exe
    Set-Content -LiteralPath (Join-Path $temp 'Start.md') -Value $guide -Encoding UTF8
    foreach($file in 'Architektur-Modell.json','Architektur-Umbau.json','Architektur-Dach.json','Architektur-Planbuch.json','Architektur-Planbuch-IT.pdf','Architektur-Planbuch-DE.pdf'){
        Copy-Item -LiteralPath (Join-Path 'Test' $file) -Destination (Join-Path $temp 'Beispiele')
    }
    if([version]$Version -ge [version]'0.9.5'){
        $house = 'Test/Wohnhaus/0.9.5-01'
        $checked = Get-Content -LiteralPath 'Test/Wohnhaus/0.9.5-01-Gegenprobe.json' -Raw -Encoding utf8 | ConvertFrom-Json
        foreach($file in 'Wohnhaus.kplan','Plan-WH-01-A-DE.pdf','Plan-WH-01-A-DE.ifc'){
            $field=$file.Split('.')[-1]+'_sha256'
            $source = Join-Path $house $file
            if((Get-FileHash -LiteralPath $source).Hash -ne $checked.$field){ throw "Beispieldatei verändert $file" }
            Copy-Item -LiteralPath $source -Destination (Join-Path $temp 'Beispiele')
        }
        foreach($field in 'Wohnhaus/Lesen','AUF-01/Feldbuch'){
            $content=Get-Content -LiteralPath ("Test/"+$field+".md") -Raw -Encoding utf8
            if($field -eq 'Wohnhaus/Lesen'){
                $content=($content -split '## Technische Kontrolle')[0].Replace('../AUF-01/Feldbuch.md','Feldbuch.md')
                $content+="[Modell öffnen](Wohnhaus.kplan) · [Pläne](Plan-WH-01-A-DE.pdf) · [Austauschmodell](Plan-WH-01-A-DE.ifc)"
            }else{
                $content=($content -split '\[Wohnhaus und Planunterlagen\]')[0]+'[Zurück zum Wohnhaus](Lesen.md)'
            }
            Set-Content -LiteralPath (Join-Path $temp ("Beispiele/"+$field.Split('/')[-1]+'.md')) -Value $content -Encoding utf8
        }
    }
    if([version]$Version -ge [version]'0.9.6'){
        $mobile = Join-Path $temp 'Mobil'
        $null = New-Item -ItemType Directory -Path $mobile
        Copy-Item -LiteralPath 'Mobil/Aufmass.html','Mobil/Format.md','Test/AUF-02/Referenz/Raum.kaufnahme','Test/AUF-02/Referenz/Chromium-Probe.kaufnahme' -Destination $mobile
        $summary = Get-Content -LiteralPath 'Mobil/Lesen.md' -Raw -Encoding utf8
        $summary = ($summary -split '## Entwicklung')[0].Replace('[Prüfprotokoll](../Test/AUF-02/Pruefbericht.md)','[Zum CAD-Modell](Aufnahmen.md)')
        Set-Content -LiteralPath (Join-Path $mobile 'Lesen.md') -Value $summary -Encoding utf8
        $demo = Get-Content -LiteralPath 'Test/KER-09/Aufnahmen.md' -Raw -Encoding utf8
        $demo = $demo.Replace('../AUF-02/Referenz/','').Replace('../../Mobil/Lesen.md','Lesen.md')
        Set-Content -LiteralPath (Join-Path $mobile 'Aufnahmen.md') -Value $demo -Encoding utf8
        foreach($file in 'Aufmass.html','Raum.kaufnahme','Chromium-Probe.kaufnahme'){
            $source = if($file -eq 'Aufmass.html'){'Mobil/Aufmass.html'}else{Join-Path 'Test/AUF-02/Referenz' $file}
            if((Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath (Join-Path $mobile $file)).Hash){throw "Prüfmuster verändert $file"}
        }
    }
    if([version]$Version -ge [version]'0.9.7'){
        $practice=Join-Path $temp 'Aufmass'
        $null=New-Item -ItemType Directory -Path $practice
        foreach($item in 'AUF-05/Kamera','AUF-06/Bildfolge','AUF-07/Raumtiefe','AUF-08/Ausgleich','AUF-09/Laserscans','GPU-06/Punktwolke','GPU-08/Einstieg','AUF-10/Tiefenkarte','AUF-10/Uebergaenge','AUF-11/Flaechen','KER-05/Wandtypen','KER-08/Vermessung'){
            $guide=Get-Content -LiteralPath ('Test/'+$item+'.md') -Raw -Encoding utf8
            $guide=$guide -replace '\]\(\.\./[A-Z]+-[0-9]+/','](' -replace '\]\(0\.9\.7/',']('
            $guide=$guide -replace '\[[^\]]+\]\(Pruefbericht\.md\) · ',''
            Set-Content -LiteralPath (Join-Path $practice ($item.Split('/')[-1]+'.md')) -Value $guide -Encoding UTF8
        }
        foreach($entry in 'AUF-05/Messfeld.svg','KER-08/0.9.7/Pass-und-Kontrollpunkte.csv','AUF-10/Punktliste.csv','KER-05/0.9.7-01/Wandtypen.kplan','AUF-06/Eingang/Rundgang.mp4'){
            $src=Join-Path 'Test' $entry
            $dest=Join-Path $practice (Split-Path -Leaf $src)
            Copy-Item -LiteralPath $src -Destination $dest
            if((Get-FileHash -LiteralPath $src).Hash -ne (Get-FileHash -LiteralPath $dest).Hash){throw "Beispiel verändert $src"}
        }
        if([version]$Version -ge [version]'0.9.8'){
            foreach($item in 'AUF-12/Bauteilquellen','AUF-14/Bestand','AUF-16/Masskontrolle','KER-06/Aenderungsfolgen'){
                $guide=Get-Content -LiteralPath ('Test/'+$item+'.md') -Raw -Encoding utf8
                $guide=$guide.Replace('../AUF-08/Pruefbericht.md','Ausgleich.md').Replace('../AUF-01/Feldbuch.md','../Beispiele/Feldbuch.md')
                $guide=$guide -replace '\]\(\.\./[A-Z]+-[0-9]+/','](' -replace '\]\(0\.9\.8-01/',']('
                $guide=$guide -replace '\[[^\]]+\]\(Pruefbericht\.md\) · ',''
                if($item -eq 'KER-06/Aenderungsfolgen'){
                    $guide=$guide -replace '(?m)^\[Wandansicht\].*$',''
                    $guide=$guide.Replace(' Die Zwischenstände sind im [Protokoll](Pruefbericht.md) verlinkt.','')
                }
                Set-Content -LiteralPath (Join-Path $practice ($item.Split('/')[-1]+'.md')) -Value $guide -Encoding UTF8
            }
            foreach($entry in 'KER-06/0.9.8-02/Wandvergleich.kplan','KER-06/0.9.8-02/Gegenrechnung.json','AUF-14/0.9.8-03/Bestand.kplan'){
                $src=Join-Path 'Test' $entry
                $dest=Join-Path $practice (Split-Path -Leaf $src)
                Copy-Item -LiteralPath $src -Destination $dest
                if((Get-FileHash -LiteralPath $src).Hash -ne (Get-FileHash -LiteralPath $dest).Hash){throw "Beispiel verändert $src"}
            }
            $proof=Get-Content -LiteralPath 'Test/AUF-14/0.9.8-03/Gegenrechnung.json' -Raw -Encoding utf8 | ConvertFrom-Json
            if($proof.sha256 -notmatch '^[0-9a-f]{64}$' -or $proof.messpunkte -ne 72007 -or !$proof.wiederhergestellt){throw 'Der Aufmaßnachweis ist unvollständig.'}
            $depot=Join-Path $practice 'Bestand.kplan.Daten'
            $null=New-Item -ItemType Directory -Path $depot
            $asset=$proof.sha256+'.bin'
            $src=Join-Path 'Test/AUF-14/0.9.8-03/Bestand.kplan.Daten' $asset
            $dest=Join-Path $depot $asset
            Copy-Item -LiteralPath $src -Destination $dest
            if((Get-FileHash -LiteralPath $dest).Hash -ne $proof.sha256){throw 'Die Punktfolge im Medienordner ist verändert.'}
        }
        foreach($doc in @(Get-ChildItem -LiteralPath $practice -File -Filter '*.md')+(Get-Item -LiteralPath (Join-Path $temp 'Start.md'))){
            foreach($ref in [regex]::Matches([IO.File]::ReadAllText($doc.FullName),'\]\(([^)]+)\)')){
                $link=$ref.Groups[1].Value
                if($link -match '^(https?://|#)'){continue}
                $dest=Join-Path $doc.DirectoryName $link
                if(!(Test-Path -LiteralPath $dest)){throw "Fehlendes Ziel $link in $($doc.Name)"}
            }
        }
    }
    $lines=Get-ChildItem -LiteralPath $temp -Recurse -File | Sort-Object FullName |ForEach-Object{
        ((Get-FileHash -LiteralPath $_.FullName).Hash)+'  '+$_.FullName.Substring($temp.Length+1)
    }
    $lines|Set-Content -LiteralPath (Join-Path $temp 'SHA256.txt') -Encoding utf8
    $zip="$out.zip"
    if(Test-Path -LiteralPath $zip){throw 'Paket schon vorhanden.'}
    [System.IO.Compression.ZipFile]::CreateFromDirectory($temp,$zip)
    [System.IO.Compression.ZipFile]::ExtractToDirectory($zip,$out)
    $verified=0
    foreach($entry in $lines){
        $path=Join-Path $out $entry.Substring(66)
        if((Get-FileHash -LiteralPath $path).Hash -ne $entry.Substring(0,64)){throw "Prüfsumme falsch für $path"}
        $verified++
    }
    $licenseGaps=@($inventory|Where-Object {$_.Texte -eq 0}).Count
    $info=@("# Lokales Windows-Prüfpaket $Version","","[Archiv $relative.zip]($relative.zip)","","SHA-256 ZIP $((Get-FileHash -LiteralPath $zip).Hash)","","SHA-256 Anwendung $hash","","$verified Dateien nach dem Entpacken geprüft. $($inventory.Count) direkte und indirekte Rust-Bibliotheken inventarisiert. Bei $licenseGaps Bibliotheken lag im Paketstamm keine separat benannte Lizenz- oder Hinweisdatei. Vor einer Verteilung sind die Lizenztexte und die Verteilungsbedingungen zu prüfen.","","Ohne Signatur und ohne mitgelieferte KI- oder Diktatlaufzeit. Zweiter PC und Installation außerhalb dieses Entwicklungsrechners offen.")
    $info|Set-Content -LiteralPath (Join-Path $PSScriptRoot 'Protokoll.md') -Encoding utf8
    $info
}finally{Pop-Location}
