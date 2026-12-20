# Optionales lokales Modell für die bestehende Faster-Whisper-Laufzeit.
param([ValidateSet("debug","release")][string]$Profil = "debug",
      [ValidateSet("small","turbo")][string]$Modell = "small")
$ErrorActionPreference = "Stop"
$revision = "536b0662742c02347bc0e980a01041f333bce120"
$quelle = "https://huggingface.co/Systran/faster-whisper-small/resolve/$revision"
$ziel = Join-Path $PSScriptRoot "target/$Profil/Lokal/Whisper-small"
$dateien = [ordered]@{
    "config.json"    = "B55496AC7940A7AE47D2C01EAB40EDFD8701FEEC1229D9CCE3B40014383FB828"
    "tokenizer.json" = "FB7B63191E9BB045082C79FD742A3106A12C99513AB30DF4A0D47FA6CB6FD0AB"
    "vocabulary.txt" = "34CE3FE1C5041027B3F8D42912270993F986DBC4BB34CF27F951E34A1E453913"
    "model.bin"      = "3E305921506D8872816023E4C273E75D2419FB89B24DA97B4FE7BCE14170D671"
}
if ($Modell -eq "turbo") {
    $revision = "0a363e9161cbc7ed1431c9597a8ceaf0c4f78fcf"
    $quelle = "https://huggingface.co/mobiuslabsgmbh/faster-whisper-large-v3-turbo/resolve/$revision"
    $ziel = Join-Path $PSScriptRoot "target/$Profil/Lokal/Whisper-turbo"
    $dateien = [ordered]@{
        "config.json" = "B0253EA6C0D3BEA6B1E19E91A02ACFD3B53F4467362EFCB5A3E6B16C9B3A9B7E"
        "preprocessor_config.json" = "7CCC62C6F2765AF1F3B46C00C9B5894426835A05021C8B9C01EECB6DFB542711"
        "tokenizer.json" = "297B13372AC43916285644FB9687ADD3CC62EE2A1ADB60DA3DC25CC94C1871FD"
        "vocabulary.json" = "C69260F2AB26D659B7C398F9A2B2B48ED0DF16C3B47D7326782FD9CBA71690C1"
        "model.bin" = "E76620F83D5F5B69EFD3D87E3DC180C1BD21DF9FBEBACFD4335E5E1EFCC018DA"
    }
}
New-Item -ItemType Directory -Force -Path $ziel | Out-Null
foreach ($name in $dateien.Keys) {
    $pfad = Join-Path $ziel $name
    if (Test-Path -LiteralPath $pfad) {
        if ((Get-FileHash -LiteralPath $pfad -Algorithm SHA256).Hash -ne $dateien[$name]) {
            throw "Vorhandene Datei weicht ab. Bitte vor einer Neuinstallation prüfen. $pfad"
        }
        continue
    }
    $teil = Join-Path $ziel ([guid]::NewGuid().ToString() + ".part")
    try {
        curl.exe --fail --silent --show-error --location --proto "=https" --retry 2 --output $teil "$quelle/$name"
        if ($LASTEXITCODE -ne 0) { throw "Download fehlgeschlagen. $name" }
        if ((Get-FileHash -LiteralPath $teil -Algorithm SHA256).Hash -ne $dateien[$name]) {
            throw "SHA-256 stimmt nicht überein. $name"
        }
        Move-Item -LiteralPath $teil -Destination $pfad
    } finally {
        if (Test-Path -LiteralPath $teil) { Remove-Item -LiteralPath $teil }
    }
}
Write-Output "Whisper $Modell geprüft. $ziel"
