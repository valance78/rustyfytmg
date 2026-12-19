//! Background sampling thread. All expensive Windows API work happens here so the
//! immediate-mode UI never blocks on process, service, registry or PDH queries.

use crate::model::{Action, Command, Notice, Snapshot};
use crate::platform;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub struct SamplerHandle {
    snapshot: Arc<Mutex<Arc<Snapshot>>>,
    tx: Sender<Command>,
}

impl SamplerHandle {
    pub fn spawn(interval_ms: u64, paused: bool) -> Self {
        let (tx, rx) = mpsc::channel::<Command>();
        let snapshot = Arc::new(Mutex::new(Arc::new(Snapshot::default())));
        let slot = Arc::clone(&snapshot);

        thread::Builder::new()
            .name("rustyfytmg-sampler".to_string())
            .spawn(move || sampler_loop(rx, slot, interval_ms, paused))
            .expect("failed to start sampler thread");

        Self { snapshot, tx }
    }

    pub fn latest(&self) -> Arc<Snapshot> {
        match self.snapshot.lock() {
            Ok(guard) => Arc::clone(&guard),
            Err(poisoned) => Arc::clone(&poisoned.into_inner()),
        }
    }

    pub fn set_speed(&self, interval_ms: u64, paused: bool) {
        let _ = self.tx.send(Command::SetSpeed { interval_ms, paused });
    }

    pub fn refresh(&self) {
        let _ = self.tx.send(Command::Refresh);
    }

    pub fn act(&self, action: Action) {
        let _ = self.tx.send(Command::Action(action));
    }
}

fn sampler_loop(
    rx: mpsc::Receiver<Command>,
    slot: Arc<Mutex<Arc<Snapshot>>>,
    mut interval_ms: u64,
    mut paused: bool,
) {
    let mut backend = platform::create_backend();
    let mut next_due = Instant::now();
    let mut force_sample = true;
    let mut seq: u64 = 0;
    let mut notice: Option<Notice> = None;
    let mut notice_seq: u64 = 0;

    loop {
        let now = Instant::now();
        if force_sample || (!paused && now >= next_due) {
            let mut snap = backend.sample();
            seq = seq.wrapping_add(1);
            snap.seq = seq;
            snap.notice = notice.clone();
            match slot.lock() {
                Ok(mut guard) => *guard = Arc::new(snap),
                Err(poisoned) => *poisoned.into_inner() = Arc::new(snap),
            }
            force_sample = false;
            let effective = if paused { 0 } else { interval_ms.max(100) };
            if paused {
                next_due = Instant::now() + Duration::from_secs(86_400);
            } else {
                next_due = Instant::now() + Duration::from_millis(effective);
            }
            continue;
        }

        let wait = if paused {
            Duration::from_secs(3_600)
        } else {
            next_due.saturating_duration_since(Instant::now())
        };

        match rx.recv_timeout(wait) {
            Ok(first) => {
                let mut commands = vec![first];
                while let Ok(cmd) = rx.try_recv() {
                    commands.push(cmd);
                }
                for cmd in commands {
                    match cmd {
                        Command::Refresh => force_sample = true,
                        Command::SetSpeed {
                            interval_ms: new_interval,
                            paused: new_paused,
                        } => {
                            interval_ms = new_interval;
                            if paused != new_paused || (new_paused && !paused) {
                                paused = new_paused;
                                if !paused {
                                    next_due = Instant::now();
                                }
                            } else {
                                paused = new_paused;
                                if !paused {
                                    next_due = Instant::now() + Duration::from_millis(interval_ms.max(100));
                                }
                            }
                        }
                        Command::Action(action) => {
                            let (text, error) = backend.apply(action);
                            notice_seq = notice_seq.wrapping_add(1);
                            notice = Some(Notice {
                                seq: notice_seq,
                                text,
                                error,
                            });
                            force_sample = true;
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                // The next loop iteration samples if the timer is due.
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}
