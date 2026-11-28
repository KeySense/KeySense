#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{
    altgr_char, copy_selection, foreground_exe, foreground_pid, open, running_apps, send,
    start_hook, wait_modifiers_released,
};
