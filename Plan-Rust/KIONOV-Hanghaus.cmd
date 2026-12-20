@echo off
setlocal
cd /d "%~dp0"
if exist "target\debug\kionov-plan.exe" (
  start "" "target\debug\kionov-plan.exe" --hanghaus
  exit /b
)
cargo run --locked -- --hanghaus
if errorlevel 1 pause
