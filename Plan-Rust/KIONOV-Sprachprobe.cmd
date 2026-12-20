@echo off
setlocal
cd /d "%~dp0" || exit /b 1
rem Synthetisches Hanghaus. Mikrofon und API bleiben bis zur Auswahl in CAD aus.
set "render="
if /i "%~1"=="--cpu" set "render=--cpu"
if /i "%~2"=="--cpu" set "render=--cpu"
if /i "%~3"=="--cpu" set "render=--cpu"
set "sequence="
if /i "%~1"=="--abfolge" set "sequence=--abfolge"
if /i "%~1"=="--abfolge" if /i "%~2"=="--italiano" set "sequence=--abfolge --italiano"
if exist "target\debug\kionov-plan.exe" (
  start "" "target\debug\kionov-plan.exe" --leitungsprobe --geteilt %sequence% %render%
  exit /b
)
cargo run --locked --offline -p kionov-plan -- --leitungsprobe --geteilt %sequence% %render%
if errorlevel 1 pause
