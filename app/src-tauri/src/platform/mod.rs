#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{
    foreground_exe, foreground_pid, running_apps, send, start_hook, wait_modifiers_released,
};
