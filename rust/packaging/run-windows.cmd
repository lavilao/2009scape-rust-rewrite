@echo off
rem 2009Scape Rust — singleplayer launcher (Windows)
rem Starts the Rust game server and, when present, launches game/client.jar
rem through Java 8 (same flow as the original run-windows.cmd).

cd /d "%~dp0"
rs2009-launcher.exe run %*
pause
