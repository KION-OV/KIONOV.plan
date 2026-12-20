@echo off
setlocal
cd /d "%~dp0"
if exist "target\debug\kionov-plan.exe" (
  start "" "target\debug\kionov-plan.exe" --entwurf
  exit /b
)
if exist "target\release\kionov-plan.exe" (
  start "" "target\release\kionov-plan.exe" --entwurf
  exit /b
)
cargo run --locked -- --entwurf
if errorlevel 1 pause
