//! Alt+Tab: every window leaves its place and joins the others on the wallpaper, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_compose::Flyer;
use smooth_core::config::{Edge, Gap, MotionSpeed, Tiles};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};

/// Around the picture, and above it for the title.
const PAD: f32 = 7.0;
const HEAD: f32 = 32.0;
/// The least room for a title.
const LEAST: f32 = 82.0;
/// What a window without a picture is taken for.
const UNSEEN: (f32, f32) = (480.0, 300.0);

fn aspect((w, h): (f32, f32)) -> f32 {
    (w / h.max(1.0)).clamp(0.4, 3.2)
}
/// How wide the tile of such a window is when its picture may be `h` high.
fn wide(size: (f32, f32), h: f32) -> f32 {
    (h.min(size.1) * aspect(size)).max(LEAST) + 2.0 * PAD
}
/// Rows of at most `room`, in order: how many tiles each of them has.
fn rows(widths: &[f32], room: f32, gap: f32) -> Vec<usize> {
    let mut out = vec![];
    let mut used = f32::MAX;
    for w in widths {
        if used + gap + w > room {
            out.push(0);
            used = -gap;
        }
        used += gap + w;
        *out.last_mut().unwrap() += 1;
    }
    out
}
/// The largest value up to `top` that is good enough, if smaller ones always are as well.
fn most(least: f32, top: f32, good: impl Fn(f32) -> bool) -> f32 {
    if good(top) {
        return top;
    }
    let (mut a, mut b) = (least, top);
    for _ in 0..24 {
        let m = (a + b) / 2.0;
        *(if good(m) { &mut a } else { &mut b }) = m;
    }
    a
}

/// A tile for each window: rows of pictures equally high, each as wide as its window is, as large as fits.
pub fn arrange(sizes: &[(f32, f32)], area: Rect, tiles: Tiles, gap: Gap) -> Vec<Rect> {
    let top = match tiles {
        Tiles::Small => 180.0,
        Tiles::Normal => 270.0,
        Tiles::Large => 380.0,
    };
    let gap = match gap {
        Gap::Tight => 12.0,
        Gap::Normal => 24.0,
        Gap::Wide => 40.0,
    };
    let widths = |h: f32| -> Vec<f32> { sizes.iter().map(|s| wide(*s, h)).collect() };
    let high = |h: f32, n: usize| n as f32 * (h + HEAD + PAD + gap) - gap;
    let fits = |h: f32| {
        let w = widths(h);
        w.iter().all(|w| *w <= area.w) && high(h, rows(&w, area.w, gap).len()) <= area.h
    };
    let h = most(1.0, top, fits);
    let w = widths(h);
    // As many rows as it takes, but about equally long ones.
    let n = rows(&w, area.w, gap).len();
    let least = w.iter().copied().fold(0.0, f32::max);
    let room = area.w - most(0.0, (area.w - least).max(0.0), |less| rows(&w, area.w - less, gap).len() <= n);
    let mut out = vec![];
    let mut y = area.cy() - high(h, n) / 2.0;
    let mut rest = &w[..];
    for k in rows(&w, room, gap) {
        let (row, more) = rest.split_at(k);
        let mut x = area.cx() - (row.iter().sum::<f32>() + gap * (k - 1) as f32) / 2.0;
        for w in row {
            out.push(rect(x, y, *w, h + HEAD + PAD));
            x += w + gap;
        }
        y += h + HEAD + PAD + gap;
        rest = more;
    }
    out
}
/// Where in its tile the picture of a window goes. It is never larger than the window.
pub fn picture(tile: Rect, (w, h): (f32, f32)) -> Rect {
    let room = rect(tile.x + PAD, tile.y + HEAD, tile.w - 2.0 * PAD, tile.h - HEAD - PAD);
    let k = (room.w / w.max(1.0)).min(room.h / h.max(1.0)).min(1.0);
    room.center(w * k, h * k)
}

fn size_of(st: &State, h: isize) -> (f32, f32) {
    let seen = st.wins.iter().any(|w| w.hwnd == h && !w.minimized);
    st.frames.get(&h).filter(|_| seen).map_or(UNSEEN, |f| (f.at.w, f.at.h))
}
/// Every window that is shown, its tile and its picture.
fn places(st: &State, ctx: Ctx) -> Vec<(isize, Rect, Rect)> {
    let sizes: Vec<_> = st.switch.iter().map(|h| size_of(st, *h)).collect();
    let mut a = rect(0.0, 0.0, ctx.w, ctx.h).inset(ctx.w * 0.04, 0.0);
    match st.cfg.bar.edge {
        Edge::Bottom => a.h -= crate::layout::STRIP,
        Edge::Top => a = rect(a.x, crate::layout::STRIP, a.w, a.h - crate::layout::STRIP),
    }
    // Room for what is typed.
    a = a.inset(0.0, 56.0);
    let tiles = arrange(&sizes, a, st.cfg.overview.tiles, st.cfg.overview.gap);
    st.switch.iter().zip(tiles).zip(sizes).map(|((h, t), s)| (*h, t, picture(t, s))).collect()
}
/// The way of every picture, in pixels of the screen.
pub fn flyers(st: &State, ctx: Ctx, scale: f32) -> Vec<Flyer> {
    let mut out = vec![];
    for (h, _, to) in places(st, ctx) {
        let Some(f) = st.frames.get(&h).filter(|_| st.wins.iter().any(|w| w.hwnd == h && !w.minimized)) else { continue };
        let k = |r: Rect| rect(r.x * scale, r.y * scale, r.w * scale, r.h * scale);
        let to = k(to);
        // What is on another screen cannot come from there: that is another window of ours.
        out.push(Flyer { source: h, from: if f.here { k(f.at) } else { to }, to, round: (f.round * scale, 9.0 * scale), fade: !f.here });
    }
    out
}
/// It has a speed of its own, and never swings.
pub fn motion(st: &State, all: Motion) -> Motion {
    let speed = match st.cfg.overview.speed {
        MotionSpeed::Relaxed => Speed::Relaxed,
        MotionSpeed::Normal => Speed::Normal,
        MotionSpeed::Snappy => Speed::Snappy,
    };
    Motion { style: Style::Calm, speed, reduced: all.reduced }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let area = ui.p.area();
    if !st.draft(Field::Filter).is_empty() {
        let top = if st.cfg.bar.edge == Edge::Top { crate::layout::STRIP } else { 0.0 };
        let mut f = rect(area.cx() - 170.0, top + 12.0, 340.0, 38.0);
        ui.p.fill(f, 19.0, c.solid.alpha(0.55));
        f.cut_left(14.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        let r = area.center(300.0, 120.0);
        ui.p.fill(r, 24.0, c.solid.alpha(0.55));
        return ui.empty(r, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let mut close = None;
    for (i, (hwnd, r, shot)) in places(st, ui.ctx).into_iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == hwnd) else { continue };
        let id = st.owner.get(&hwnd).cloned().unwrap_or_default();
        let on = i == st.selected;
        // As much behind the title as the bar has, so that it can be read on any wallpaper.
        ui.p.fill(r, 15.0, c.solid.alpha(if on { 0.75 } else { 0.5 }));
        if on {
            ui.out.ring = Some((r, 15.0));
        }
        let s = ui.spot(r, &win.title, 15.0, Act::Window(hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 16.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if on {
            // In the row of the title: the live pictures lie on top of everything else.
            close = Some((t.cut_right(22.0).center(22.0, 22.0), hwnd));
        } else if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        if win.minimized {
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        } else {
            ui.out.thumbs.push((hwnd, shot));
        }
    }
    // After the windows, whose places are counted.
    if let Some((r, hwnd)) = close {
        ui.icon_button(r, g::CLOSE, tr("Close"), Act::CloseWindow(hwnd));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: [(f32, f32); 4] = [(1920.0, 1040.0), (800.0, 1000.0), (400.0, 300.0), (2560.0, 400.0)];

    fn apart(a: &Rect, b: &Rect) -> bool {
        a.right() <= b.x + 0.01 || b.right() <= a.x + 0.01 || a.bottom() <= b.y + 0.01 || b.bottom() <= a.y + 0.01
    }

    #[test]
    fn everything_fits_and_nothing_overlaps() {
        for (w, h) in [(2560.0, 1080.0), (1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            let area = rect(10.0, 20.0, w - 20.0, h - 40.0);
            for n in 1..=40 {
                let sizes: Vec<_> = (0..n).map(|i| SHAPES[i % 4]).collect();
                for tiles in Tiles::ALL {
                    for gap in Gap::ALL {
                        let v = arrange(&sizes, area, *tiles, *gap);
                        let what = format!("{n} on {w}x{h}, {tiles:?} {gap:?}");
                        assert_eq!(v.len(), n);
                        for (i, r) in v.iter().enumerate() {
                            assert!(r.x >= area.x - 0.1 && r.y >= area.y - 0.1 && r.right() <= area.right() + 0.1 && r.bottom() <= area.bottom() + 0.1, "{what}: {r:?}");
                            assert!(r.h - HEAD - PAD >= 24.0, "{what}: {} high", r.h);
                            assert!(v[..i].iter().all(|q| apart(q, r)), "{what}: {i} lies on another");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn pictures_keep_their_shape() {
        let area = rect(0.0, 0.0, 1920.0, 1080.0);
        for aspect in [0.4, 0.7, 1.0, 1.78, 3.2] {
            let size = (1000.0 * aspect, 1000.0);
            for r in arrange(&[size; 7], area, Tiles::Normal, Gap::Normal) {
                let p = picture(r, size);
                assert!((p.w / p.h / aspect - 1.0).abs() < 0.01, "{aspect}: {p:?}");
                assert!(p.x >= r.x && p.right() <= r.right() && p.y >= r.y + HEAD - 0.1 && p.bottom() <= r.bottom(), "{p:?} in {r:?}");
            }
        }
    }

    #[test]
    fn never_larger_than_the_window() {
        let r = arrange(&[(300.0, 200.0)], rect(0.0, 0.0, 1920.0, 1080.0), Tiles::Large, Gap::Normal);
        let p = picture(r[0], (300.0, 200.0));
        assert!(p.w <= 300.0 && p.h <= 200.0, "{p:?}");
    }

    #[test]
    fn pictures_set_off_from_their_windows() {
        let mut st = crate::render::demo(true, None, None);
        let win = |hwnd, minimized, monitor| smooth_platform::wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor };
        st.wins = vec![win(1, false, 1), win(2, false, 2), win(3, true, 1)];
        st.switch = vec![1, 2, 3];
        let at = rect(100.0, 50.0, 800.0, 600.0);
        st.frames = [(1, true), (2, false)].map(|(h, here)| (h, Placed { at, here, round: 8.0 })).into();
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, quiet: false };
        let v = flyers(&st, ctx, 1.5);
        assert_eq!(v.iter().map(|f| f.source).collect::<Vec<_>>(), [1, 2], "a minimised one has no picture");
        assert_eq!((v[0].from, v[0].fade), (rect(150.0, 75.0, 1200.0, 900.0), false));
        assert_eq!((v[1].from, v[1].fade), (v[1].to, true), "from another screen it cannot come");
        assert!(v[0].to.w < v[0].from.w);
    }

    #[test]
    fn order_reads_like_text() {
        let sizes: Vec<_> = (0..13).map(|i| SHAPES[i % 4]).collect();
        let v = arrange(&sizes, rect(0.0, 0.0, 1366.0, 768.0), Tiles::Normal, Gap::Normal);
        assert!(v.windows(2).all(|w| w[1].y > w[0].y + 1.0 || (w[1].y - w[0].y).abs() < 1.0 && w[1].x > w[0].x), "{v:?}");
    }
}
