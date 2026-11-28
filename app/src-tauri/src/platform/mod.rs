#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{foreground_exe, foreground_pid, send, start_hook};
