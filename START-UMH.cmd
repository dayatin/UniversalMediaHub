@echo off
setlocal
title Universal Media Hub - One-Click Bring-Up
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\start-umh.ps1" %*
set "EXIT_CODE=%ERRORLEVEL%"
echo.
if not "%EXIT_CODE%"=="0" (
    echo [UMH] Launch exited with code %EXIT_CODE%. Review the messages above.
) else (
    echo [UMH] Everything is up and running! You can close this window anytime.
)
pause
exit /b %EXIT_CODE%
