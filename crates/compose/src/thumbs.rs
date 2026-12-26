//! Live pictures of other windows, drawn by the window manager on top of everything else in ours.
use smooth_motion::{Animated, Spring};
use smooth_shapes::{rect, Rect};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows_numerics::Matrix3x2;

type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

/// Not in the documentation, but what the system's own window switcher is made of. Without it
/// the pictures still work, only their corners are square.
fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

/// The picture of a window as a visual of its own, in full size, and its number.
unsafe fn picture(share: Shared, win: HWND, source: HWND, dev: &IDCompositionDesktopDevice, size: SIZE) -> Option<(IUnknown, isize)> {
    const ENABLE_3D: u32 = 0x400_0000;
    let whole = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
    let p = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
        rcDestination: whole,
        rcSource: whole,
        opacity: 255,
        fVisible: true.into(),
        ..Default::default()
    };
    let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
    if share(win, source, 2, &p, dev.as_raw(), &mut v, &mut id).is_err() || v.is_null() {
        return None;
    }
    Some((IUnknown::from_raw(v), id))
}

struct Tree {
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
}

pub struct Thumbs {
    win: HWND,
    tree: Option<Tree>,
    shown: Vec<Pic>,
}

struct Pic {
    source: isize,
    /// The place it was given, and the part of it that it fills.
    at: Rect,
    fills: Rect,
    k: f32,
    id: isize,
    /// Only with rounded corners.
    page: Option<IDCompositionVisual2>,
    flight: Option<Flight>,
}

/// A window on its way from where it is on the screen to its place among the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flyer {
    pub source: isize,
    pub from: Rect,
    pub to: Rect,
    /// The corners there and here.
    pub round: (f32, f32),
    /// It does not move, it appears.
    pub fade: bool,
}

/// Everything about a picture that moves. The compositor runs the same curves.
struct Flight {
    x: Animated,
    y: Animated,
    k: Animated,
    /// In pixels of the window itself.
    round: Animated,
    alpha: Animated,
    home: Flyer,
    size: (f32, f32),
    slide: IDCompositionTranslateTransform,
    zoom: IDCompositionScaleTransform,
    clip: IDCompositionRectangleClip,
    glow: IDCompositionEffectGroup,
}

/// How long the last bit of a curve takes. A spring never quite arrives, and over a long way what is left
/// when it counts as settled can be seen.
const LANDING: Duration = Duration::from_millis(100);

/// The rest of the curve as pieces: when each starts, in seconds, and `a + bt + ct² + dt³` from there.
fn cubics(a: &Animated, now: Instant) -> Vec<(f64, [f32; 4])> {
    const STEP: Duration = Duration::from_millis(25);
    let mut out = vec![];
    let mut t = Duration::ZERO;
    while !a.settled(now + t) {
        let last = a.settled(now + t + STEP);
        let long = if last { LANDING } else { STEP };
        let ((x, v), (y, w)) = (a.at(now + t), if last { (a.target(), 0.0) } else { a.at(now + t + STEP) });
        let h = long.as_secs_f32();
        out.push((t.as_secs_f64(), [x, v, (3.0 * (y - x) / h - 2.0 * v - w) / h, (2.0 * (x - y) / h + v + w) / (h * h)]));
        t += long;
        if last {
            break;
        }
    }
    out.push((t.as_secs_f64(), [a.target(), 0.0, 0.0, 0.0]));
    out
}

impl Thumbs {
    pub fn new(win: isize) -> Thumbs {
        Thumbs { win: HWND(win as _), tree: None, shown: vec![] }
    }
    fn tree(&mut self) -> Option<&Tree> {
        if self.tree.is_none() {
            self.tree = unsafe {
                (|| -> Result<Tree> {
                    let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
                    let _target = dev.CreateTargetForHwnd(self.win, true)?;
                    let host = dev.CreateVisual()?;
                    _target.SetRoot(&host)?;
                    Ok(Tree { dev, host, _target })
                })()
                .ok()
            };
        }
        self.tree.as_ref()
    }
    /// Fly to these places. One that is shown already turns from where it is, as fast as it is; one that is
    /// not in the list goes. The first is on top.
    pub fn fly(&mut self, list: &[Flyer], on: Option<Spring>) {
        let now = Instant::now();
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.host.SetEffect(None);
            }
        }
        let mut old = std::mem::take(&mut self.shown);
        // From the bottom to the top, as each new one lies on the others.
        for f in list.iter().rev() {
            let known = old.iter().position(|p| p.source == f.source && p.flight.is_some()).map(|i| old.remove(i));
            let pic = match known {
                Some(mut p) => {
                    p.at = f.to;
                    if let Some(l) = &mut p.flight {
                        l.home = *f;
                    }
                    Some(p)
                }
                // Without the undocumented part it is simply there.
                None => self.launch(*f).or_else(|| self.add(f.source, f.to, f.round.1)),
            };
            if let Some(mut p) = pic {
                if let (Some(l), Some(t)) = (&mut p.flight, &self.tree) {
                    l.go(f.to, f.round.1, 1.0, now, on);
                    let _ = l.run(&t.dev, now);
                }
                self.shown.push(p);
            }
        }
        for p in old {
            self.drop_pic(p);
        }
        self.commit();
    }
    /// Everything returns to where the windows are, `first` above the others. When that is done.
    pub fn back(&mut self, first: Option<isize>, on: Option<Spring>) -> Instant {
        let now = Instant::now();
        let Some(t) = &self.tree else { return now };
        let mut far = 1.0f32;
        for p in &mut self.shown {
            let Some(l) = &mut p.flight else { continue };
            let from = l.home.from;
            far = far.max((l.x.value(now) - from.x).abs()).max((l.y.value(now) - from.y).abs());
            l.go(from, l.home.round.0, if l.home.fade { 0.0 } else { 1.0 }, now, on);
            let _ = l.run(&t.dev, now);
            if let (true, Some(page)) = (Some(p.source) == first, &p.page) {
                unsafe {
                    let _ = t.host.RemoveVisual(page);
                    let _ = t.host.AddVisual(page, false, None);
                }
            }
        }
        self.commit();
        // Within two pixels nobody sees the difference any more.
        now + on.map_or(Duration::ZERO, |s| Duration::from_secs_f32(s.settle((2.0 / far).min(0.5)) * 1.3))
    }
    /// All of them fade away together, after a while. `clear` brings the next ones back to full strength.
    pub fn fade(&mut self, after: Duration, time: Duration) {
        let Some(t) = &self.tree else { return };
        let _ = unsafe {
            (|| -> Result<()> {
                let (e, a) = (t.dev.CreateEffectGroup()?, t.dev.CreateAnimation()?);
                let (from, s) = (after.as_secs_f64(), time.as_secs_f32().max(0.001));
                a.AddCubic(0.0, 1.0, 0.0, 0.0, 0.0)?;
                a.AddCubic(from.max(0.001), 1.0, -1.0 / s, 0.0, 0.0)?;
                a.End(from.max(0.001) + s as f64, 0.0)?;
                e.SetOpacity(&a)?;
                t.host.SetEffect(&e)
            })()
        };
        self.commit();
    }
    fn commit(&self) {
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.dev.Commit();
            }
        }
    }
    /// One more picture, still exactly over its window.
    fn launch(&mut self, f: Flyer) -> Option<Pic> {
        let win = self.win;
        let share = shared()?;
        let t = self.tree()?;
        unsafe {
            let source = HWND(f.source as _);
            let plain = DwmRegisterThumbnail(win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            let _ = DwmUnregisterThumbnail(plain);
            if size.cx <= 0 || size.cy <= 0 {
                return None;
            }
            let (v, id) = picture(share, win, source, &t.dev, size)?;
            let made = Flight::new(t, &v, f, (size.cx as f32, size.cy as f32));
            let Ok((flight, page)) = made else {
                let _ = DwmUnregisterThumbnail(id);
                return None;
            };
            Some(Pic { source: f.source, at: f.to, fills: f.to, k: 1.0, id, page: Some(page), flight: Some(flight) })
        }
    }
    /// Show exactly these windows at these places, in pixels of our window. Each is fitted inside its place.
    pub fn show(&mut self, list: &[(isize, Rect)], radius: f32) {
        if self.shown.len() == list.len() && self.shown.iter().zip(list).all(|(a, b)| a.source == b.0 && a.at == b.1) {
            return;
        }
        let mut old = std::mem::take(&mut self.shown);
        for (source, at) in list {
            // Starting over makes it blink, so one that has only moved is moved. Rounding to whole
            // pixels may have changed its size by one.
            let same = |p: &Pic| p.source == *source && (p.at.w - at.w).abs() < 1.5 && (p.at.h - at.h).abs() < 1.5;
            let pic = match old.iter().position(same) {
                Some(i) => Some(old.remove(i).moved(*at)),
                None => self.add(*source, *at, radius),
            };
            self.shown.extend(pic);
        }
        for p in old {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.dev.Commit();
            }
        }
    }
    pub fn clear(&mut self) {
        if self.shown.is_empty() {
            return;
        }
        for p in std::mem::take(&mut self.shown) {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.host.SetEffect(None);
            }
        }
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.dev.Commit();
            }
        }
    }
    fn drop_pic(&self, p: Pic) {
        unsafe {
            let _ = DwmUnregisterThumbnail(p.id);
            if let (Some(v), Some(t)) = (p.page, &self.tree) {
                let _ = t.host.RemoveVisual(&v);
            }
        }
    }
    fn add(&mut self, src: isize, at: Rect, radius: f32) -> Option<Pic> {
        let win = self.win;
        let source = HWND(src as _);
        unsafe {
            let plain = DwmRegisterThumbnail(win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            if size.cx <= 0 || size.cy <= 0 {
                let _ = DwmUnregisterThumbnail(plain);
                return None;
            }
            let (w, h) = (size.cx as f32, size.cy as f32);
            let k = (at.w / w).min(at.h / h).min(1.0);
            let q = at.center((w * k).round(), (h * k).round());
            let q = rect(q.x.round(), q.y.round(), q.w, q.h);
            if let (Some(f), Some(t)) = (shared(), self.tree()) {
                if let Some((v, id)) = picture(f, win, source, &t.dev, size) {
                    if let Ok(page) = place(t, &v, q, k, (w, h), radius) {
                        let _ = DwmUnregisterThumbnail(plain);
                        return Some(Pic { source: src, at, fills: q, k, id, page: Some(page), flight: None });
                    }
                    let _ = DwmUnregisterThumbnail(id);
                }
            }
            let p = Pic { source: src, at, fills: q, k, id: plain, page: None, flight: None };
            p.put();
            Some(p)
        }
    }
}

impl Pic {
    fn moved(mut self, at: Rect) -> Pic {
        self.fills = self.fills.offset(at.x - self.at.x, at.y - self.at.y);
        self.at = at;
        self.put();
        self
    }
    fn put(&self) {
        let q = self.fills;
        unsafe {
            let _ = match &self.page {
                Some(v) => v.SetTransform2(&Matrix3x2 { M11: self.k, M12: 0.0, M21: 0.0, M22: self.k, M31: q.x, M32: q.y }),
                None => {
                    let to = RECT { left: q.x as i32, top: q.y as i32, right: q.right() as i32, bottom: q.bottom() as i32 };
                    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION, rcDestination: to, fVisible: true.into(), ..Default::default() };
                    DwmUpdateThumbnailProperties(self.id, &p)
                }
            };
        }
    }
}

impl Flight {
    fn new(t: &Tree, v: &IUnknown, f: Flyer, size: (f32, f32)) -> Result<(Flight, IDCompositionVisual2)> {
        unsafe {
            let (slide, zoom, clip, glow) = (t.dev.CreateTranslateTransform()?, t.dev.CreateScaleTransform()?, t.dev.CreateRectangleClip()?, t.dev.CreateEffectGroup()?);
            clip.SetLeft2(0.0)?;
            clip.SetTop2(0.0)?;
            clip.SetRight2(size.0)?;
            clip.SetBottom2(size.1)?;
            let both = t.dev.CreateTransformGroup(&[Some(zoom.cast()?), Some(slide.cast()?)])?;
            let page = t.dev.CreateVisual()?;
            page.SetTransform(&both)?;
            page.SetClip(&clip)?;
            if f.fade {
                page.SetEffect(&glow)?;
            }
            page.AddVisual(&v.cast::<IDCompositionVisual2>()?, false, None)?;
            t.host.AddVisual(&page, false, None)?;
            let k = f.from.w / size.0;
            let at = Animated::new;
            let round = f.round.0 / k.max(0.01);
            let l = Flight { x: at(f.from.x), y: at(f.from.y), k: at(k), round: at(round), alpha: at(if f.fade { 0.0 } else { 1.0 }), home: f, size, slide, zoom, clip, glow };
            Ok((l, page))
        }
    }
    fn go(&mut self, to: Rect, round: f32, alpha: f32, now: Instant, on: Option<Spring>) {
        let k = to.w / self.size.0;
        for (a, v) in [(&mut self.x, to.x), (&mut self.y, to.y), (&mut self.k, k), (&mut self.round, round / k.max(0.01)), (&mut self.alpha, alpha)] {
            if a.target() != v {
                a.go(now, v, on);
            }
        }
    }
    /// Hand the curves to the compositor.
    fn run(&self, dev: &IDCompositionDesktopDevice, now: Instant) -> Result<()> {
        unsafe {
            let curve = |a: &Animated| -> Result<IDCompositionAnimation> {
                let c = dev.CreateAnimation()?;
                let v = cubics(a, now);
                let (end, rest) = v.split_last().expect("there is always an end");
                for (t, [a, b, c3, d]) in rest {
                    c.AddCubic(*t, *a, *b, *c3, *d)?;
                }
                if rest.is_empty() {
                    c.AddCubic(0.0, end.1[0], 0.0, 0.0, 0.0)?;
                }
                c.End(end.0.max(0.001), end.1[0])?;
                Ok(c)
            };
            self.slide.SetOffsetX(&curve(&self.x)?)?;
            self.slide.SetOffsetY(&curve(&self.y)?)?;
            let k = curve(&self.k)?;
            self.zoom.SetScaleX(&k)?;
            self.zoom.SetScaleY(&k)?;
            let q = curve(&self.round)?;
            let c = &self.clip;
            c.SetTopLeftRadiusX(&q)?;
            c.SetTopLeftRadiusY(&q)?;
            c.SetTopRightRadiusX(&q)?;
            c.SetTopRightRadiusY(&q)?;
            c.SetBottomLeftRadiusX(&q)?;
            c.SetBottomLeftRadiusY(&q)?;
            c.SetBottomRightRadiusX(&q)?;
            c.SetBottomRightRadiusY(&q)?;
            if self.home.fade {
                self.glow.SetOpacity(&curve(&self.alpha)?)?;
            }
            Ok(())
        }
    }
}

fn place(t: &Tree, v: &IUnknown, at: Rect, k: f32, size: (f32, f32), radius: f32) -> Result<IDCompositionVisual2> {
    unsafe {
        let v: IDCompositionVisual2 = v.cast()?;
        let clip = t.dev.CreateRectangleClip()?;
        clip.SetLeft2(0.0)?;
        clip.SetTop2(0.0)?;
        clip.SetRight2(size.0)?;
        clip.SetBottom2(size.1)?;
        let q = radius / k;
        clip.SetTopLeftRadiusX2(q)?;
        clip.SetTopLeftRadiusY2(q)?;
        clip.SetTopRightRadiusX2(q)?;
        clip.SetTopRightRadiusY2(q)?;
        clip.SetBottomLeftRadiusX2(q)?;
        clip.SetBottomLeftRadiusY2(q)?;
        clip.SetBottomRightRadiusX2(q)?;
        clip.SetBottomRightRadiusY2(q)?;
        let page = t.dev.CreateVisual()?;
        page.SetTransform2(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: at.x, M32: at.y })?;
        page.SetClip(&clip)?;
        page.AddVisual(&v, false, None)?;
        t.host.AddVisual(&page, false, None)?;
        Ok(page)
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_motion::Spring;

    /// Value and speed of the curve at `t` seconds.
    fn read(v: &[(f64, [f32; 4])], t: f32) -> (f32, f32) {
        let (start, [a, b, c, d]) = *v.iter().rev().find(|s| s.0 as f32 <= t).unwrap();
        let t = t - start as f32;
        (a + t * (b + t * (c + t * d)), b + t * (2.0 * c + t * 3.0 * d))
    }
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn cubics_follow_the_spring() {
        let now = Instant::now();
        let mut a = Animated::new(0.0);
        a.go(now, 100.0, Some(Spring::new(15.0, 1.0)));
        let v = cubics(&a, now);
        for n in (0..1200).step_by(5) {
            let (x, _) = read(&v, n as f32 / 1000.0);
            // Not `Animated`, which calls it a day a little early.
            let real = a.spring.sample(0.0, 0.0, 100.0, n as f32 / 1000.0).0;
            assert!((x - real).abs() < 0.25, "{n} ms: {x} for {real}");
        }
    }

    #[test]
    fn turning_round_does_not_jump() {
        let now = Instant::now();
        let mut a = Animated::new(0.0);
        a.go(now, 100.0, Some(Spring::new(15.0, 1.0)));
        let (x, v) = read(&cubics(&a, now), 0.06);
        a.go(now + ms(60), 0.0, Some(Spring::new(19.0, 1.0)));
        let (y, w) = read(&cubics(&a, now + ms(60)), 0.0);
        assert!((x - y).abs() < 0.1 && (v - w).abs() < 1.0, "{x} at {v}, then {y} at {w}");
        assert!(w > 100.0, "it was moving");
    }

    #[test]
    fn far_flights_do_not_end_with_a_jerk() {
        let now = Instant::now();
        let mut a = Animated::new(0.0);
        a.go(now, 2000.0, Some(Spring::new(15.0, 1.0)));
        let v = cubics(&a, now);
        let speeds: Vec<f32> = (200..1000).step_by(5).map(|n| read(&v, n as f32 / 1000.0).1).collect();
        for (n, w) in speeds.windows(2).enumerate() {
            assert!(w[1] < w[0] + 15.0, "faster again {} ms in: {} after {}", 205 + n * 5, w[1], w[0]);
        }
        assert_eq!(read(&v, 2.0), (2000.0, 0.0));
    }
}
