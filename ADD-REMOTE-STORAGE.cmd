@echo off
setlocal
title Universal Media Hub - Add Remote Storage (1-Click Wizard)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\add-remote-storage.ps1" %*
set "EXIT_CODE=%ERRORLEVEL%"
if not "%EXIT_CODE%"=="0" (
    echo.
    echo [UMH] Onboarding exited with code %EXIT_CODE%. Review the messages above.
    pause
)
exit /b %EXIT_CODE%
