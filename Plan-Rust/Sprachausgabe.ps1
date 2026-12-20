# Optionale lokale Stimmen (Windows x64). Keine systemweite Installation.
param([ValidateSet("debug","release")][string]$Profil = "debug")
$ErrorActionPreference = "Stop"
$ziel = Join-Path $PSScriptRoot "target/$Profil/Sprachausgabe"
if (Test-Path -LiteralPath $ziel) { throw "Ziel existiert bereits: $ziel" }
$cache = Join-Path $PSScriptRoot "target/sprechtest"
$stage = Join-Path $cache ([guid]::NewGuid().ToString())
$pakete = @{
    'mingw-w64-ucrt-x86_64-espeak-ng-1.52.0.r141.g0d451f8c-1-any.pkg.tar.zst' = 'B65840AC82B84AA5D32101F30E682288359D9A979E3D5764DB49B5B0394635F8'
    'mingw-w64-ucrt-x86_64-libgcc-16.2.0-7-any.pkg.tar.zst' = 'BC0AE31C582E0847964B4C8C4B55BB2404A9B7DDCE7EBF0B176B6693B76E0C62'
    'mingw-w64-ucrt-x86_64-libstdc++-16.2.0-7-any.pkg.tar.zst' = '4DD4B216B0E92FFA160127DD50620372609E98CB219FF1C5DCB9B3FBFE153253'
    'mingw-w64-ucrt-x86_64-libwinpthread-14.0.0.r777.g38da246f8-2-any.pkg.tar.zst' = '521FF237E112E56378D0A29457E88DABDCCC1D8D1718D26CD813AB22E25EA875'
    'mingw-w64-ucrt-x86_64-pcaudiolib-1.3-1-any.pkg.tar.zst' = '6AFEA64B060093E45BFCA9F6C917F64B531EB161F682ADF9F5AB666CB008ABAE'
}
New-Item -ItemType Directory -Path $stage -Force | Out-Null
foreach ($name in $pakete.Keys) {
    $file = Join-Path $cache $name
    if (!(Test-Path -LiteralPath $file)) {
        Invoke-WebRequest -UseBasicParsing -Uri ("https://repo.msys2.org/mingw/ucrt64/" + $name) -OutFile $file
    }
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $pakete[$name]) {
        throw "SHA-256 stimmt nicht: $name"
    }
    $tar = Join-Path $stage ($name + ".tar")
    zstd.exe -d $file -o $tar
    if ($LASTEXITCODE) { throw "zstd: $name" }
    tar.exe -xf $tar -C $stage ucrt64
    if ($LASTEXITCODE) { throw "tar: $name" }
}
$base = Join-Path $stage "ucrt64"
foreach ($lang in @("de","it")) {
    $wav = Join-Path $stage "$lang.wav"
    "Test 123" | & (Join-Path $base "bin/espeak-ng.exe") "--path=$base/share" -v $lang --stdin -w $wav
    if ($LASTEXITCODE -or (Get-Item -LiteralPath $wav).Length -lt 1000) { throw "Stimme fehlt: $lang" }
}
New-Item -ItemType Directory -Path (Split-Path -Parent $ziel) -Force | Out-Null
Copy-Item -LiteralPath $base -Destination $ziel -Recurse
Write-Output "DE und IT eingerichtet: $ziel"
