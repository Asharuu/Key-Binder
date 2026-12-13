use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::hook::KeyboardHookService;
use crate::input_sender::InputSender;
use crate::matcher::is_window_keyword_matched;
use crate::models::{AppConfig, AutoSequenceConfig, AutoSequenceState, KeybindItem};
use crate::sequence::format_command;
use crate::win32::{WM_APP_SEQ_PROGRESS, get_foreground_window_info};

#[derive(Debug, Clone)]
pub struct AutoSequenceProgress {
    pub state: AutoSequenceState,
    pub current_index: usize,
    pub total_count: usize,
    pub status_message: String,
    pub last_sent_item: String,
}

impl Default for AutoSequenceProgress {
    fn default() -> Self {
        Self {
            state: AutoSequenceState::Idle,
            current_index: 0,
            total_count: 0,
            status_message: "Siap.".to_string(),
            last_sent_item: String::new(),
        }
    }
}

struct AutoSeqInner {
    state: AutoSequenceState,
    items: Vec<String>,
    current_index: usize,
    seq_config: AutoSequenceConfig,
    last_progress: AutoSequenceProgress,
}

pub struct AutoSequenceService {
    sender: Arc<InputSender>,
    hook: Arc<KeyboardHookService>,
    inner: Arc<Mutex<AutoSeqInner>>,
    stop_requested: Arc<AtomicBool>,
    pause_requested: Arc<AtomicBool>,
    notify_hwnd: Arc<AtomicIsize>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl AutoSequenceService {
    pub fn new(sender: Arc<InputSender>, hook: Arc<KeyboardHookService>) -> Self {
        let inner = Arc::new(Mutex::new(AutoSeqInner {
            state: AutoSequenceState::Idle,
            items: Vec::new(),
            current_index: 0,
            seq_config: AutoSequenceConfig::default(),
            last_progress: AutoSequenceProgress::default(),
        }));
        let stop_requested = Arc::new(AtomicBool::new(false));
        let pause_requested = Arc::new(AtomicBool::new(false));
        let notify_hwnd = Arc::new(AtomicIsize::new(0));

        // Wire global F6/F7 (or configured) pause & stop hotkeys from KeyboardHookService
        {
            let inner_p = Arc::clone(&inner);
            let pause_p = Arc::clone(&pause_requested);
            let stop_s = Arc::clone(&stop_requested);
            let pause_s = Arc::clone(&pause_requested);
            hook.set_auto_seq_callbacks(
                move || {
                    let st = inner_p.lock().unwrap().state;
                    if st == AutoSequenceState::Paused {
                        pause_p.store(false, Ordering::SeqCst);
                    } else if matches!(
                        st,
                        AutoSequenceState::Countdown
                            | AutoSequenceState::Running
                            | AutoSequenceState::WaitingWindow
                    ) {
                        pause_p.store(true, Ordering::SeqCst);
                    }
                },
                move || {
                    stop_s.store(true, Ordering::SeqCst);
                    pause_s.store(false, Ordering::SeqCst);
                },
            );
        }

        Self {
            sender,
            hook,
            inner,
            stop_requested,
            pause_requested,
            notify_hwnd,
            worker: Mutex::new(None),
        }
    }

    pub fn set_notify_hwnd(&self, hwnd: HWND) {
        self.notify_hwnd.store(hwnd as isize, Ordering::SeqCst);
    }

    pub fn state(&self) -> AutoSequenceState {
        self.inner.lock().unwrap().state
    }

    pub fn is_running_or_paused(&self) -> bool {
        matches!(
            self.state(),
            AutoSequenceState::Countdown
                | AutoSequenceState::Running
                | AutoSequenceState::Paused
                | AutoSequenceState::WaitingWindow
        )
    }

    pub fn latest_progress(&self) -> AutoSequenceProgress {
        self.inner.lock().unwrap().last_progress.clone()
    }

    pub fn start(
        &self,
        items: Vec<String>,
        start_index: usize,
        full_config: AppConfig,
    ) -> Result<(), String> {
        if items.is_empty() {
            return Err("Daftar urutan masih kosong.".to_string());
        }

        self.stop();

        let clamped_idx = if start_index < items.len() {
            start_index
        } else {
            0
        };
        {
            let mut inner = self.inner.lock().unwrap();
            inner.items = items;
            inner.current_index = clamped_idx;
            inner.seq_config = full_config.auto_sequence.clone();
        }
        self.stop_requested.store(false, Ordering::SeqCst);
        self.pause_requested.store(false, Ordering::SeqCst);

        self.hook.enable_auto_seq_hook(Some(full_config))?;

        let sender = Arc::clone(&self.sender);
        let hook = Arc::clone(&self.hook);
        let inner = Arc::clone(&self.inner);
        let stop_req = Arc::clone(&self.stop_requested);
        let pause_req = Arc::clone(&self.pause_requested);
        let notify_hwnd = Arc::clone(&self.notify_hwnd);

        let handle = thread::Builder::new()
            .name("SafeKeyBinder_AutoSequence".to_string())
            .spawn(move || {
                runner_loop(sender, hook, inner, stop_req, pause_req, notify_hwnd);
            })
            .map_err(|e| format!("Gagal memulai thread Auto Sequence: {}", e))?;

        *self.worker.lock().unwrap() = Some(handle);
        Ok(())
    }

    pub fn toggle_pause(&self) {
        let st = self.state();
        if st == AutoSequenceState::Paused {
            self.pause_requested.store(false, Ordering::SeqCst);
        } else if matches!(
            st,
            AutoSequenceState::Countdown
                | AutoSequenceState::Running
                | AutoSequenceState::WaitingWindow
        ) {
            self.pause_requested.store(true, Ordering::SeqCst);
        }
    }

    pub fn stop(&self) {
        self.stop_requested.store(true, Ordering::SeqCst);
        self.pause_requested.store(false, Ordering::SeqCst);
        if let Some(handle) = self.worker.lock().unwrap().take() {
            let _ = handle.join();
        }
    }
}

impl Drop for AutoSequenceService {
    fn drop(&mut self) {
        self.stop();
    }
}

fn publish_progress(
    inner: &Mutex<AutoSeqInner>,
    notify_hwnd: &AtomicIsize,
    state: AutoSequenceState,
    idx: usize,
    total: usize,
    msg: String,
    last_sent: &str,
) {
    {
        let mut guard = inner.lock().unwrap();
        guard.state = state;
        guard.last_progress = AutoSequenceProgress {
            state,
            current_index: idx,
            total_count: total,
            status_message: msg,
            last_sent_item: last_sent.to_string(),
        };
    }

    let hwnd = notify_hwnd.load(Ordering::SeqCst) as HWND;
    if !hwnd.is_null() {
        // SAFETY: PostMessageW is thread-safe.
        unsafe {
            PostMessageW(hwnd, WM_APP_SEQ_PROGRESS, state as usize, 0);
        }
    }
}

fn sleep_interruptible(total_ms: i32, stop_req: &AtomicBool, pause_req: &AtomicBool) -> bool {
    let mut elapsed = 0;
    while elapsed < total_ms {
        if stop_req.load(Ordering::SeqCst) || pause_req.load(Ordering::SeqCst) {
            return false;
        }
        let chunk = (total_ms - elapsed).min(50);
        thread::sleep(Duration::from_millis(chunk as u64));
        elapsed += chunk;
    }
    true
}

fn wait_while_paused(
    inner: &Mutex<AutoSeqInner>,
    notify_hwnd: &AtomicIsize,
    stop_req: &AtomicBool,
    pause_req: &AtomicBool,
    last_sent: &str,
) {
    let (idx, total, next_item) = {
        let g = inner.lock().unwrap();
        let next = g
            .items
            .get(g.current_index)
            .cloned()
            .unwrap_or_else(|| "-".to_string());
        (g.current_index, g.items.len(), next)
    };
    publish_progress(
        inner,
        notify_hwnd,
        AutoSequenceState::Paused,
        idx,
        total,
        format!(
            "DIJEDA (PAUSE) — Berikutnya: {} ({}/{})",
            next_item,
            idx + 1,
            total
        ),
        last_sent,
    );

    while pause_req.load(Ordering::SeqCst) && !stop_req.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(50));
    }
}

fn runner_loop(
    sender: Arc<InputSender>,
    hook: Arc<KeyboardHookService>,
    inner: Arc<Mutex<AutoSeqInner>>,
    stop_req: Arc<AtomicBool>,
    pause_req: Arc<AtomicBool>,
    notify_hwnd: Arc<AtomicIsize>,
) {
    let seq_cfg = inner.lock().unwrap().seq_config.clone();
    let mut last_sent = String::new();
    let mut completed_naturally = false;

    // 1. Startup Countdown
    for sec in (1..=seq_cfg.countdown_seconds).rev() {
        if stop_req.load(Ordering::SeqCst) {
            break;
        }
        if pause_req.load(Ordering::SeqCst) {
            wait_while_paused(&inner, &notify_hwnd, &stop_req, &pause_req, &last_sent);
            if stop_req.load(Ordering::SeqCst) {
                break;
            }
        }

        let (idx, total) = {
            let g = inner.lock().unwrap();
            (g.current_index, g.items.len())
        };
        publish_progress(
            &inner,
            &notify_hwnd,
            AutoSequenceState::Countdown,
            idx,
            total,
            format!("Mulai dalam {} detik... (arahkan ke jendela target)", sec),
            &last_sent,
        );
        if !sleep_interruptible(1000, &stop_req, &pause_req) {
            if stop_req.load(Ordering::SeqCst) {
                break;
            }
        }
    }

    // 2. Main Loop
    while !stop_req.load(Ordering::SeqCst) {
        if pause_req.load(Ordering::SeqCst) {
            wait_while_paused(&inner, &notify_hwnd, &stop_req, &pause_req, &last_sent);
            if stop_req.load(Ordering::SeqCst) {
                break;
            }
        }

        // Optional Target Window Safety Guard
        if seq_cfg.require_target_window_focus && !seq_cfg.target_window_keyword.trim().is_empty() {
            let mut warned = false;
            while !stop_req.load(Ordering::SeqCst) && !pause_req.load(Ordering::SeqCst) {
                let fg = get_foreground_window_info();
                if is_window_keyword_matched(&seq_cfg.target_window_keyword, Some(&fg)) {
                    break;
                }
                if !warned {
                    let (idx, total) = {
                        let g = inner.lock().unwrap();
                        (g.current_index, g.items.len())
                    };
                    publish_progress(
                        &inner,
                        &notify_hwnd,
                        AutoSequenceState::WaitingWindow,
                        idx,
                        total,
                        format!(
                            "Menunggu jendela '{}' fokus...",
                            seq_cfg.target_window_keyword
                        ),
                        &last_sent,
                    );
                    warned = true;
                }
                thread::sleep(Duration::from_millis(200));
            }
            if stop_req.load(Ordering::SeqCst) {
                break;
            }
            if pause_req.load(Ordering::SeqCst) {
                continue;
            }
        }

        let (active_idx, total, current_item) = {
            let mut g = inner.lock().unwrap();
            if g.current_index >= g.items.len() {
                if seq_cfg.loop_forever && !g.items.is_empty() {
                    g.current_index = 0;
                } else {
                    completed_naturally = true;
                    break;
                }
            }
            let idx = g.current_index;
            let total = g.items.len();
            let item = g.items[idx].clone();
            (idx, total, item)
        };

        let text_to_send = format_command(&seq_cfg.command_template, &current_item);
        publish_progress(
            &inner,
            &notify_hwnd,
            AutoSequenceState::Running,
            active_idx,
            total,
            format!(
                "Menjalankan ({}/{}): {}",
                active_idx + 1,
                total,
                current_item
            ),
            &last_sent,
        );

        let step = KeybindItem {
            prefix_virtual_key: seq_cfg.prefix_virtual_key,
            text_to_send,
            suffix: seq_cfg.suffix,
            ..Default::default()
        };
        sender.send_keybind(&step, seq_cfg.typing_delay_ms, seq_cfg.prefix_delay_ms);

        last_sent = current_item.clone();
        let next_idx = {
            let mut g = inner.lock().unwrap();
            g.current_index += 1;
            g.current_index
        };

        if next_idx >= total && !seq_cfg.loop_forever {
            completed_naturally = true;
            break;
        }

        publish_progress(
            &inner,
            &notify_hwnd,
            AutoSequenceState::Running,
            if next_idx < total { next_idx } else { 0 },
            total,
            format!(
                "Selesai kirim '{}'. Menunggu {:.1} dtk...",
                current_item,
                seq_cfg.interval_ms as f64 / 1000.0
            ),
            &last_sent,
        );

        let wait_ms = seq_cfg.interval_ms.max(50);
        sleep_interruptible(wait_ms, &stop_req, &pause_req);
    }

    hook.disable_auto_seq_hook();

    let (idx, total) = {
        let g = inner.lock().unwrap();
        (g.current_index, g.items.len())
    };
    if completed_naturally {
        publish_progress(
            &inner,
            &notify_hwnd,
            AutoSequenceState::Completed,
            total,
            total,
            format!("Selesai! Seluruh {} item telah dijalankan.", total),
            &last_sent,
        );
    } else {
        publish_progress(
            &inner,
            &notify_hwnd,
            AutoSequenceState::Idle,
            if idx < total { idx } else { 0 },
            total,
            format!(
                "Dihentikan. Terakhir dikirim: {}",
                if last_sent.is_empty() {
                    "-"
                } else {
                    &last_sent
                }
            ),
            &last_sent,
        );
    }
}
