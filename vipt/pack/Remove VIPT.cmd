@echo off
rem Drop your build's folder (or its .exe) on this file, or start it and pick the folder.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0files\setup.ps1" -Build "%~1" -Remove
pause
