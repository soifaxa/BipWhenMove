## BipWhenMove (Windows)

Python script that beeps when motion is detected inside a selected screen area.

A native Rust rebuild is available in [`rust/`](rust/README.md). Build it with `rust\build.bat`, then run `rust\BipWhenMove.exe`.

### Prerequisites

- Windows 10/11
- Python 3.8+ installed and accessible via the `py` command

### Installation (with venv)

1) Open PowerShell in the project folder.
2) Create a virtual environment:

```powershell
py -m venv .venv
```

3) (Optional) Allow script execution if needed:

```powershell
Set-ExecutionPolicy -Scope CurrentUser RemoteSigned -Force
```

4) Activate the virtual environment:

```powershell
.\.venv\Scripts\Activate.ps1
```

5) Install dependencies from `requirements.txt` inside the venv:

```powershell
python -m pip install --upgrade pip
pip install -r requirements.txt
```

If needed, Tkinter ships with the official Windows Python installers. `winsound` is built into Windows Python.

### Usage

Double-click `start.vbs`, the desktop shortcut, or run:

```powershell
.\.venv\Scripts\pythonw.exe motion_beep.py
```

`pythonw.exe` starts the graphical window only. `start.bat` launches the same window without keeping a terminal open.

How it works:
- The BipWhenMove control window opens. Keep it focused to use shortcuts.
- `[N]` Select a new zone: a full-screen overlay appears. Hold left click and drag to draw the region. Release to confirm. Press Esc to cancel.
- `[U]` Use the last known zone (coordinates are shown on the button). Hover this button to preview the zone on screen.
- `[P]` Pause or resume detection.
- A beep is played when the average frame-to-frame difference exceeds the threshold.
- Close the control window to exit.

### Optional parameters

You can adjust sensitivity, interval and cooldown:

```powershell
python motion_beep.py <sensitivity> <interval_s> <cooldown_s>
```

Examples:

```powershell
py motion_beep.py 8.0 0.08 0.8     # default values
py motion_beep.py 4 0.12 1.2       # more sensitive, less frequent
```

- sensitivity: average-difference threshold (smaller = more sensitive)
- interval_s: delay between captures (in seconds)
- cooldown_s: minimum delay between two beeps (in seconds)

### Technical notes

- Region capture via `mss`, conversion to grayscale and 1/2 downscale for performance.
- Trigger if average pixel difference between 2 frames >= sensitivity and cooldown elapsed.

### Troubleshooting

- No sound: check system volume, output device, and that you are on Windows.
- Selection window invisible: ensure the overlay is not behind other windows (it is topmost).
- Performance: increase `interval_s` or reduce the monitored region size.

### Deactivate the venv

When you are done:

```powershell
deactivate
```

### License

Free to use as you wish.


