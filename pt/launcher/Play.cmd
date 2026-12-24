@echo off
title VODKA path tracing
if not exist "%~dp0launch.ps1" (
  echo Extract the whole zip into a normal folder first, then double-click Play.cmd there.
  echo.
  pause
  exit /b 1
)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0launch.ps1" %*
echo.
pause
