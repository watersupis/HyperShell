pub mod input;
pub mod pty;
pub mod view;

pub use pty::{LocalShellProfile, PtyStreams, detect_local_shells, spawn_local_pty};
pub use view::{NativeTerminalView, TerminalOptions};
