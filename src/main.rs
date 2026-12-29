#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod ui;
mod update;
fn main() {
    if update::entry() {
        return;
    }
    if let Err(e) = ui::run() {
        let p = matchframe::storage::root();
        let _ = std::fs::create_dir_all(&p);
        let _ = std::fs::write(p.join("startup.log"), e.to_string());
        #[cfg(target_os = "macos")]
        rfd::MessageDialog::new()
            .set_title("MatchFrame")
            .set_description(e.to_string())
            .show();
        #[cfg(windows)]
        unsafe {
            use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::*};
            let _ = MessageBoxW(
                None,
                &HSTRING::from(format!("图形界面未能启动　{e}")),
                &HSTRING::from("MatchFrame"),
                MB_ICONERROR,
            );
        }
    }
}
