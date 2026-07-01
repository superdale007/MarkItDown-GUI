"""
create_shortcut.py
Creates a Windows Desktop shortcut for MarkItDown GUI.
Called by run.bat on first launch.

No arguments needed — the script locates the app root via its own __file__.
This avoids all Windows batch quoting / trailing-backslash issues.
"""

import sys
import os
import subprocess
import tempfile


def main():
    # Locate the app root from this file's own path:
    #   src/create_shortcut.py  ->  src/  ->  app root
    this_file = os.path.abspath(__file__)
    src_dir   = os.path.dirname(this_file)
    app_root  = os.path.normpath(os.path.join(src_dir, ".."))
    app_py    = os.path.join(app_root, "app.py")

    # pythonw.exe lives next to python.exe — suppresses the terminal window
    pythonw = os.path.join(os.path.dirname(sys.executable), "pythonw.exe")
    if not os.path.isfile(pythonw):
        pythonw = sys.executable  # fallback to python.exe

    # Use WScript.Shell SpecialFolders("Desktop") — handles spaces in usernames
    # and roaming/OneDrive Desktop redirects reliably.
    # Paths in PS single-quoted strings: backslashes are literal, only ' needs escaping.
    def ps_esc(p):
        return p.replace("'", "''")

    ps_pythonw  = ps_esc(pythonw)
    ps_app_py   = ps_esc(app_py)
    ps_app_root = ps_esc(app_root)

    ps_script = (
        "$ws       = New-Object -ComObject WScript.Shell\n"
        "$desktop  = $ws.SpecialFolders('Desktop')\n"
        "$lnk_path = Join-Path $desktop 'MarkItDown GUI.lnk'\n"
        "$s = $ws.CreateShortcut($lnk_path)\n"
        f"$s.TargetPath       = '{ps_pythonw}'\n"
        f"$s.Arguments        = '\"{ps_app_py}\"'\n"
        f"$s.WorkingDirectory = '{ps_app_root}'\n"
        "$s.WindowStyle      = 1\n"
        "$s.Description      = 'MarkItDown GUI - Convert files to Markdown'\n"
        "$s.Save()\n"
        "Write-Output $lnk_path\n"   # print path so Python can verify it
    )

    with tempfile.NamedTemporaryFile(mode="w", suffix=".ps1",
                                     delete=False, encoding="utf-8-sig") as f:
        f.write(ps_script)
        ps_file = f.name

    try:
        result = subprocess.run(
            ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass",
             "-File", ps_file],
            capture_output=True, text=True
        )

        created_path = result.stdout.strip()
        if result.returncode == 0 and created_path and os.path.isfile(created_path):
            print(f'  Shortcut created: "MarkItDown GUI" on your Desktop')
            print("  Use that shortcut to launch the app (no terminal window).")
            sys.exit(0)
        else:
            print("  Note: Could not create Desktop shortcut.")
            if result.stderr.strip():
                print(f"  PowerShell error: {result.stderr.strip()}")
            print(f"  You can create one manually:")
            print(f"    Target:    {pythonw}")
            print(f"    Argument:  \"{app_py}\"")
            print(f"    Start in:  {app_root}")
            sys.exit(1)
    finally:
        try:
            os.unlink(ps_file)
        except Exception:
            pass


if __name__ == "__main__":
    main()
