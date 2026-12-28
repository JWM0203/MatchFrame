use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::Cell;
use std::sync::{
    atomic::{AtomicU32, Ordering},
    OnceLock,
};
use windows::Win32::{
    Foundation::{HWND as ComWindow, RPC_E_CHANGED_MODE},
    System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    },
    UI::Shell::{ITaskbarList, TaskbarList},
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
static ACTION: AtomicU32 = AtomicU32::new(0);
static CTX: OnceLock<egui::Context> = OnceLock::new();
static RESTART: AtomicU32 = AtomicU32::new(0);
static BUTTON_CREATED: AtomicU32 = AtomicU32::new(0);
const TRAY: u32 = WM_APP + 74;
const QUERY_TASKBAR: u32 = TRAY + 2;
const REFRESH_TASKBAR: u32 = TRAY + 3;
thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static REGISTERED: Cell<bool> = const { Cell::new(false) };
    static SHOW_TASKBAR: Cell<bool> = const { Cell::new(true) };
    static TASKBAR_OK: Cell<bool> = const { Cell::new(true) };
}

pub fn available() -> bool {
    REGISTERED.get()
}

// Use the same shell interface as winit's set_skip_taskbar. Changing the
// extended window style would also change the caption and Alt+Tab behavior.
unsafe fn taskbar_tab(w: HWND, show: bool) -> bool {
    let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    if init.is_err() && init != RPC_E_CHANGED_MODE {
        return false;
    }
    let result = (|| -> windows::core::Result<()> {
        let bar: ITaskbarList = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        bar.HrInit()?;
        let hwnd = ComWindow(w as isize);
        if show {
            bar.AddTab(hwnd)
        } else {
            bar.DeleteTab(hwnd)
        }
    })();
    if init.is_ok() {
        CoUninitialize();
    }
    result.is_ok()
}

pub fn set_taskbar(show: bool) -> bool {
    let w = WINDOW.get();
    if w.is_null() {
        return show;
    }
    unsafe {
        if !show && (!available() || Shell_NotifyIconW(NIM_MODIFY, &data(w)) == 0) {
            return false;
        }
        if !taskbar_tab(w, show) {
            return false;
        }
    }
    SHOW_TASKBAR.set(show);
    TASKBAR_OK.set(true);
    true
}
fn wide(v: &str) -> Vec<u16> {
    v.encode_utf16().chain([0]).collect()
}
unsafe fn data(w: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = std::mem::zeroed();
    d.cbSize = std::mem::size_of_val(&d) as u32;
    d.hWnd = w;
    d.uID = 1;
    d.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    d.uCallbackMessage = TRAY;
    d.hIcon = LoadIconW(GetModuleHandleW(std::ptr::null()), 1usize as _);
    let label = wide("MatchFrame · 足球复盘");
    d.szTip[..label.len()].copy_from_slice(&label);
    d
}
pub fn action() -> u32 {
    ACTION.swap(0, Ordering::AcqRel)
}
unsafe fn notify(w: HWND, choice: u32) {
    if choice == 0 {
        return;
    }
    if choice == 4 {
        ShowWindow(w, SW_HIDE);
    } else {
        if IsIconic(w) != 0 {
            ShowWindow(w, SW_RESTORE);
        } else {
            ShowWindow(w, SW_SHOW);
        }
        SetForegroundWindow(w);
    }
    ACTION.store(choice, Ordering::Release);
    if let Some(c) = CTX.get() {
        c.request_repaint()
    }
}
unsafe extern "system" fn subclass(
    w: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == TRAY + 1 && wp == 1 {
        return Shell_NotifyIconW(NIM_MODIFY, &data(w)) as isize;
    }
    if msg == QUERY_TASKBAR && wp == 1 {
        return match (TASKBAR_OK.get(), SHOW_TASKBAR.get()) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => 2,
        };
    }
    if msg == REFRESH_TASKBAR {
        if !SHOW_TASKBAR.get() && available() && IsWindowVisible(w) != 0 {
            TASKBAR_OK.set(taskbar_tab(w, false));
        }
        return 0;
    }
    if msg == WM_COMMAND && (47001..=47005).contains(&wp) {
        notify(w, (wp - 47000) as u32);
        return 0;
    }
    if msg == TRAY && wp == 1 {
        match lp as u32 {
            WM_LBUTTONUP => notify(w, 1),
            WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                for (id, label) in [
                    (1, "显示复盘台"),
                    (2, "打开录像或工程…"),
                    (3, "设置…"),
                    (4, "最小化到托盘"),
                    (5, "退出 MatchFrame"),
                ] {
                    if id == 5 {
                        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                    }
                    AppendMenuW(menu, MF_STRING, id + 47000, wide(label).as_ptr());
                }
                let mut p = POINT { x: 0, y: 0 };
                GetCursorPos(&mut p);
                SetForegroundWindow(w);
                TrackPopupMenu(
                    menu,
                    TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                    p.x,
                    p.y,
                    0,
                    w,
                    std::ptr::null(),
                );
                DestroyMenu(menu);
                PostMessageW(w, WM_NULL, 0, 0);
            }
            _ => {}
        }
        return 0;
    }
    if msg == RESTART.load(Ordering::Relaxed) && msg != 0 {
        // winit reapplies its default taskbar state while processing this message.
        let result = DefSubclassProc(w, msg, wp, lp);
        let d = data(w);
        let ready = Shell_NotifyIconW(NIM_ADD, &d) != 0 || Shell_NotifyIconW(NIM_MODIFY, &d) != 0;
        REGISTERED.set(ready);
        if ready {
            PostMessageW(w, REFRESH_TASKBAR, 0, 0);
        } else {
            // Never leave a hidden window without a working restore path.
            notify(w, 1);
            TASKBAR_OK.set(set_taskbar(true));
        }
        return result;
    }
    if !SHOW_TASKBAR.get()
        && ((msg == WM_SHOWWINDOW && wp != 0)
            || (msg == BUTTON_CREATED.load(Ordering::Relaxed) && msg != 0))
    {
        PostMessageW(w, REFRESH_TASKBAR, 0, 0);
    }
    if msg == WM_NCDESTROY {
        REGISTERED.set(false);
        WINDOW.set(std::ptr::null_mut());
        Shell_NotifyIconW(NIM_DELETE, &data(w));
        RemoveWindowSubclass(w, Some(subclass), 72);
    }
    DefSubclassProc(w, msg, wp, lp)
}
pub fn init(cc: &eframe::CreationContext<'_>, show_taskbar: bool) -> bool {
    let Ok(handle) = cc.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return false;
    };
    let _ = CTX.set(cc.egui_ctx.clone());
    let w = h.hwnd.get() as HWND;
    unsafe {
        let d = data(w);
        let debug = |msg: &str| {
            if let Some(path) = std::env::var_os("MATCHFRAME_HOME") {
                let path = std::path::PathBuf::from(path);
                let _ = std::fs::create_dir_all(&path);
                let _ = std::fs::write(path.join("tray-test.txt"), msg);
            }
        };
        if d.hIcon.is_null() {
            debug("missing resource icon");
            return false;
        }
        SendMessageW(w, WM_SETICON, ICON_BIG as usize, d.hIcon as isize);
        SendMessageW(w, WM_SETICON, ICON_SMALL as usize, d.hIcon as isize);
        RESTART.store(
            RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            Ordering::Relaxed,
        );
        BUTTON_CREATED.store(
            RegisterWindowMessageW(wide("TaskbarButtonCreated").as_ptr()),
            Ordering::Relaxed,
        );
        let ok = SetWindowSubclass(w, Some(subclass), 72, 0) != 0;
        let added = ok && Shell_NotifyIconW(NIM_ADD, &d) != 0;
        let err = GetLastError();
        if ok {
            WINDOW.set(w);
            REGISTERED.set(added);
        }
        if added && !show_taskbar {
            // eframe may keep the window hidden until the first frame is ready.
            SHOW_TASKBAR.set(false);
            TASKBAR_OK.set(false);
            PostMessageW(w, REFRESH_TASKBAR, 0, 0);
        }
        let id = NOTIFYICONIDENTIFIER {
            cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: w,
            uID: 1,
            guidItem: std::mem::zeroed(),
        };
        let mut r: RECT = std::mem::zeroed();
        let hr = Shell_NotifyIconGetRect(&id, &mut r);
        debug(&format!(
            "hwnd={} subclass={} icon={} size={} added={} err={} hr={:#x} left={}",
            w as usize, ok, d.hIcon as usize, d.cbSize, added, err, hr, r.left
        ));
        added
    }
}
