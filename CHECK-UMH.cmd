@echo off
setlocal
title Universal Media Hub - Full System Check (Doctor)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\check-umh.ps1" %*
echo.
pause
