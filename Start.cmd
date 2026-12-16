@echo off
cd /d "%~dp0"
if not exist "target\release\stride.exe" (
  pwsh -NoProfile -File scripts\build.ps1
  if errorlevel 1 (pause & exit /b 1)
)
pwsh -NoProfile -Command "Start-Process -FilePath '.\target\release\stride.exe' -WindowStyle Hidden -RedirectStandardError 'local-desktop.log'"

