//! A black veil over a screen, for when the least the screen can do itself is still too bright.
//!
//! Clicks go through it, screenshots leave it out, and it goes away with this program.
use crate::util::Monitor;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static WANT: Mutex<Vec<(Monitor, f32)>> = Mutex::new(vec![]);
static THREAD: AtomicU32 = AtomicU32::new(0);
const LOOK: u32 = WM_APP + 1;
/// The least time between two ways to the front, so that two programs that both want it do not fight all day.
const REST: Duration = Duration::from_millis(50);

thread_local! {
    static VEILS: RefCell<Vec<(String, HWND)>> = const { RefCell::new(vec![]) };
    static HOOKS: RefCell<Vec<HWINEVENTHOOK>> = const { RefCell::new(vec![]) };
    /// What stayed above the veils when they last went to the front: Windows keeps layers of its own there.
    static STAYED: RefCell<Vec<isize>> = const { RefCell::new(vec![]) };
    static RAISED: Cell<Option<Instant>> = const { Cell::new(None) };
    static LATER: Cell<usize> = const { Cell::new(0) };
}

/// The screens to darken and by how much, 0–1. All others are left alone.
pub fn show(want: Vec<(Monitor, f32)>) {
    static START: Once = Once::new();
    let none = want.is_empty();
    *WANT.lock().unwrap_or_else(|e| e.into_inner()) = want;
    if !none {
        START.call_once(|| crate::util::thread("veil", run));
    }
    let t = THREAD.load(SeqCst);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, LOOK, WPARAM(0), LPARAM(0));
        }
    }
}

fn run() {
    unsafe {
        let mut m = MSG::default();
        // Only a thread that has looked for messages can be sent any.
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), SeqCst);
        apply();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.hwnd.is_invalid() && m.message == LOOK {
                apply();
            } else {
                DispatchMessageW(&m);
            }
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}
const CLASS: PCWSTR = w!("SmoothVeil");

fn make() -> Option<HWND> {
    unsafe {
        let hi = GetModuleHandleW(None).ok()?;
        // Fails when it is there already, and then that one is used.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let h = CreateWindowExW(ex, CLASS, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None).ok()?;
        let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
        // Or Windows takes it for a program in full screen, and holds back notifications.
        let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
        Some(h)
    }
}

fn apply() {
    let want = WANT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    VEILS.with_borrow_mut(|veils| unsafe {
        veils.retain(|(name, h)| {
            let keep = want.iter().any(|w| w.0.name == *name);
            if !keep {
                let _ = DestroyWindow(*h);
            }
            keep
        });
        for (m, dark) in &want {
            let old = veils.iter().find(|v| v.0 == m.name).map(|v| v.1);
            let Some(h) = old.or_else(make) else { continue };
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), (dark.clamp(0.0, 1.0) * 255.0).round() as u8, LWA_ALPHA);
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), m.x, m.y, m.w, m.h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            if old.is_none() {
                veils.push((m.name.clone(), h));
            }
        }
    });
    let any = VEILS.with_borrow(|v| !v.is_empty());
    HOOKS.with_borrow_mut(|hooks| unsafe {
        if any && hooks.is_empty() {
            for e in [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_SHOW, EVENT_OBJECT_REORDER] {
                hooks.push(SetWinEventHook(e, e, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT));
            }
        } else if !any {
            for h in hooks.drain(..) {
                let _ = UnhookWinEvent(h);
            }
        }
    });
}

/// The visible windows above the lowest veil, the veils themselves left out.
fn above(veils: &[HWND]) -> Vec<isize> {
    let (mut out, mut found) = (vec![], 0);
    unsafe {
        let mut next = GetTopWindow(None);
        while let Ok(h) = next {
            if veils.contains(&h) {
                found += 1;
                if found == veils.len() {
                    return out;
                }
            } else if IsWindowVisible(h).as_bool() {
                out.push(h.0 as isize);
            }
            next = GetWindow(h, GW_HWNDNEXT);
        }
    }
    out
}

/// Menus, tips and the bar itself come up above the veil, and would shine there.
fn cover() {
    let veils: Vec<HWND> = VEILS.with_borrow(|v| v.iter().map(|v| v.1).collect());
    if veils.is_empty() {
        return;
    }
    let up = above(&veils);
    let new = STAYED.with_borrow_mut(|s| {
        s.retain(|h| up.contains(h));
        up.iter().any(|h| !s.contains(h))
    });
    if !new {
        return;
    }
    for h in &veils {
        unsafe {
            let _ = SetWindowPos(*h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
    RAISED.set(Some(Instant::now()));
    STAYED.set(above(&veils));
}

unsafe extern "system" fn hook(_: HWINEVENTHOOK, _: u32, _: HWND, object: i32, _: i32, _: u32, _: u32) {
    if (object != OBJID_WINDOW.0 && object != OBJID_CLIENT.0) || LATER.get() != 0 {
        return;
    }
    if RAISED.get().is_none_or(|t| t.elapsed() >= REST) {
        cover();
    } else {
        LATER.set(unsafe { SetTimer(None, 0, REST.as_millis() as u32, Some(later)) });
    }
}
unsafe extern "system" fn later(_: HWND, _: u32, id: usize, _: u32) {
    unsafe {
        let _ = KillTimer(None, id);
    }
    LATER.set(0);
    cover();
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::*;

    #[test]
    fn a_veil_is_black_and_not_the_grey_of_a_window_frame() {
        unsafe {
            let h = make().unwrap();
            let _ = SetWindowPos(h, None, 0, 0, 20, 20, SWP_NOACTIVATE | SWP_NOZORDER);
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let picture = CreateCompatibleBitmap(screen, 20, 20);
            let old = SelectObject(dc, picture.into());
            let _ = PatBlt(dc, 0, 0, 20, 20, WHITENESS);
            SendMessageW(h, WM_PRINT, Some(WPARAM(dc.0 as usize)), Some(LPARAM((PRF_ERASEBKGND | PRF_CLIENT) as isize)));
            let color = GetPixel(dc, 10, 10);
            SelectObject(dc, old);
            let _ = DeleteObject(picture.into());
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            let _ = DestroyWindow(h);
            assert_eq!(color, COLORREF(0));
        }
    }
}
