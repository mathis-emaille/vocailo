//! Interactions avec le système pour la dictée : presse-papiers, collage (Ctrl+V simulé),
//! position du curseur de saisie. Windows uniquement pour l'instant.

/// Point d'ancrage de l'overlay, en pixels physiques écran.
#[derive(Debug, Clone, Copy)]
pub struct Anchor {
    pub x: i32,
    pub y: i32,
    /// Vrai si c'est le curseur de saisie (l'overlay se place juste en dessous), faux si c'est le
    /// bas de la fenêtre active (l'overlay se place au-dessus, centré).
    pub caret: bool,
}

#[cfg(windows)]
mod imp {
    use super::Anchor;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetGUIThreadInfo, GetWindowRect, GetWindowThreadProcessId, SetForegroundWindow, GUITHREADINFO};

    const CF_UNICODETEXT: u32 = 13;

    pub fn foreground() -> isize {
        unsafe { GetForegroundWindow().0 as isize }
    }

    /// Rend le focus à `hwnd` s'il l'a perdu (l'overlay ne doit jamais le prendre).
    pub fn restore_foreground(hwnd: isize) {
        if hwnd != 0 && foreground() != hwnd {
            unsafe {
                let _ = SetForegroundWindow(HWND(hwnd as _));
            }
        }
    }

    pub fn anchor() -> Option<Anchor> {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return None;
            }
            let tid = GetWindowThreadProcessId(fg, None);
            let mut gti = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            if GetGUIThreadInfo(tid, &mut gti).is_ok() && !gti.hwndCaret.0.is_null() {
                let r = gti.rcCaret;
                let mut p = POINT { x: r.left, y: r.bottom };
                if ClientToScreen(gti.hwndCaret, &mut p).as_bool() && (p.x != 0 || p.y != 0) {
                    return Some(Anchor { x: p.x, y: p.y, caret: true });
                }
            }
            // Chrome, Electron, la plupart des applis modernes : pas de curseur système exposé.
            let mut r = RECT::default();
            GetWindowRect(fg, &mut r).ok()?;
            Some(Anchor { x: (r.left + r.right) / 2, y: r.bottom, caret: false })
        }
    }

    fn key_down(vk: VIRTUAL_KEY) -> bool {
        unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
    }

    /// Attend que l'utilisateur ait relâché les touches de modification du raccourci : sinon le
    /// Ctrl+V simulé deviendrait Ctrl+Alt+V ou Ctrl+Maj+V.
    fn wait_modifiers_up() {
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(1500) && [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(key_down) {
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    fn open() -> Result<(), String> {
        // Le presse-papiers peut être tenu un instant par une autre appli.
        for _ in 0..20 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        Err(tr!("Presse-papiers indisponible", "Clipboard unavailable", "Portapapeles no disponible", "Zwischenablage nicht verfügbar"))
    }

    fn get_text() -> Option<String> {
        unsafe {
            IsClipboardFormatAvailable(CF_UNICODETEXT).ok()?;
            open().ok()?;
            let out = (|| {
                let h = GetClipboardData(CF_UNICODETEXT).ok()?;
                let g = HGLOBAL(h.0);
                let p = GlobalLock(g) as *const u16;
                if p.is_null() {
                    return None;
                }
                let max = GlobalSize(g) / 2;
                let len = (0..max).take_while(|&i| *p.add(i) != 0).count();
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                let _ = GlobalUnlock(g);
                Some(s)
            })();
            let _ = CloseClipboard();
            out
        }
    }

    pub fn set_text(text: &str) -> Result<(), String> {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            open()?;
            let res = (|| {
                EmptyClipboard().map_err(|e| e.to_string())?;
                let g = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).map_err(|e| e.to_string())?;
                let p = GlobalLock(g) as *mut u16;
                if p.is_null() {
                    return Err("GlobalLock".to_string());
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                let _ = GlobalUnlock(g);
                // Le système devient propriétaire de la mémoire.
                SetClipboardData(CF_UNICODETEXT, Some(HANDLE(g.0))).map_err(|e| e.to_string())?;
                Ok(())
            })();
            let _ = CloseClipboard();
            res
        }
    }

    fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } },
        }
    }

    pub fn paste(text: &str, restore: bool) -> Result<(), String> {
        wait_modifiers_up();
        let previous = if restore { get_text() } else { None };
        set_text(text)?;
        let inputs = [key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)];
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != inputs.len() {
            return Err(tr!("Collage bloqué par le système (texte copié)", "Paste blocked by the system (text copied)", "Pegado bloqueado por el sistema (texto copiado)", "Einfügen vom System blockiert (Text kopiert)"));
        }
        if let Some(prev) = previous {
            // Laisse le temps à l'appli cible de lire le presse-papiers avant de le restaurer.
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(700));
                let _ = set_text(&prev);
            });
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Anchor;

    pub fn foreground() -> isize {
        0
    }
    pub fn restore_foreground(_: isize) {}
    pub fn anchor() -> Option<Anchor> {
        None
    }
    pub fn set_text(_: &str) -> Result<(), String> {
        Err(tr!("Presse-papiers non pris en charge sur ce système", "Clipboard not supported on this system", "Portapapeles no compatible con este sistema", "Zwischenablage auf diesem System nicht unterstützt"))
    }
    pub fn paste(text: &str, _: bool) -> Result<(), String> {
        set_text(text)
    }
}

pub use imp::{anchor, foreground, paste, restore_foreground, set_text};
