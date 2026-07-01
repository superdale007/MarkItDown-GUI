@echo off
REM MarkItDown GUI -- Windows Launcher

echo ============================================
echo   MarkItDown GUI Launcher
echo   github.com/microsoft/markitdown
echo ============================================
echo.

REM Change to the directory containing this script.
cd /d "%~dp0"

REM Log file so errors are always readable even if window closes
set LOGFILE=%~dp0launch.log
echo [%DATE% %TIME%] Launcher started > "%LOGFILE%"

REM Check Python
python --version >nul 2>&1
if errorlevel 1 (
    echo ERROR: Python is not installed or not in PATH.
    echo Download from: https://www.python.org/downloads/
    echo Make sure to check "Add Python to PATH" during install.
    echo [ERROR] Python not found >> "%LOGFILE%"
    pause
    exit /b 1
)

echo Using Python:
python --version
python --version >> "%LOGFILE%" 2>&1

REM Verify Python 3.10+
python -c "import sys; exit(0 if sys.version_info >= (3,10) else 1)" >nul 2>&1
if errorlevel 1 (
    echo ERROR: Python 3.10 or higher is required.
    python --version
    echo Download Python 3.10+ from: https://www.python.org/downloads/
    echo [ERROR] Python version too old >> "%LOGFILE%"
    pause
    exit /b 1
)

REM Install GUI dependencies if not present
echo Checking GUI dependencies...

python -c "import customtkinter" >nul 2>&1
if errorlevel 1 (
    echo Installing customtkinter...
    python -m pip install customtkinter --quiet
)

python -c "import tkinterdnd2" >nul 2>&1
if errorlevel 1 (
    echo Installing tkinterdnd2...
    python -m pip install tkinterdnd2 --quiet
)

python -c "import openai" >nul 2>&1
if errorlevel 1 (
    echo Installing openai...
    python -m pip install openai --quiet
)

REM ── Create Desktop shortcut (first run only) ──────────────────────────────
if not exist "%~dp0.shortcut_created" (
    echo Creating Desktop shortcut...
    python "%~dp0src\create_shortcut.py" >> "%LOGFILE%" 2>&1
    python "%~dp0src\create_shortcut.py"
    if not errorlevel 1 (
        echo created > "%~dp0.shortcut_created"
    )
    echo.
)

REM ── Launch the app ────────────────────────────────────────────────────────
echo Launching MarkItDown GUI...
echo [%DATE% %TIME%] Launching app.py >> "%LOGFILE%"
echo.

REM Launch app.py — errors go to launch.log in the app folder
python "%~dp0app.py" >> "%LOGFILE%" 2>&1

if errorlevel 1 (
    echo.
    echo An error occurred. Details saved to: %~dp0launch.log
    echo.
    type "%LOGFILE%"
    echo.
    pause
)
