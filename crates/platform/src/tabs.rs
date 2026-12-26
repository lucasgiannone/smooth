//! The tabs of a browser, found the way a screen reader finds them.
use crate::util::hwnd;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;

/// Deep enough for the tab strip of Chrome, Edge and Firefox.
const DEEP: usize = 14;

/// All tabs under `e`. Never looks into a page: that is slow, and none of our business.
fn collect(w: &IUIAutomationTreeWalker, e: &IUIAutomationElement, deep: usize, out: &mut Vec<(String, IUIAutomationElement)>) {
    let mut next = unsafe { w.GetFirstChildElement(e) };
    while let Ok(c) = next {
        match unsafe { c.CurrentControlType() } {
            Ok(k) if k == UIA_TabItemControlTypeId => out.push((unsafe { c.CurrentName() }.map(|n| n.to_string()).unwrap_or_default(), c.clone())),
            Ok(k) if k != UIA_DocumentControlTypeId && deep > 0 => collect(w, &c, deep - 1, out),
            _ => {}
        }
        next = unsafe { w.GetNextSiblingElement(&c) };
    }
}

/// The tab that plays `title`. Browsers put more around it: a counter, the site, "Audio playing".
fn pick(names: &[&str], title: &str) -> Option<usize> {
    // ponytail: English and Portuguese only; elsewhere the first tab with that title is taken.
    let loud = |n: &str| ["Audio playing", "Reproduzindo áudio", "Áudio em reprodução"].iter().any(|x| n.contains(x));
    let named = |n: &str| !title.is_empty() && n.contains(title);
    let find = |f: &dyn Fn(&str) -> bool| names.iter().position(|n| f(n));
    find(&|n| named(n) && loud(n)).or_else(|| find(&named)).or_else(|| find(&loud))
}

/// Turn to the tab that plays `title` and say which of these windows it is in. `None` when they have no such tab.
/// Asks other programs and waits for them, so not for the thread of the interface.
pub fn show(windows: &[isize], title: &str) -> Option<isize> {
    unsafe {
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let walk = ui.ControlViewWalker().ok()?;
        let mut tabs = vec![];
        let mut owner = vec![];
        for w in windows {
            if let Ok(e) = ui.ElementFromHandle(hwnd(*w)) {
                collect(&walk, &e, DEEP, &mut tabs);
                owner.resize(tabs.len(), *w);
            }
        }
        let i = pick(&tabs.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), title)?;
        let tab: IUIAutomationSelectionItemPattern = tabs[i].1.GetCurrentPatternAs(UIA_SelectionItemPatternId).ok()?;
        tab.Select().ok()?;
        Some(owner[i])
    }
}

#[cfg(test)]
mod tests {
    use super::pick;

    #[test]
    fn the_tab_that_plays() {
        let tabs = ["Mail", "Song - YouTube", "(3) Song - YouTube - Audio playing - Memory usage - 744 MB", "News - Audio playing"];
        assert_eq!(pick(&tabs, "Song"), Some(2));
        assert_eq!(pick(&tabs[..2], "Song"), Some(1), "paused");
        assert_eq!(pick(&tabs, "Something else"), Some(2), "a page may name its song differently");
        assert_eq!(pick(&tabs[..2], ""), None);
    }
}
