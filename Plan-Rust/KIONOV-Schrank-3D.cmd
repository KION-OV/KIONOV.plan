@echo off
setlocal
set "lang="
if /i "%~1"=="--italiano" set "lang=--italiano"
set "render=--cpu"
if /i "%~1"=="--gpu" set "render="
if /i "%~2"=="--gpu" set "render="
call "%~dp0KIONOV-Raumentwurf.cmd" --schrank-3d %lang% %render%
