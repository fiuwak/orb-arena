@echo off
setlocal
cd /d "%~dp0"
set "CARGO_TARGET_DIR=%~dp0."
set "MINGW=%USERPROFILE%\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin"
if exist "%MINGW%" set "PATH=%MINGW%;%MINGW%\self-contained;%PATH%"

echo [ORB ARENA] Building release library...
cargo build --release --message-format short
if errorlevel 1 goto :fail
if not exist "release\orb_arena.dll" goto :fail
if not exist "bin" mkdir "bin"
copy /Y "release\orb_arena.dll" "bin\orb_arena.dll" >nul
if errorlevel 1 goto :fail

echo [ORB ARENA] Done: bin\orb_arena.dll
exit /b 0

:fail
echo [ORB ARENA] Build failed. Close the running game and check the errors above.
exit /b 1
