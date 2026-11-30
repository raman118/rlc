//! Windows shell entry point: keep the CLI binary usable without a console popup.
#![cfg_attr(windows, windows_subsystem = "windows")]
fn main() -> std::io::Result<()> {
    let binary =
        std::env::current_exe()?.with_file_name(if cfg!(windows) { "rlc.exe" } else { "rlc" });
    let mut command = std::process::Command::new(binary);
    command.arg("gui").args(std::env::args_os().skip(1));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW; child creates its media window.
    }
    let status = command.status()?;
    std::process::exit(status.code().unwrap_or(1));
}
