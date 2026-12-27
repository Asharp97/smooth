//! Chrome's tab strip, queried only when opening Now Playing.
use crate::{util::hwnd, wins};
use windows::core::Result;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;

/// Scope a profile-specific media session to its own Chrome windows.
pub fn windows(source: &str, wins: &[wins::Win]) -> Vec<isize> {
    if source.is_empty() {
        return Vec::new();
    }
    let chrome = wins.iter().filter(|w| w.exe.rsplit('\\').next().is_some_and(|exe| exe.eq_ignore_ascii_case("chrome.exe")));
    let exact = chrome.clone().any(|w| source.eq_ignore_ascii_case(&w.aumid));
    let generic = ["chrome", "chrome.exe", "google chrome"].iter().any(|s| source.eq_ignore_ascii_case(s));
    chrome.filter(|w| if exact { source.eq_ignore_ascii_case(&w.aumid) } else { generic || source.eq_ignore_ascii_case(&w.exe) }).map(|w| w.hwnd).collect()
}

struct Tab {
    window: isize,
    label: String,
    element: IUIAutomationElement,
}

fn tabs(windows: &[isize]) -> Result<Vec<Tab>> {
    unsafe {
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let strip = ui.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from("TabStrip"))?;
        let item = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TabItemControlTypeId.0))?;
        let mut tabs = Vec::new();
        for &window in windows {
            let Ok(root) = ui.ElementFromHandle(hwnd(window)) else { continue };
            let Ok(bar) = root.FindFirst(TreeScope_Descendants, &strip) else { continue };
            let Ok(items) = bar.FindAll(TreeScope_Descendants, &item) else { continue };
            for i in 0..items.Length()? {
                let Ok(element) = items.GetElement(i) else { continue };
                let Ok(name) = element.CurrentName() else { continue };
                tabs.push(Tab { window, label: name.to_string(), element });
            }
        }
        Ok(tabs)
    }
}

// Chrome adds the audio status to the accessible name in the browser's language.
fn audible(label: &str) -> bool {
    ["audio playing", "ses çalıyor", "audiowiedergabe", "lecture audio", "воспроизводится аудио", "正在播放音频", "přehrává se zvuk"].iter().any(|status| label.ends_with(status))
}

fn choose<'a>(labels: impl Iterator<Item = &'a str>, title: &str, playing: bool) -> Option<usize> {
    let title = title.trim().to_lowercase();
    let mut best = 0;
    let mut choice = None;
    for (i, label) in labels.enumerate() {
        let label = label.to_lowercase();
        let sound = audible(&label);
        let matched = !title.is_empty() && label.contains(&title);
        let score = match (playing && sound, matched) {
            (true, true) => 3,
            (true, false) => 2,
            (false, true) => 1,
            _ => continue,
        };
        if score > best {
            best = score;
            choice = Some(i);
        } else if score == best {
            choice = None;
        }
    }
    choice
}

/// Run on a COM worker. Never cycle tabs or send keystrokes when the match is ambiguous.
pub fn open(windows: &[isize], title: &str, playing: bool) {
    let Some(&first) = windows.first() else { return };
    let tabs = tabs(windows).unwrap_or_default();
    let Some(i) = choose(tabs.iter().map(|t| t.label.as_str()), title, playing) else {
        wins::activate(first);
        return;
    };
    let tab = &tabs[i];
    wins::activate(tab.window);
    unsafe {
        if let Ok(pattern) = tab.element.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
            let _ = pattern.Select();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playing_tab_wins_over_a_silent_copy() {
        let labels = ["Song - YouTube", "Song - YouTube - Audio playing", "Other - Audio playing"];
        assert_eq!(choose(labels.into_iter(), "song", true), Some(1));
        assert_eq!(choose(labels.into_iter(), "unknown", true), None);
        assert_eq!(choose(["Mail", "Radio - Ses çalıyor"].into_iter(), "Different metadata", true), Some(1));
        assert_eq!(choose(["Mail", "Radio - Audio playing"].into_iter(), "Mail", false), Some(0));
        assert_eq!(choose(["Mail", "News"].into_iter(), "", true), None);
    }

    #[test]
    fn only_chrome_sessions_use_chrome_windows() {
        let win = |hwnd, app: &str| wins::Win { hwnd, aumid: app.into(), title: String::new(), exe: r"C:\Chrome\chrome.exe".into(), pid: 1, minimized: false, monitor: 0 };
        let wins = [win(1, "Chrome.Work"), win(2, "Chrome.Home")];
        assert_eq!(windows("chrome.exe", &wins), [1, 2]);
        assert_eq!(windows("Chrome.Work", &wins), [1]);
        assert!(windows("Spotify", &wins).is_empty());
    }
    #[test]
    #[ignore = "requires Chrome to be the current media player with one audible tab"]
    fn chrome_exposes_selectable_tabs() {
        use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        let session = Manager::RequestAsync().unwrap().join().unwrap().GetCurrentSession().unwrap();
        let source = session.SourceAppUserModelId().unwrap().to_string();
        let title = session.TryGetMediaPropertiesAsync().unwrap().join().unwrap().Title().unwrap().to_string();
        let windows = windows(&source, &wins::Lister::default().list());
        let all = tabs(&windows).unwrap();
        eprintln!("{} windows, {} tabs, {} audible", windows.len(), all.len(), all.iter().filter(|t| audible(&t.label.to_lowercase())).count());
        let i = choose(all.iter().map(|t| t.label.as_str()), &title, true).unwrap();
        assert!(audible(&all[i].label.to_lowercase()));
        assert!(unsafe { all[i].element.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).is_ok() });
    }
}
