//! Windows backend: `EnumWindows` to find app windows, `SetParent` to embed.
//!
//! A window is embedded by stripping its frame styles, adding `WS_CHILD` and
//! re-parenting it into the launcher window. The original styles, rectangle
//! and parent are kept so [`Embedder::release`] puts the window back on the
//! desktop exactly as it was; releasing everything on exit keeps an app from
//! being trapped in a launcher that is gone.

use crate::{
    NativeApp, NativeRect, NativeTarget, NativeWindow, ALREADY_EMBEDDED, APP_NOT_FOUND,
    WINDOW_NOT_FOUND,
};
use dockpanda_core::native::app_id;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    core::{BOOL, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, RECT},
        Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        System::Threading::{
            GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::{
            Input::KeyboardAndMouse::SetFocus,
            WindowsAndMessaging::{
                EnumWindows, GetClassNameW, GetWindow, GetWindowLongPtrW, GetWindowRect,
                GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
                IsWindowVisible, SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow,
                GWL_EXSTYLE, GWL_STYLE, GW_OWNER, HWND_TOP, SWP_FRAMECHANGED, SWP_HIDEWINDOW,
                SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_RESTORE, WS_CAPTION, WS_CHILD,
                WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
                WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
            },
        },
    },
};

/// `Ok` on Windows.
pub fn availability() -> Result<(), &'static str> {
    Ok(())
}

fn hwnd_from(id: &str) -> Option<HWND> {
    id.parse::<usize>().ok().map(|raw| HWND(raw as *mut _))
}

fn id_of(hwnd: HWND) -> String {
    (hwnd.0 as usize).to_string()
}

fn text_of(hwnd: HWND) -> String {
    // SAFETY: plain Win32 calls on a handle; a dead handle just reads empty.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
    }
}

fn class_of(hwnd: HWND) -> String {
    // SAFETY: as above.
    unsafe {
        let mut buf = [0u16; 256];
        let copied = GetClassNameW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
    }
}

fn rect_of(hwnd: HWND) -> NativeRect {
    let mut rect = RECT::default();
    // SAFETY: `rect` outlives the call.
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return NativeRect::default();
    }
    NativeRect {
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    }
}

fn exe_of(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed before returning; the buffer length is passed in.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 32_768];
        let mut size = buf.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(process);
        result.ok()?;
        Some(String::from_utf16_lossy(&buf[..size as usize]))
    }
}

/// A window the launcher may list and embed.
struct Candidate {
    window: NativeWindow,
    exe_path: String,
}

/// Visible, unowned, titled, not a tool window, not cloaked, not ours, and
/// owned by a process we can read the path of (an elevated app's window cannot
/// be re-parented from a normal launcher anyway).
fn describe(hwnd: HWND, own_pid: u32) -> Option<Candidate> {
    // SAFETY: Win32 queries on a handle; any of them failing means "not a candidate".
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        if GetWindow(hwnd, GW_OWNER).is_ok() {
            return None;
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if style & WS_CHILD.0 != 0 || ex_style & WS_EX_TOOLWINDOW.0 != 0 {
            return None;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return None;
        }
        let title = text_of(hwnd);
        if title.trim().is_empty() {
            return None;
        }
        let class_name = class_of(hwnd);
        if class_name == "Progman" || class_name == "WorkerW" {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == own_pid {
            return None;
        }
        let exe_path = exe_of(pid)?;
        Some(Candidate {
            window: NativeWindow {
                id: id_of(hwnd),
                title,
                class_name,
                rect: rect_of(hwnd),
            },
            exe_path,
        })
    }
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `&mut Vec<HWND>` handed to EnumWindows below.
    let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    list.push(hwnd);
    BOOL(1)
}

fn candidates() -> Result<Vec<Candidate>, String> {
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: the callback only runs during this call, and `handles` outlives it.
    unsafe {
        EnumWindows(
            Some(collect),
            LPARAM(&mut handles as *mut Vec<HWND> as isize),
        )
    }
    .map_err(|e| format!("Could not list windows: {e}"))?;
    // SAFETY: trivial query.
    let own = unsafe { GetCurrentProcessId() };
    Ok(handles
        .into_iter()
        .filter_map(|hwnd| describe(hwnd, own))
        .collect())
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_owned()
}

/// Running programs that show at least one embeddable window, grouped by
/// executable path and sorted by name.
pub fn list_apps() -> Result<Vec<NativeApp>, String> {
    let mut apps: HashMap<String, NativeApp> = HashMap::new();
    for candidate in candidates()? {
        let id = app_id(&candidate.exe_path);
        apps.entry(id.clone())
            .and_modify(|app| app.window_count += 1)
            .or_insert_with(|| NativeApp {
                id,
                name: file_name(&candidate.exe_path),
                exe_path: candidate.exe_path.clone(),
                window_count: 1,
            });
    }
    let mut apps: Vec<NativeApp> = apps.into_values().collect();
    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.exe_path.cmp(&b.exe_path))
    });
    Ok(apps)
}

/// The windows of one app from [`list_apps`]; `app_not_found` when it has none.
pub fn list_windows(app_id_value: &str) -> Result<Vec<NativeWindow>, String> {
    let windows: Vec<NativeWindow> = candidates()?
        .into_iter()
        .filter(|c| app_id(&c.exe_path) == app_id_value)
        .map(|c| c.window)
        .collect();
    if windows.is_empty() {
        Err(APP_NOT_FOUND.into())
    } else {
        Ok(windows)
    }
}

/// The first window of the target's program whose title matches.
pub fn find_window(target: &NativeTarget) -> Option<NativeWindow> {
    candidates()
        .ok()?
        .into_iter()
        .find(|c| target.matches_exe(&c.exe_path) && target.matches_title(&c.window.title))
        .map(|c| c.window)
}

/// Starts a program without waiting for it.
pub fn launch(exe_path: &str) -> Result<(), String> {
    std::process::Command::new(exe_path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not start the app: {e}"))
}

/// Waits for a window matching the target to appear.
pub fn wait_for_window(target: &NativeTarget, timeout: Duration) -> Option<NativeWindow> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(window) = find_window(target) {
            return Some(window);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// What it takes to put a window back the way it was.
struct Saved {
    style: isize,
    ex_style: isize,
    rect: NativeRect,
}

/// Windows currently embedded, by native window id.
#[derive(Default)]
pub struct Embedder {
    embedded: Mutex<HashMap<String, Saved>>,
}

impl Drop for Embedder {
    fn drop(&mut self) {
        self.release_all();
    }
}

fn set_pos(
    hwnd: HWND,
    rect: NativeRect,
    flags: windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS,
) -> Result<(), String> {
    // SAFETY: plain Win32 call; failure is reported, not assumed away.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOP),
            rect.x,
            rect.y,
            rect.width.max(1),
            rect.height.max(1),
            flags,
        )
    }
    .map_err(|e| format!("Could not place the window: {e}"))
}

impl Embedder {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, Saved>>, String> {
        self.embedded
            .lock()
            .map_err(|_| "Embedded window list lock poisoned".to_owned())
    }

    /// Re-parents a listed window into `parent` (the launcher window handle)
    /// at `rect`, in client pixels of the parent. Only a window that passes the
    /// same checks as the listing can be embedded.
    pub fn embed(
        &self,
        window_id: &str,
        parent: isize,
        rect: NativeRect,
    ) -> Result<NativeWindow, String> {
        let hwnd = hwnd_from(window_id).ok_or_else(|| WINDOW_NOT_FOUND.to_owned())?;
        let mut embedded = self.lock()?;
        if embedded.contains_key(window_id) {
            return Err(ALREADY_EMBEDDED.into());
        }
        // SAFETY: trivial query.
        let own = unsafe { GetCurrentProcessId() };
        let candidate = describe(hwnd, own).ok_or_else(|| WINDOW_NOT_FOUND.to_owned())?;
        // SAFETY: Win32 calls on a validated window; every failure path below
        // puts the styles back before returning.
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let saved = Saved {
                style: GetWindowLongPtrW(hwnd, GWL_STYLE),
                ex_style: GetWindowLongPtrW(hwnd, GWL_EXSTYLE),
                rect: rect_of(hwnd),
            };
            let strip = WS_CAPTION.0
                | WS_THICKFRAME.0
                | WS_POPUP.0
                | WS_SYSMENU.0
                | WS_MINIMIZEBOX.0
                | WS_MAXIMIZEBOX.0;
            let style =
                (saved.style as u32 & !strip) | WS_CHILD.0 | WS_VISIBLE.0 | WS_CLIPSIBLINGS.0;
            let ex_style = saved.ex_style as u32 & !WS_EX_APPWINDOW.0;
            // Child style first, as SetParent leaves WS_CHILD/WS_POPUP alone.
            SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style as isize);
            if let Err(e) = SetParent(hwnd, Some(HWND(parent as *mut _))) {
                SetWindowLongPtrW(hwnd, GWL_STYLE, saved.style);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, saved.ex_style);
                return Err(format!("Could not embed the window: {e}"));
            }
            if let Err(e) = set_pos(
                hwnd,
                rect,
                SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            ) {
                let _ = restore(hwnd, &saved);
                return Err(e);
            }
            embedded.insert(window_id.to_owned(), saved);
        }
        let mut window = candidate.window;
        window.rect = rect;
        Ok(window)
    }

    /// Moves and resizes an embedded window inside its parent.
    pub fn set_bounds(&self, window_id: &str, rect: NativeRect) -> Result<(), String> {
        let hwnd = self.embedded_hwnd(window_id)?;
        set_pos(hwnd, rect, SWP_NOACTIVATE | SWP_NOZORDER)
    }

    /// Shows an embedded window at `rect` and raises it above its siblings.
    pub fn show(&self, window_id: &str, rect: NativeRect) -> Result<(), String> {
        let hwnd = self.embedded_hwnd(window_id)?;
        set_pos(hwnd, rect, SWP_NOACTIVATE | SWP_SHOWWINDOW)
    }

    pub fn hide(&self, window_id: &str) -> Result<(), String> {
        let hwnd = self.embedded_hwnd(window_id)?;
        let rect = rect_of(hwnd);
        set_pos(hwnd, rect, SWP_NOACTIVATE | SWP_NOZORDER | SWP_HIDEWINDOW)
    }

    pub fn focus(&self, window_id: &str) -> Result<(), String> {
        let hwnd = self.embedded_hwnd(window_id)?;
        // SAFETY: plain Win32 call; the window is ours to focus as its parent's child.
        unsafe { SetFocus(Some(hwnd)) }
            .map(|_| ())
            .map_err(|e| format!("Could not focus the window: {e}"))
    }

    /// False once the app closed the window (or exited).
    pub fn is_alive(&self, window_id: &str) -> bool {
        hwnd_from(window_id)
            // SAFETY: trivial query.
            .is_some_and(|hwnd| unsafe { IsWindow(Some(hwnd)) }.as_bool())
    }

    pub fn title(&self, window_id: &str) -> Option<String> {
        hwnd_from(window_id)
            .filter(|_| self.is_alive(window_id))
            .map(text_of)
    }

    /// Puts one window back on the desktop. A window that is already gone is
    /// simply forgotten.
    pub fn release(&self, window_id: &str) -> Result<(), String> {
        let saved = self.lock()?.remove(window_id);
        let (Some(saved), Some(hwnd)) = (saved, hwnd_from(window_id)) else {
            return Ok(());
        };
        // SAFETY: trivial query.
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return Ok(());
        }
        restore(hwnd, &saved)
    }

    /// Releases every embedded window. Safe to call more than once.
    pub fn release_all(&self) {
        let ids: Vec<String> = match self.embedded.lock() {
            Ok(map) => map.keys().cloned().collect(),
            Err(poisoned) => poisoned.into_inner().keys().cloned().collect(),
        };
        for id in ids {
            let _ = self.release(&id);
        }
    }

    fn embedded_hwnd(&self, window_id: &str) -> Result<HWND, String> {
        if !self.lock()?.contains_key(window_id) {
            return Err(WINDOW_NOT_FOUND.into());
        }
        let hwnd = hwnd_from(window_id).ok_or_else(|| WINDOW_NOT_FOUND.to_owned())?;
        // SAFETY: trivial query.
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return Err(WINDOW_NOT_FOUND.into());
        }
        Ok(hwnd)
    }
}

/// Detaches the window from the launcher and brings its old frame back.
fn restore(hwnd: HWND, saved: &Saved) -> Result<(), String> {
    // A rectangle taken while minimized or off screen would strand the window.
    let rect = if saved.rect.width < 100 || saved.rect.height < 100 || saved.rect.x <= -30_000 {
        NativeRect {
            x: 100,
            y: 100,
            width: 900,
            height: 600,
        }
    } else {
        saved.rect
    };
    // SAFETY: Win32 calls on a window that exists; SetParent(None) first, then
    // the original styles (which drop WS_CHILD and bring WS_POPUP back).
    unsafe {
        SetParent(hwnd, None).map_err(|e| format!("Could not release the window: {e}"))?;
        SetWindowLongPtrW(hwnd, GWL_STYLE, saved.style);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, saved.ex_style);
    }
    set_pos(
        hwnd,
        rect,
        SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    )
}
