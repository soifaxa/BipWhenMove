import ctypes
import json
import sys
import threading
import time
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Optional

import numpy as np
import mss

# Windows only
import winsound

try:
    import tkinter as tk
    from tkinter import messagebox, ttk
except Exception as exc:  # pragma: no cover
    sys.stderr.write(f"Tkinter unavailable: {exc}\n")
    sys.exit(1)


LAST_ZONE_PATH = Path(__file__).with_name("last_zone.json")
PREVIEW_TRANSPARENT = "magenta"

GWL_EXSTYLE = -20
WS_EX_LAYERED = 0x00080000
WS_EX_TRANSPARENT = 0x00000020
WS_EX_NOACTIVATE = 0x08000000
WS_EX_TOOLWINDOW = 0x00000080


def _window_hwnd(window: tk.Misc) -> int:
    window.update_idletasks()
    frame = window.wm_frame()
    if frame:
        return int(frame, 16)
    return int(window.winfo_id())


def _make_click_through(window: tk.Misc) -> None:
    """Let mouse events pass through the preview overlay on Windows."""
    hwnd = _window_hwnd(window)
    user32 = ctypes.windll.user32
    style = user32.GetWindowLongW(hwnd, GWL_EXSTYLE)
    user32.SetWindowLongW(
        hwnd,
        GWL_EXSTYLE,
        style | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
    )


@dataclass
class Region:
    left: int
    top: int
    width: int
    height: int

    def label(self) -> str:
        return (
            f"left={self.left}, top={self.top}, "
            f"width={self.width}, height={self.height}"
        )

    def is_valid(self) -> bool:
        return self.width >= 2 and self.height >= 2


def load_last_zone() -> Optional[Region]:
    if not LAST_ZONE_PATH.is_file():
        return None
    try:
        data = json.loads(LAST_ZONE_PATH.read_text(encoding="utf-8"))
        region = Region(
            left=int(data["left"]),
            top=int(data["top"]),
            width=int(data["width"]),
            height=int(data["height"]),
        )
    except (OSError, ValueError, KeyError, TypeError, json.JSONDecodeError):
        return None
    return region if region.is_valid() else None


def save_last_zone(region: Region) -> None:
    LAST_ZONE_PATH.write_text(
        json.dumps(asdict(region), indent=2),
        encoding="utf-8",
    )


class RegionSelector:
    """Full-screen window to select a region by click-and-drag."""

    def __init__(self, master: Optional[tk.Misc] = None) -> None:
        self._owns_root = master is None
        self.window: tk.Tk | tk.Toplevel
        if master is None:
            self.window = tk.Tk()
        else:
            self.window = tk.Toplevel(master)

        self.window.attributes("-alpha", 0.25)
        self.window.attributes("-topmost", True)
        self.window.overrideredirect(True)
        self.window.configure(cursor="crosshair")

        self.screen_width = self.window.winfo_screenwidth()
        self.screen_height = self.window.winfo_screenheight()
        self.canvas = tk.Canvas(
            self.window, width=self.screen_width, height=self.screen_height
        )
        self.canvas.pack(fill=tk.BOTH, expand=True)

        self.start_x: Optional[int] = None
        self.start_y: Optional[int] = None
        self.rect_id: Optional[int] = None
        self._region: Optional[Region] = None

        self.canvas.bind("<ButtonPress-1>", self._on_press)
        self.canvas.bind("<B1-Motion>", self._on_drag)
        self.canvas.bind("<ButtonRelease-1>", self._on_release)
        self.window.bind("<Escape>", self._on_escape)
        self.window.protocol("WM_DELETE_WINDOW", self._on_escape)

    def _on_press(self, event: tk.Event) -> None:  # type: ignore[override]
        self.start_x, self.start_y = event.x, event.y
        if self.rect_id is not None:
            self.canvas.delete(self.rect_id)
        self.rect_id = self.canvas.create_rectangle(
            self.start_x,
            self.start_y,
            self.start_x + 1,
            self.start_y + 1,
            outline="red",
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
        self._close()

    def _on_escape(self, _event: Optional[tk.Event] = None) -> None:
        self._region = None
        self._close()

    def _close(self) -> None:
        if self._owns_root:
            self.window.quit()
        else:
            self.window.grab_release()
            self.window.destroy()

    def select(self) -> Optional[Region]:
        self.window.geometry(f"{self.screen_width}x{self.screen_height}+0+0")
        self.window.lift()
        self.window.focus_force()
        if self._owns_root:
            self.window.mainloop()
            self.window.destroy()
        else:
            self.window.grab_set()
            self.window.wait_window()
        return self._region


class ZonePreview:
    """Topmost click-through rectangle that highlights a screen region."""

    def __init__(self, master: tk.Misc) -> None:
        self.window = tk.Toplevel(master)
        self.window.withdraw()
        self.window.overrideredirect(True)
        self.window.attributes("-topmost", True)
        self.window.attributes("-transparentcolor", PREVIEW_TRANSPARENT)
        self.window.configure(bg=PREVIEW_TRANSPARENT)

        self.canvas = tk.Canvas(
            self.window,
            highlightthickness=0,
            bd=0,
            bg=PREVIEW_TRANSPARENT,
        )
        self.canvas.pack(fill=tk.BOTH, expand=True)
        self._visible = False
        self._click_through_ready = False

    @property
    def visible(self) -> bool:
        return self._visible

    def show(self, region: Region) -> None:
        width = max(int(region.width), 2)
        height = max(int(region.height), 2)
        left = int(region.left)
        top = int(region.top)

        self.window.geometry(f"{width}x{height}+{left}+{top}")
        self.canvas.config(width=width, height=height)
        self.canvas.delete("all")

        inset = 2
        self.canvas.create_rectangle(
            inset,
            inset,
            width - inset,
            height - inset,
            outline="#ff2d2d",
            width=4,
        )
        label = "Last known zone"
        text_id = self.canvas.create_text(
            8,
            8,
            text=label,
            anchor="nw",
            fill="#ff2d2d",
            font=("Segoe UI", 11, "bold"),
        )
        bbox = self.canvas.bbox(text_id)
        if bbox is not None:
            pad = 3
            self.canvas.create_rectangle(
                bbox[0] - pad,
                bbox[1] - pad,
                bbox[2] + pad,
                bbox[3] + pad,
                fill="#111111",
                outline="#ff2d2d",
            )
            self.canvas.tag_raise(text_id)

        self.window.deiconify()
        self.window.lift()
        self.window.update_idletasks()
        if not self._click_through_ready:
            _make_click_through(self.window)
            self._click_through_ready = True
        self._visible = True

    def hide(self) -> None:
        if not self._visible:
            return
        self.window.withdraw()
        self._visible = False

    def destroy(self) -> None:
        self.hide()
        self.window.destroy()


def convert_bgra_to_gray_half_size(frame_bgra: np.ndarray) -> np.ndarray:
    """Convert BGRA -> grayscale, then downsample by 2 for speed."""
    bgr = frame_bgra[:, :, :3]
    gray = (
        0.114 * bgr[:, :, 0] + 0.587 * bgr[:, :, 1] + 0.299 * bgr[:, :, 2]
    ).astype(np.float32)
    return gray[::2, ::2]


class MotionDetector:
    """Background screen-region monitor with pause and live zone changes."""

    def __init__(
        self,
        sensitivity: float = 8.0,
        interval_s: float = 0.08,
        cooldown_s: float = 0.8,
        beep_freq_hz: int = 1200,
        beep_ms: int = 120,
    ) -> None:
        self.sensitivity = sensitivity
        self.interval_s = interval_s
        self.cooldown_s = cooldown_s
        self.beep_freq_hz = beep_freq_hz
        self.beep_ms = beep_ms

        self._lock = threading.Lock()
        self._region: Optional[Region] = None
        self._paused = True
        self._reset_preview = True
        self._stop = threading.Event()
        self._thread: Optional[threading.Thread] = None

    @property
    def region(self) -> Optional[Region]:
        with self._lock:
            return self._region

    @property
    def paused(self) -> bool:
        with self._lock:
            return self._paused

    @property
    def running(self) -> bool:
        return self._thread is not None and self._thread.is_alive()

    def start(self, region: Region) -> None:
        with self._lock:
            self._region = region
            self._paused = False
            self._reset_preview = True
        if not self.running:
            self._stop.clear()
            self._thread = threading.Thread(target=self._run, daemon=True)
            self._thread.start()

    def set_region(self, region: Region) -> None:
        with self._lock:
            self._region = region
            self._paused = False
            self._reset_preview = True
        if not self.running:
            self.start(region)

    def set_paused(self, paused: bool) -> None:
        with self._lock:
            self._paused = paused
            if paused:
                self._reset_preview = True

    def toggle_pause(self) -> bool:
        with self._lock:
            if self._region is None:
                return self._paused
            self._paused = not self._paused
            if self._paused:
                self._reset_preview = True
            return self._paused

    def stop(self) -> None:
        self._stop.set()
        thread = self._thread
        if thread is not None and thread.is_alive():
            thread.join(timeout=1.5)
        self._thread = None

    def _snapshot(self) -> tuple[Optional[Region], bool, bool]:
        with self._lock:
            region = self._region
            paused = self._paused
            reset_preview = self._reset_preview
            self._reset_preview = False
            return region, paused, reset_preview

    def _run(self) -> None:
        prev_gray: Optional[np.ndarray] = None
        last_beep_time = 0.0

        with mss.MSS() as sct:
            while not self._stop.is_set():
                region, paused, reset_preview = self._snapshot()
                if reset_preview:
                    prev_gray = None

                if paused or region is None:
                    time.sleep(self.interval_s)
                    continue

                monitor = {
                    "left": int(region.left),
                    "top": int(region.top),
                    "width": int(region.width),
                    "height": int(region.height),
                }
                img = np.array(sct.grab(monitor), dtype=np.uint8)
                gray = convert_bgra_to_gray_half_size(img)

                if prev_gray is not None:
                    h = min(prev_gray.shape[0], gray.shape[0])
                    w = min(prev_gray.shape[1], gray.shape[1])
                    if h > 0 and w > 0:
                        diff = np.abs(gray[:h, :w] - prev_gray[:h, :w])
                        mean_diff = float(diff.mean())
                        now = time.time()
                        if (
                            mean_diff >= self.sensitivity
                            and (now - last_beep_time) >= self.cooldown_s
                        ):
                            winsound.Beep(self.beep_freq_hz, self.beep_ms)
                            last_beep_time = now

                prev_gray = gray
                time.sleep(self.interval_s)


class BipWhenMoveApp:
    """Control window for zone selection, last-zone reuse, and pause/resume."""

    def __init__(
        self,
        sensitivity: float,
        interval_s: float,
        cooldown_s: float,
    ) -> None:
        self.detector = MotionDetector(
            sensitivity=sensitivity,
            interval_s=interval_s,
            cooldown_s=cooldown_s,
        )
        self.last_zone = load_last_zone()
        self.current_zone: Optional[Region] = None
        self._selecting = False

        self.root = tk.Tk()
        self.root.title("BipWhenMove")
        self.root.attributes("-topmost", True)
        self.root.resizable(False, False)
        self.root.protocol("WM_DELETE_WINDOW", self._on_close)
        self.zone_preview = ZonePreview(self.root)

        frame = ttk.Frame(self.root, padding=12)
        frame.grid(row=0, column=0, sticky="nsew")

        self.status_var = tk.StringVar(value="Status: Idle")
        self.zone_var = tk.StringVar(value="Current zone: none")
        self.message_var = tk.StringVar(
            value="Choose a zone to start detection. Keep this window focused for shortcuts."
        )
        self.last_zone_var = tk.StringVar()

        ttk.Label(frame, text="BipWhenMove", font=("Segoe UI", 12, "bold")).grid(
            row=0, column=0, sticky="w"
        )
        ttk.Label(frame, textvariable=self.status_var).grid(
            row=1, column=0, sticky="w", pady=(8, 0)
        )
        ttk.Label(frame, textvariable=self.zone_var).grid(
            row=2, column=0, sticky="w"
        )
        ttk.Label(frame, textvariable=self.message_var, wraplength=420).grid(
            row=3, column=0, sticky="w", pady=(8, 10)
        )

        self.btn_new = ttk.Button(
            frame, text="[N] Select a new zone", command=self.select_new_zone
        )
        self.btn_new.grid(row=4, column=0, sticky="ew", pady=2)

        self.btn_last = ttk.Button(
            frame, textvariable=self.last_zone_var, command=self.use_last_zone
        )
        self.btn_last.grid(row=5, column=0, sticky="ew", pady=2)
        self.btn_last.bind("<Enter>", self._on_last_zone_enter)
        self.btn_last.bind("<Leave>", self._on_last_zone_leave)

        self.btn_pause = ttk.Button(
            frame, text="[P] Pause / Resume detection", command=self.toggle_pause
        )
        self.btn_pause.grid(row=6, column=0, sticky="ew", pady=2)

        ttk.Label(
            frame,
            text="Shortcuts: N = new zone, U = last zone, P = pause/resume",
        ).grid(row=7, column=0, sticky="w", pady=(10, 0))

        self.root.bind("<KeyPress>", self._on_key)
        self._refresh_last_zone_button()
        self._refresh_status()
        self.root.after(100, self._focus_window)

    def _focus_window(self) -> None:
        self.root.lift()
        self.root.focus_force()

    def _refresh_last_zone_button(self) -> None:
        if self.last_zone is None:
            self.last_zone_var.set("[U] Use last known zone (none)")
            self.btn_last.state(["disabled"])
        else:
            self.last_zone_var.set(
                f"[U] Use last known zone ({self.last_zone.label()})"
            )
            self.btn_last.state(["!disabled"])

    def _refresh_status(self) -> None:
        if self.current_zone is None:
            self.status_var.set("Status: Idle")
            self.zone_var.set("Current zone: none")
            return
        if self.detector.paused:
            self.status_var.set("Status: Paused")
        else:
            self.status_var.set("Status: Detecting")
        self.zone_var.set(f"Current zone: {self.current_zone.label()}")

    def _set_message(self, message: str) -> None:
        self.message_var.set(message)

    def _on_last_zone_enter(self, _event: tk.Event) -> None:  # type: ignore[override]
        if self._selecting or self.last_zone is None:
            return
        self.zone_preview.show(self.last_zone)

    def _on_last_zone_leave(self, _event: tk.Event) -> None:  # type: ignore[override]
        self.zone_preview.hide()

    def _on_key(self, event: tk.Event) -> None:  # type: ignore[override]
        if self._selecting:
            return
        key = (event.char or "").lower()
        if key == "n":
            self.select_new_zone()
        elif key == "u":
            self.use_last_zone()
        elif key == "p":
            self.toggle_pause()

    def _apply_zone(self, region: Region, source: str) -> None:
        self.current_zone = region
        self.last_zone = region
        save_last_zone(region)
        self.detector.start(region)
        self._refresh_last_zone_button()
        self._refresh_status()
        self._set_message(f"{source}: {region.label()}")

    def select_new_zone(self) -> None:
        if self._selecting:
            return
        self._selecting = True
        self.zone_preview.hide()
        was_paused = self.detector.paused
        had_zone = self.current_zone is not None
        if had_zone:
            self.detector.set_paused(True)
            self._refresh_status()

        self.root.withdraw()
        try:
            region = RegionSelector(self.root).select()
        finally:
            self.root.deiconify()
            self._focus_window()
            self._selecting = False

        if region is None:
            if had_zone and not was_paused:
                self.detector.set_paused(False)
            self._refresh_status()
            self._set_message("Zone selection cancelled.")
            return

        self._apply_zone(region, "New zone selected")

    def use_last_zone(self) -> None:
        if self._selecting:
            return
        self.zone_preview.hide()
        if self.last_zone is None:
            self._set_message("No last known zone is available.")
            return
        self._apply_zone(self.last_zone, "Using last known zone")

    def toggle_pause(self) -> None:
        if self._selecting:
            return
        if self.current_zone is None:
            self._set_message("Select a zone before pausing detection.")
            return
        paused = self.detector.toggle_pause()
        self._refresh_status()
        if paused:
            self._set_message("Detection paused.")
        else:
            self._set_message("Detection resumed.")

    def _on_close(self) -> None:
        self.zone_preview.destroy()
        self.detector.stop()
        self.root.destroy()

    def run(self) -> None:
        try:
            self.root.mainloop()
        except KeyboardInterrupt:
            self._on_close()
        finally:
            self.detector.stop()


def parse_cli_args() -> tuple[float, float, float]:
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
    return sensitivity, interval_s, cooldown_s


def _show_fatal_error(message: str) -> None:
    try:
        root = tk.Tk()
        root.withdraw()
        messagebox.showerror("BipWhenMove", message)
        root.destroy()
    except Exception:
        pass


def main() -> None:
    def _excepthook(exc_type, exc, tb) -> None:  # type: ignore[no-untyped-def]
        import traceback

        _show_fatal_error("".join(traceback.format_exception(exc_type, exc, tb)))

    sys.excepthook = _excepthook
    sensitivity, interval_s, cooldown_s = parse_cli_args()
    try:
        app = BipWhenMoveApp(sensitivity, interval_s, cooldown_s)
        app.run()
    except Exception:
        import traceback

        _show_fatal_error(traceback.format_exc())


if __name__ == "__main__":
    main()
