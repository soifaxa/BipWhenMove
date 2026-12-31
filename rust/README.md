## BipWhenMove (Rust)

Windows desktop application that beeps when motion is detected inside a selected screen area. This is the native Rust rebuild of the Python app. It runs as a standalone `.exe` with no terminal window.

### Build

Requirements:
- Windows 10/11
- Rust (MSVC toolchain)

```powershell
cd rust
.\build.bat
```

The executable is written to `rust\BipWhenMove.exe`.

### Usage

Double-click `BipWhenMove.exe`.

- The BipWhenMove control window opens. Keep it focused to use shortcuts.
- `[N]` Select a new zone: a full-screen overlay appears. Hold left click and drag to draw the region. Release to confirm. Press Esc to cancel.
- `[U]` Use the last known zone (coordinates are shown on the button). Hover this button to preview the zone on screen.
- `[P]` Pause or resume detection.
- A beep is played when the average frame-to-frame difference exceeds the threshold.
- Close the control window to exit.

### Optional parameters

```powershell
.\BipWhenMove.exe <sensitivity> <interval_s> <cooldown_s>
```

Examples:

```powershell
.\BipWhenMove.exe 8.0 0.08 0.8
.\BipWhenMove.exe 4 0.12 1.2
```

- sensitivity: average-difference threshold (smaller = more sensitive)
- interval_s: delay between captures (in seconds)
- cooldown_s: minimum delay between two beeps (in seconds)

### Technical notes

- Region capture uses Win32 GDI, grayscale conversion, and 1/2 downscale.
- Trigger if the average pixel difference between 2 frames is greater than or equal to sensitivity and the cooldown has elapsed.
- The last zone is stored in `%APPDATA%\BipWhenMove\last_zone.json`.
