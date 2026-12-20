@echo off
setlocal
set "render="
if /i "%~1"=="--cpu" set "render=--cpu"
call "%~dp0KIONOV-Sprachprobe.cmd" --abfolge --italiano %render%
