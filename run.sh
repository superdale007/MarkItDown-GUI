#!/usr/bin/env bash
# MarkItDown GUI — Linux / macOS Launcher
# Usage: bash run.sh

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

echo "============================================"
echo "  MarkItDown GUI Launcher"
echo "  github.com/microsoft/markitdown"
echo "============================================"
echo ""

# Check Python version
PYTHON_CMD=""
for cmd in python3 python; do
    if command -v "$cmd" &>/dev/null; then
        VER=$("$cmd" -c "import sys; print(sys.version_info.major * 10 + sys.version_info.minor)" 2>/dev/null)
        if [ "$VER" -ge 310 ] 2>/dev/null; then
            PYTHON_CMD="$cmd"
            break
        fi
    fi
done

if [ -z "$PYTHON_CMD" ]; then
    echo "ERROR: Python 3.10 or higher is required."
    echo "Download from: https://www.python.org/downloads/"
    exit 1
fi

echo "Using Python: $($PYTHON_CMD --version)"

# Install GUI dependencies if not present
echo "Checking GUI dependencies..."
$PYTHON_CMD -c "import customtkinter" 2>/dev/null || {
    echo "Installing customtkinter..."
    $PYTHON_CMD -m pip install customtkinter --quiet
}
$PYTHON_CMD -c "import tkinterdnd2" 2>/dev/null || {
    echo "Installing tkinterdnd2..."
    $PYTHON_CMD -m pip install tkinterdnd2 --quiet
}
$PYTHON_CMD -c "import openai" 2>/dev/null || {
    echo "Installing openai..."
    $PYTHON_CMD -m pip install openai --quiet
}

echo "Launching MarkItDown GUI..."
echo ""

$PYTHON_CMD app.py
