@echo off
setlocal
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

echo [SafeKeyBinder-rs] Menjalankan unit test...
cargo test
if errorlevel 1 exit /b 1

echo [SafeKeyBinder-rs] Mengompilasi release compact...
cargo build --release
if errorlevel 1 exit /b 1

copy /y "target\release\SafeKeyBinder.exe" "SafeKeyBinder.exe" >nul
echo [OK] Build selesai: SafeKeyBinder.exe siap digunakan.
exit /b 0
