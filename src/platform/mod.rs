//! Platform backend selection. Windows uses native Win32 APIs; every other OS
//! gets a deterministic demo backend so the UI can be previewed and developed.

use crate::model::{Action, Snapshot};

pub trait Backend: Send {
    fn sample(&mut self) -> Snapshot;
    fn apply(&mut self, action: Action) -> (String, bool);
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub fn create_backend() -> Box<dyn Backend> {
    Box::new(windows::WindowsBackend::new())
}

#[cfg(not(windows))]
mod fallback;
#[cfg(not(windows))]
pub fn create_backend() -> Box<dyn Backend> {
    Box::new(fallback::DemoBackend::new())
}
