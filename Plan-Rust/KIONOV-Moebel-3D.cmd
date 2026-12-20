@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if exist "target\debug\kionov-plan.exe" (
  start "" "target\debug\kionov-plan.exe" --moebel --bibliothek-3d --cpu
  exit /b
)
cargo run --locked --offline -p kionov-plan -- --moebel --bibliothek-3d --cpu
if errorlevel 1 pause
