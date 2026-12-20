# Windows x64, vorhandener GNU-Rust-Toolchain und lokalem Cargo-Cache
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
$before = $env:PATH
$toolchainBefore = $env:RUSTUP_TOOLCHAIN
$jobsBefore = $env:CARGO_BUILD_JOBS
$localVars = @('CC_x86_64_pc_windows_gnu','AR_x86_64_pc_windows_gnu','ZIG_GLOBAL_CACHE_DIR','ZIG_LOCAL_CACHE_DIR')
$priorVars = @{}
foreach($name in $localVars){$priorVars[$name]=[Environment]::GetEnvironmentVariable($name,'Process')}
try {
    $env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
    $env:CARGO_BUILD_JOBS = '4'
    $tools = Join-Path $PSScriptRoot 'target\tools\ucrt64\bin'
    $llvm = Join-Path $HOME '.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained'
    $env:PATH = "$tools;$llvm;$HOME\.cargo\bin;$before"
    if(Test-Path -LiteralPath 'target\tools\zig\ziglang\zig.exe'){
        $env:PATH = "$(Join-Path $PSScriptRoot 'target\tools');$env:PATH"
        $env:ZIG_GLOBAL_CACHE_DIR = Join-Path $PSScriptRoot 'target\zig-cache'
        $env:ZIG_LOCAL_CACHE_DIR = Join-Path $PSScriptRoot 'target\zig-local'
        $env:CC_x86_64_pc_windows_gnu = 'kplan-cc.exe'
        $env:AR_x86_64_pc_windows_gnu = 'kplan-ar.exe'
        rustc Werkzeuge/zig.rs --edition 2021 -o target/tools/kplan-cc.exe
        if ($LASTEXITCODE -ne 0) { throw 'Lokaler C-Compiler fehlt' }
        Copy-Item -LiteralPath 'target/tools/kplan-cc.exe' -Destination 'target/tools/kplan-ar.exe' -Force
    }
    cargo test --release --locked --offline
    if ($LASTEXITCODE -ne 0) { throw 'Tests fehlgeschlagen' }
    cargo build --release --locked --offline
    if ($LASTEXITCODE -ne 0) { throw 'Build fehlgeschlagen' }
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "([0-9.]+)"$').Matches.Groups[1].Value
    if (!$version) { throw 'CAD-Versionsnummer fehlt' }
    Copy-Item -LiteralPath 'target\release\kionov-plan.exe' -Destination "KIONOV-plan-$version.exe" -Force
    Get-FileHash -LiteralPath "KIONOV-plan-$version.exe"
} finally {
    $env:PATH = $before
    $env:RUSTUP_TOOLCHAIN = $toolchainBefore
    $env:CARGO_BUILD_JOBS = $jobsBefore
    foreach($name in $localVars){[Environment]::SetEnvironmentVariable($name,$priorVars[$name],'Process')}
    Pop-Location
}
