use crate::capture::{grab, gray_half, mean_abs_diff};
use crate::region::Region;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::Win32::System::Diagnostics::Debug::Beep;

#[derive(Clone)]
pub struct DetectorConfig {
    pub sensitivity: f32,
    pub interval: Duration,
    pub cooldown: Duration,
    pub beep_freq_hz: u32,
    pub beep_ms: u32,
}

impl Default for DetectorConfig {
    fn default() -> Self {
        Self {
            sensitivity: 8.0,
            interval: Duration::from_millis(80),
            cooldown: Duration::from_millis(800),
            beep_freq_hz: 1200,
            beep_ms: 120,
        }
    }
}

struct DetectorState {
    region: Option<Region>,
    paused: bool,
    reset_preview: bool,
    stop: bool,
}

pub struct Detector {
    state: Arc<Mutex<DetectorState>>,
    thread: Option<JoinHandle<()>>,
    config: DetectorConfig,
}

impl Detector {
    pub fn new(config: DetectorConfig) -> Self {
        Self {
            state: Arc::new(Mutex::new(DetectorState {
                region: None,
                paused: true,
                reset_preview: true,
                stop: false,
            })),
            thread: None,
            config,
        }
    }

    pub fn paused(&self) -> bool {
        self.state.lock().map(|s| s.paused).unwrap_or(true)
    }

    pub fn start(&mut self, region: Region) {
        if let Ok(mut state) = self.state.lock() {
            state.region = Some(region);
            state.paused = false;
            state.reset_preview = true;
            state.stop = false;
        }
        if self.thread.as_ref().is_none_or(|handle| handle.is_finished()) {
            self.spawn();
        }
    }

    pub fn set_paused(&self, paused: bool) {
        if let Ok(mut state) = self.state.lock() {
            state.paused = paused;
            if paused {
                state.reset_preview = true;
            }
        }
    }

    pub fn toggle_pause(&self) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return true;
        };
        if state.region.is_none() {
            return state.paused;
        }
        state.paused = !state.paused;
        if state.paused {
            state.reset_preview = true;
        }
        state.paused
    }

    pub fn stop(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            state.stop = true;
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }

    fn spawn(&mut self) {
        let state = Arc::clone(&self.state);
        let config = self.config.clone();
        self.thread = Some(thread::spawn(move || run_loop(state, config)));
    }
}

impl Drop for Detector {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_loop(state: Arc<Mutex<DetectorState>>, config: DetectorConfig) {
    let mut prev: Option<(usize, usize, Vec<f32>)> = None;
    let mut last_beep = Instant::now() - config.cooldown;

    loop {
        let snapshot = {
            let Ok(mut guard) = state.lock() else {
                break;
            };
            if guard.stop {
                break;
            }
            let reset = guard.reset_preview;
            guard.reset_preview = false;
            (guard.region, guard.paused, reset)
        };

        let (region, paused, reset) = snapshot;
        if reset {
            prev = None;
        }

        if paused {
            thread::sleep(config.interval);
            continue;
        }

        let Some(region) = region else {
            thread::sleep(config.interval);
            continue;
        };

        if let Some(frame) = grab(region) {
            let current = gray_half(&frame);
            if let Some((prev_w, prev_h, prev_gray)) = prev.as_ref() {
                let diff = mean_abs_diff(
                    prev_gray,
                    &current.2,
                    current.0,
                    current.1,
                    *prev_w,
                    *prev_h,
                );
                if diff >= config.sensitivity && last_beep.elapsed() >= config.cooldown {
                    unsafe {
                        let _ = Beep(config.beep_freq_hz, config.beep_ms);
                    }
                    last_beep = Instant::now();
                }
            }
            prev = Some(current);
        }

        thread::sleep(config.interval);
    }
}
