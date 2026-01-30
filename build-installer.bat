@echo off
REM ArcVyn Studio Build & Installer Script

echo.
echo ========================================
echo   ArcVyn Studio - Build & Installer
echo ========================================
echo.

echo [1/3] Building release executable...
cargo build --release

if errorlevel 1 (
    echo.
    echo ERROR: Build failed!
    pause
    exit /b 1
)

echo.
echo [2/3] Build successful!
echo.

REM Check for NSIS
set NSIS_PATH=C:\Program Files (x86)\NSIS\makensis.exe
if not exist "%NSIS_PATH%" (
    set NSIS_PATH=C:\Program Files\NSIS\makensis.exe
)

if not exist "%NSIS_PATH%" (
    echo.
    echo WARNING: NSIS not found!
    echo.
    echo Please install NSIS from: https://nsis.sourceforge.io/Download
    echo Then run this script again.
    echo.
    pause
    exit /b 1
)

echo [3/3] Creating installer...
"%NSIS_PATH%" installer.nsi

if errorlevel 1 (
    echo.
    echo ERROR: Installer creation failed!
    pause
    exit /b 1
)

echo.
echo ========================================
echo   SUCCESS!
echo ========================================
echo.
echo Installer created: ArcVyn-Studio-Setup.exe
echo.
pause
