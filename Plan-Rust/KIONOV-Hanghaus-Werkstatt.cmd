@echo off
setlocal
set "lang="
if /i "%~1"=="--italiano" set "lang=--italiano"
call "%~dp0KIONOV-Raumentwurf.cmd" --werkstattfolge %lang% --cpu
