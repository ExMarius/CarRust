@echo off
setlocal
cd /d "%~dp0"
cargo horizon-mod check
if errorlevel 1 exit /b %errorlevel%
cargo test
if errorlevel 1 exit /b %errorlevel%
cargo horizon-mod build
if errorlevel 1 exit /b %errorlevel%
echo Built target\horizon-mod\carrust.hmod
