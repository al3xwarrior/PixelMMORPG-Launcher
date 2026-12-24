@echo off
rem Makes the key that signs updates, and gives it to GitHub. Run once. See Docs in the Game folder.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0SetUpKeys.ps1"
pause
