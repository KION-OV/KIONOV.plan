@echo off
setlocal
cd /d "%~dp0" || exit /b 1
rem H1 aus dem Raumprogramm. Mikrofon und Konto bleiben beim Start aus.
set "render="
set "case="
if /i "%~1"=="--kuechenwand" set "case=--kuechenwand"
if /i "%~1"=="--wohnhaus-h1" set "case=--wohnhaus-h1"
if /i "%~1"=="--kuechentuer" set "case=--kuechentuer"
if /i "%~1"=="--kuehlschrank" set "case=--kuehlschrank"
if /i "%~1"=="--sturz" set "case=--sturz"
if /i "%~2"=="--sturz" set "case=--sturz"
if /i "%~1"=="--abfolge" set "case=--abfolge"
if /i "%~1"=="--abfolge" if /i "%~2"=="--italiano" set "case=--abfolge --italiano"
if /i "%~1"=="--werkstattfolge" set "case=--werkstattfolge"
if /i "%~1"=="--werkstattfolge" if /i "%~2"=="--italiano" set "case=--werkstattfolge --italiano"
if /i "%~1"=="--schrankdialog" set "case=--schrankdialog"
if /i "%~1"=="--schrank-3d" set "case=--schrank-3d"
if /i "%~1"=="--schrank-3d" if /i "%~2"=="--italiano" set "case=--schrank-3d --italiano"
if /i "%~1"=="--schrankdialog" if /i "%~2"=="--italiano" set "case=--schrankdialog --italiano"
if /i "%~3"=="--cpu" set "render=--cpu"
if /i "%~1"=="--cpu" set "render=--cpu"
if /i "%~2"=="--cpu" set "render=--cpu"
if exist "target\debug\kionov-plan.exe" (
  start "" "target\debug\kionov-plan.exe" --raumentwurf --geteilt %case% %render%
  exit /b
)
cargo run --locked --offline -p kionov-plan -- --raumentwurf --geteilt %case% %render%
if errorlevel 1 pause
