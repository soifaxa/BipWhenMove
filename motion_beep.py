import time
import sys
import threading
from dataclasses import dataclass
from typing import Optional, Tuple

import numpy as np
import mss

# Windows only
import winsound

try:
    import tkinter as tk
except Exception as exc:  # pragma: no cover
    print("Tkinter unavailable:", exc)
    sys.exit(1)


@dataclass
class Region:
    left: int
    top: int
    width: int
    height: int


class RegionSelector:
    """Full-screen window to select a region by click-and-drag."""

    def __init__(self) -> None:
        self.root = tk.Tk()
        self.root.attributes('-alpha', 0.25)
        self.root.attributes('-topmost', True)
        self.root.overrideredirect(True)
        self.root.configure(cursor="crosshair")

        self.screen_width = self.root.winfo_screenwidth()
        self.screen_height = self.root.winfo_screenheight()
        self.canvas = tk.Canvas(self.root, width=self.screen_width, height=self.screen_height)
        self.canvas.pack(fill=tk.BOTH, expand=True)

        self.start_x: Optional[int] = None
        self.start_y: Optional[int] = None
        self.rect_id: Optional[int] = None
        self._region: Optional[Region] = None

        self.canvas.bind('<ButtonPress-1>', self._on_press)
        self.canvas.bind('<B1-Motion>', self._on_drag)
        self.canvas.bind('<ButtonRelease-1>', self._on_release)
        self.root.bind('<Escape>', self._on_escape)

    def _on_press(self, event: tk.Event) -> None:  # type: ignore[override]
        self.start_x, self.start_y = event.x, event.y
        if self.rect_id is not None:
            self.canvas.delete(self.rect_id)
        self.rect_id = self.canvas.create_rectangle(
            self.start_x,
            self.start_y,
            self.start_x + 1,
            self.start_y + 1,
            outline='red',
            width=2,
        )

    def _on_drag(self, event: tk.Event) -> None:  # type: ignore[override]
        if self.start_x is None or self.start_y is None or self.rect_id is None:
            return
        self.canvas.coords(self.rect_id, self.start_x, self.start_y, event.x, event.y)

    def _on_release(self, event: tk.Event) -> None:  # type: ignore[override]
        if self.start_x is None or self.start_y is None:
            return
        end_x, end_y = event.x, event.y
        left = int(min(self.start_x, end_x))
        top = int(min(self.start_y, end_y))
        width = int(abs(end_x - self.start_x))
        height = int(abs(end_y - self.start_y))
        if width < 2 or height < 2:
            # click too small => ignore
            return
        self._region = Region(left=left, top=top, width=width, height=height)
        self.root.quit()

    def _on_escape(self, _event: tk.Event) -> None:  # type: ignore[override]
        self._region = None
        self.root.quit()

    def select(self) -> Optional[Region]:
        # full screen
        self.root.geometry(f"{self.screen_width}x{self.screen_height}+0+0")
        self.root.mainloop()
        self.root.destroy()
        return self._region


def convert_bgra_to_gray_half_size(frame_bgra: np.ndarray) -> np.ndarray:
    """Convert BGRA -> grayscale, then downsample by 2 for speed."""
    # BGRA -> BGR
    bgr = frame_bgra[:, :, :3]
    # grayscale: Y = 0.114*B + 0.587*G + 0.299*R
    gray = (0.114 * bgr[:, :, 0] + 0.587 * bgr[:, :, 1] + 0.299 * bgr[:, :, 2]).astype(np.float32)
    # downsample factor 2
    return gray[::2, ::2]


def monitor_region_and_beep(
    region: Region,
    sensitivity: float = 8.0,
    interval_s: float = 0.08,
    cooldown_s: float = 0.8,
    beep_freq_hz: int = 1200,
    beep_ms: int = 120,
) -> None:
    """
    Monitor a screen region and beep if motion is detected.

    - sensitivity: average absolute difference threshold (smaller = more sensitive)
    - interval_s: delay between captures
    - cooldown_s: minimal delay between two beeps
    """
    with mss.mss() as sct:
        monitor = {
            'left': int(region.left),
            'top': int(region.top),
            'width': int(region.width),
            'height': int(region.height),
        }

        prev_gray: Optional[np.ndarray] = None
        last_beep_time = 0.0

        while True:
            img = np.array(sct.grab(monitor), dtype=np.uint8)
            gray = convert_bgra_to_gray_half_size(img)

            if prev_gray is not None:
                # Align shapes if needed (edge safety)
                h = min(prev_gray.shape[0], gray.shape[0])
                w = min(prev_gray.shape[1], gray.shape[1])
                if h > 0 and w > 0:
                    diff = np.abs(gray[:h, :w] - prev_gray[:h, :w])
                    mean_diff = float(diff.mean())

                    # optional debug print
                    # print(f"mean_diff={mean_diff:.2f}")

                    now = time.time()
                    if mean_diff >= sensitivity and (now - last_beep_time) >= cooldown_s:
                        winsound.Beep(beep_freq_hz, beep_ms)
                        last_beep_time = now

            prev_gray = gray
            time.sleep(interval_s)


def main() -> None:
    print("Select a screen region (Esc to cancel)...")
    selector = RegionSelector()
    region = selector.select()
    if region is None:
        print("No region selected. Exiting.")
        return

    print(
        f"Zone: left={region.left}, top={region.top}, width={region.width}, height={region.height}"
    )

    # Simple CLI arguments (optional): sensitivity interval cooldown
    sensitivity = 8.0
    interval_s = 0.08
    cooldown_s = 0.8
    if len(sys.argv) >= 2:
        try:
            sensitivity = float(sys.argv[1])
        except ValueError:
            pass
    if len(sys.argv) >= 3:
        try:
            interval_s = float(sys.argv[2])
        except ValueError:
            pass
    if len(sys.argv) >= 4:
        try:
            cooldown_s = float(sys.argv[3])
        except ValueError:
            pass

    print(
        f"Starting: sensitivity={sensitivity}, interval_s={interval_s}, cooldown_s={cooldown_s}. Press Ctrl+C to quit."
    )

    try:
        monitor_region_and_beep(
            region,
            sensitivity=sensitivity,
            interval_s=interval_s,
            cooldown_s=cooldown_s,
        )
    except KeyboardInterrupt:
        print("\nStopped by user.")


if __name__ == '__main__':
    main()


