@echo off
setlocal
title Universal Media Hub - One-Click Launcher
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\start-umh.ps1" %*
set "EXIT_CODE=%ERRORLEVEL%"
if not "%EXIT_CODE%"=="0" (
    echo.
    echo [UMH] Launch exited with code %EXIT_CODE%. Review the messages above.
    pause
)
exit /b %EXIT_CODE%
