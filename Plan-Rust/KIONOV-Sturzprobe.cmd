@echo off
setlocal
rem H1 mit Trennwand, Tuer und Stromleitung. Mikrofon aus.
set "render="
if /i "%~1"=="--cpu" set "render=--cpu"
call "%~dp0KIONOV-Raumentwurf.cmd" --sturz %render%
