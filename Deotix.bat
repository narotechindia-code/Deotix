@echo off
setlocal
title Deotix Local Server
cd /d "%~dp0"

if exist "%~dp0Deotix.exe" (
  start "" /b "%~dp0Deotix.exe" --server-only
) else if exist "%~dp0src-tauri\target\release\deotix.exe" (
  start "" /b "%~dp0src-tauri\target\release\deotix.exe" --server-only
) else (
  echo [Deotix] Building/running from source...
  set "CARGO_HOME=X:\NaroLibSpace\cargo"
  set "RUSTUP_HOME=X:\NaroLibSpace\rustup"
  set "PATH=X:\NaroLibSpace\cargo\bin;%PATH%"
  start "" /b cargo run --manifest-path "%~dp0src-tauri\Cargo.toml" -- --server-only
)

timeout /t 2 /nobreak >nul
start "" "http://127.0.0.1:8787/"
echo Deotix local server started on http://127.0.0.1:8787/
endlocal
