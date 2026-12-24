@echo off
title VODKA path tracing - check only
if not exist "%~dp0launch.ps1" (
  echo Extract the whole zip into a normal folder first, then double-click this file there.
  echo.
  pause
  exit /b 1
)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0launch.ps1" -Check
echo.
pause
