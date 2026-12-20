@echo off
setlocal
rem H1 aus Raumprogramm und Gelaende mit einer bestehenden Elektroquerung.
set "render="
set "language="
if /i "%~1"=="--cpu" set "render=--cpu"
if /i "%~2"=="--cpu" set "render=--cpu"
if /i "%~1"=="--italiano" set "language=--italiano"
if /i "%~2"=="--italiano" set "language=--italiano"
call "%~dp0KIONOV-Raumentwurf.cmd" --abfolge %language% %render%
