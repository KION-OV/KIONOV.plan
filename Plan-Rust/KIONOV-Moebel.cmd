@echo off
setlocal
cd /d "%~dp0" || exit /b 1
set "render="
if /i "%~1"=="--cpu" set "render=--cpu"
if not defined render if exist "target\debug\kionov-plan.exe" if exist "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" (
  rem Bei einem Rust-Abbruch in den ersten acht Sekunden einmal mit Glow starten.
  start "" "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -WindowStyle Hidden -Command "$exe = (Get-Item -LiteralPath 'target\debug\kionov-plan.exe').FullName; $p = [Diagnostics.Process]::Start($exe, '--moebel'); if ($p.WaitForExit(8000) -and $p.ExitCode -eq 101) { Start-Process -FilePath $exe -ArgumentList '--moebel','--cpu' }"
  exit /b
)
if exist "target\debug\kionov-plan.exe" (
  start "" "target\debug\kionov-plan.exe" --moebel %render%
  exit /b
)
cargo run --locked --offline -p kionov-plan -- --moebel %render%
if errorlevel 1 pause
