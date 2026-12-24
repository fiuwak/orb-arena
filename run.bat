@echo off
setlocal
cd /d "%~dp0"
if not exist "tools\godot\Godot_v4.7.2-stable_win64.exe" (
  echo [ORB ARENA] Godot 4.7.2 not found: tools\godot\Godot_v4.7.2-stable_win64.exe
  echo Download Godot 4.7.2 ^(Windows x64^) and put the executable there, then run run.bat again.
  pause
  exit /b 1
)
if not exist "bin\orb_arena.dll" (
  echo [ORB ARENA] Game library not found: bin\orb_arena.dll
  echo Run build.bat first ^(requires Rust stable-x86_64-pc-windows-gnu^).
  pause
  exit /b 1
)
if not exist ".godot" mkdir ".godot"
if not exist ".godot\extension_list.cfg" (
  >".godot\extension_list.cfg" echo res://orb_arena.gdextension
)
start "" "tools\godot\Godot_v4.7.2-stable_win64.exe" --path "."
endlocal
