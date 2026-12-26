//! How smoothly do pictures of windows fly? `cargo run --release -p smooth-compose --example flight -- 10`
//! opens ten windows of its own, sends their pictures there and back, and closes them again.
use smooth_compose::{Flyer, Thumbs};
use smooth_motion::Spring;
use smooth_shapes::rect;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}
fn pump() {
    unsafe {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&m);
        }
    }
}

fn main() -> Result<()> {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10);
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let module = GetModuleHandleW(None)?;
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let mut wins = vec![];
        for i in 0..n {
            let name = HSTRING::from(format!("SmoothFlight{i}"));
            let brush = CreateSolidBrush(COLORREF(0x202020 + (i as u32 * 0x0b1d35) % 0x9f9f9f));
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: PCWSTR(name.as_ptr()), hbrBackground: brush, ..Default::default() });
            let (w, h) = [(sw * 3 / 4, sh * 3 / 4), (900, 700), (600, 900), (1200, 500)][i % 4];
            let (x, y) = ((i as i32 * 137) % (sw - w).max(1), (i as i32 * 71) % (sh - h).max(1));
            let h = CreateWindowExW(WS_EX_NOACTIVATE, &name, &name, WS_OVERLAPPEDWINDOW, x, y, w, h, None, None, Some(module.into()), None)?;
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            wins.push(h);
        }
        let class = w!("SmoothFlightView");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: class, ..Default::default() });
        let ex = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP;
        let view = CreateWindowExW(ex, class, class, WS_POPUP, 0, 0, sw, sh, None, None, Some(module.into()), None)?;
        let _ = ShowWindow(view, SW_SHOWNOACTIVATE);
        let settle = Instant::now();
        while settle.elapsed() < Duration::from_millis(700) {
            pump();
            let _ = DwmFlush();
        }

        let mut list = vec![];
        let cols = (n as f32).sqrt().ceil() as usize;
        let cell = (sw as f32 / cols as f32, sh as f32 / n.div_ceil(cols) as f32);
        for (i, h) in wins.iter().enumerate() {
            let mut r = RECT::default();
            DwmGetWindowAttribute(*h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32)?;
            let t = DwmRegisterThumbnail(view, *h)?;
            let s = DwmQueryThumbnailSourceSize(t)?;
            let _ = DwmUnregisterThumbnail(t);
            let (w, h2) = (r.right - r.left, r.bottom - r.top);
            if i < 4 {
                println!("window {i}: frame {w}x{h2}, picture {}x{}", s.cx, s.cy);
            }
            let k = (cell.0 * 0.85 / w as f32).min(cell.1 * 0.85 / h2 as f32).min(1.0);
            let to = rect((i % cols) as f32 * cell.0 + 20.0, (i / cols) as f32 * cell.1 + 20.0, w as f32 * k, h2 as f32 * k);
            list.push(Flyer { source: h.0 as _, from: rect(r.left as f32, r.top as f32, w as f32, h2 as f32), to, round: (8.0, 9.0), fade: false });
        }

        let mut time = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
        DwmGetCompositionTimingInfo(HWND::default(), &mut time)?;
        let period = 1000.0 * time.rateRefresh.uiDenominator as f64 / time.rateRefresh.uiNumerator.max(1) as f64;
        let mut thumbs = Thumbs::new(view.0 as _);
        let watch = |frames: &mut Vec<f64>| {
            let start = Instant::now();
            let _ = DwmFlush();
            let mut last = Instant::now();
            while start.elapsed() < Duration::from_millis(550) {
                pump();
                let _ = DwmFlush();
                frames.push(last.elapsed().as_secs_f64() * 1000.0);
                last = Instant::now();
            }
        };
        // The same without anything moving: what this computer does anyway.
        let mut idle = vec![];
        for _ in 0..3 {
            watch(&mut idle);
        }
        let (mut frames, mut starts) = (vec![], vec![]);
        for _ in 0..5 {
            for out in [true, false] {
                let t = Instant::now();
                if out {
                    thumbs.fly(&list, Some(Spring::new(15.0, 1.0)));
                } else {
                    thumbs.back(None, Some(Spring::new(19.0, 1.0)));
                }
                starts.push(t.elapsed().as_secs_f64() * 1000.0);
                watch(&mut frames);
            }
            thumbs.clear();
        }
        println!("{n} windows, {:.1} Hz ({period:.2} ms)", 1000.0 / period);
        for (name, v, flights) in [("still", &idle, 3.0), ("flying", &frames, 10.0)] {
            let long = v.iter().filter(|f| **f > period * 1.5).count();
            println!("{name}: {} frames, {long} long ({:.2} per flight), worst {:.1} ms", v.len(), long as f64 / flights, v.iter().copied().fold(0.0, f64::max));
        }
        println!("setting off: worst {:.1} ms", starts.iter().copied().fold(0.0, f64::max));
        for h in wins.into_iter().chain([view]) {
            let _ = DestroyWindow(h);
        }
    }
    Ok(())
}
