/// Physical screen pixels.
#[derive(Debug, Clone, Copy)]
pub struct Anchor {
    pub x: i32,
    pub y: i32,
    /// True: the text caret (overlay goes just below). False: bottom of the active window (overlay
    /// goes above, centered).
    pub caret: bool,
}

#[cfg(windows)]
mod imp {
    use super::Anchor;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MapVirtualKeyW, MAPVK_VK_TO_VSC, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetGUIThreadInfo, GetWindowRect, GetWindowThreadProcessId, SetForegroundWindow, GUITHREADINFO};

    const CF_UNICODETEXT: u32 = 13;

    /// Lowers each app's audio session on every active output, restored on drop: unlike the master
    /// volume, this also works with virtual sound cards (SteelSeries Sonar, Voicemeeter).
    /// Runs on a dedicated COM thread, which owns the interfaces.
    pub struct Duck {
        stop: Option<std::sync::mpsc::Sender<()>>,
    }

    /// Audio routers: their stream already carries the ducked apps, leave it alone.
    const ROUTERS: [&str; 3] = ["steelseries", "voicemeeter", "audiorelay"];

    fn process_name(pid: u32) -> String {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            if ok { String::from_utf16_lossy(&buf[..len as usize]).to_lowercase() } else { String::new() }
        }
    }

    type Ducked = Vec<(windows::Win32::Media::Audio::ISimpleAudioVolume, f32, f32)>;

    fn duck_sessions(factor: f32) -> Ducked {
        use windows::core::Interface;
        use windows::Win32::Media::Audio::{eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
        let me = std::process::id();
        let mut out = Vec::new();
        unsafe {
            let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
            let Ok(devs) = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return out };
            for i in 0..devs.GetCount().unwrap_or(0) {
                let Ok(dev) = devs.Item(i) else { continue };
                let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                let Ok(list) = mgr.GetSessionEnumerator() else { continue };
                for j in 0..list.GetCount().unwrap_or(0) {
                    let Ok(ctl) = list.GetSession(j) else { continue };
                    let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                    let pid = ctl2.GetProcessId().unwrap_or(0);
                    if pid == me || ctl2.IsSystemSoundsSession().0 == 0 {
                        continue;
                    }
                    if pid != 0 && ROUTERS.iter().any(|r| process_name(pid).contains(r)) {
                        continue;
                    }
                    let Ok(v) = ctl.cast::<ISimpleAudioVolume>() else { continue };
                    let Ok(before) = v.GetMasterVolume() else { continue };
                    let set = before * factor;
                    if v.SetMasterVolume(set, std::ptr::null()).is_ok() {
                        out.push((v, before, set));
                    }
                }
            }
        }
        out
    }

    impl Duck {
        /// `factor`: share of the volume kept (0.2 = 20 %).
        pub fn start(factor: f32) -> Option<Duck> {
            use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            std::thread::spawn(move || unsafe {
                let init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                let ducked = duck_sessions(factor);
                let _ = rx.recv();
                for (v, before, set) in ducked {
                    // The user changed the volume meanwhile: leave it.
                    if v.GetMasterVolume().is_ok_and(|now| (now - set).abs() < 0.01) {
                        let _ = v.SetMasterVolume(before, std::ptr::null());
                    }
                }
                if init {
                    CoUninitialize();
                }
            });
            Some(Duck { stop: Some(tx) })
        }
    }

    impl Drop for Duck {
        fn drop(&mut self) {
            if let Some(tx) = self.stop.take() {
                let _ = tx.send(());
            }
        }
    }

    pub fn foreground() -> isize {
        unsafe { GetForegroundWindow().0 as isize }
    }

    /// The overlay must never take the focus.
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
            // Chrome, Electron and most modern apps expose no system caret.
            let mut r = RECT::default();
            GetWindowRect(fg, &mut r).ok()?;
            Some(Anchor { x: (r.left + r.right) / 2, y: r.bottom, caret: false })
        }
    }

    fn key_down(vk: VIRTUAL_KEY) -> bool {
        unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
    }

    /// Otherwise the simulated Ctrl+V would become Ctrl+Alt+V or Ctrl+Shift+V.
    fn wait_modifiers_up() {
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(1500) && [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(key_down) {
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    fn open() -> Result<(), String> {
        // Another app may hold the clipboard for a moment.
        for _ in 0..20 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        Err(tr!("Presse-papiers indisponible", "Clipboard unavailable", "Portapapeles no disponible", "Zwischenablage nicht verfügbar"))
    }

    /// Not memory blocks (GDI handles, rendered by the app): cannot be copied as is. Windows
    /// rebuilds CF_BITMAP from CF_DIB, which an image also has.
    const NOT_HGLOBAL: [u32; 7] = [2, 3, 9, 14, 0x80, 0x82, 0x83];

    /// Every clipboard format (text, image, files...) with its bytes.
    type Snapshot = Vec<(u32, Vec<u8>)>;

    fn snapshot() -> Option<Snapshot> {
        unsafe {
            open().ok()?;
            let mut out = Vec::new();
            let mut f = 0;
            loop {
                f = EnumClipboardFormats(f);
                if f == 0 {
                    break;
                }
                if NOT_HGLOBAL.contains(&f) {
                    continue;
                }
                let Ok(h) = GetClipboardData(f) else { continue };
                let g = HGLOBAL(h.0);
                let p = GlobalLock(g) as *const u8;
                if p.is_null() {
                    continue;
                }
                out.push((f, std::slice::from_raw_parts(p, GlobalSize(g)).to_vec()));
                let _ = GlobalUnlock(g);
            }
            let _ = CloseClipboard();
            (!out.is_empty()).then_some(out)
        }
    }

    fn put_back(snap: &Snapshot) -> Result<(), String> {
        unsafe {
            open()?;
            let res = (|| {
                EmptyClipboard().map_err(|e| e.to_string())?;
                for (f, data) in snap {
                    let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)) else { continue };
                    let p = GlobalLock(g) as *mut u8;
                    if p.is_null() {
                        continue;
                    }
                    std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
                    let _ = GlobalUnlock(g);
                    let _ = SetClipboardData(*f, Some(HANDLE(g.0)));
                }
                Ok(())
            })();
            let _ = CloseClipboard();
            res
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
                // The system now owns the memory.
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
        let previous = if restore { snapshot() } else { None };
        set_text(text)?;
        let inputs = [key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)];
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != inputs.len() {
            return Err(tr!("Collage bloqué par le système (texte copié)", "Paste blocked by the system (text copied)", "Pegado bloqueado por el sistema (texto copiado)", "Einfügen vom System blockiert (Text kopiert)"));
        }
        if let Some(prev) = previous {
            // Give the target app time to read the clipboard before restoring it.
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(700));
                let _ = put_back(&prev);
            });
        }
        Ok(())
    }

    fn vk_of(name: &str) -> Option<u16> {
        let u = name.to_ascii_uppercase();
        let b = u.as_bytes();
        if b.len() == 1 && b[0].is_ascii_alphanumeric() {
            return Some(b[0] as u16);
        }
        if let Some(n) = u.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)) {
            return Some(0x6F + n);
        }
        if let Some(n) = u.strip_prefix("NUMPAD").and_then(|n| n.parse::<u16>().ok()).filter(|n| *n <= 9) {
            return Some(0x60 + n);
        }
        Some(match u.as_str() {
            "CTRL" | "CONTROL" => VK_CONTROL.0,
            "ALT" => VK_MENU.0,
            "SHIFT" => VK_SHIFT.0,
            "SUPER" | "META" | "CMD" => VK_LWIN.0,
            "SPACE" => 0x20,
            "ENTER" => 0x0D,
            "TAB" => 0x09,
            "BACKQUOTE" => 0xC0,
            "MINUS" => 0xBD,
            "EQUAL" => 0xBB,
            "BRACKETLEFT" => 0xDB,
            "BRACKETRIGHT" => 0xDD,
            "BACKSLASH" => 0xDC,
            "SEMICOLON" => 0xBA,
            "QUOTE" => 0xDE,
            "COMMA" => 0xBC,
            "PERIOD" => 0xBE,
            "SLASH" => 0xBF,
            "INSERT" => 0x2D,
            "HOME" => 0x24,
            "END" => 0x23,
            "PAGEUP" => 0x21,
            "PAGEDOWN" => 0x22,
            "ARROWUP" => 0x26,
            "ARROWDOWN" => 0x28,
            "ARROWLEFT" => 0x25,
            "ARROWRIGHT" => 0x27,
            "PAUSE" => 0x13,
            "SCROLLLOCK" => 0x91,
            "CAPSLOCK" => 0x14,
            _ => return None,
        })
    }

    /// Hooks such as Discord's match on scan codes, and navigation keys need the extended flag.
    fn scan_key(vk: u16, up: bool) -> INPUT {
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
        let ext = matches!(vk, 0x21..=0x28 | 0x2D | 0x5B);
        let mut flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        if ext {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
    }

    /// Presses a shortcut such as "Ctrl+Shift+F9" system-wide. Modifiers the user still holds
    /// (the dictation shortcut) are released first, or the target app would see another combo.
    pub fn send_shortcut(sc: &str) -> bool {
        let Some(keys) = sc.split('+').filter(|p| !p.is_empty()).map(vk_of).collect::<Option<Vec<u16>>>() else { return false };
        if keys.is_empty() {
            return false;
        }
        let mut down: Vec<INPUT> = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
            .into_iter()
            .filter(|m| key_down(*m) && !(keys.contains(&m.0) || (m.0 == VK_RWIN.0 && keys.contains(&VK_LWIN.0))))
            .map(|m| scan_key(m.0, true))
            .collect();
        down.extend(keys.iter().map(|k| scan_key(*k, false)));
        let up: Vec<INPUT> = keys.iter().rev().map(|k| scan_key(*k, true)).collect();
        let size = std::mem::size_of::<INPUT>() as i32;
        let a = unsafe { SendInput(&down, size) } as usize;
        // Some hooks miss a press released in the same instant.
        std::thread::sleep(Duration::from_millis(40));
        let b = unsafe { SendInput(&up, size) } as usize;
        a == down.len() && b == up.len()
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Anchor;
    use crate::macos;
    use std::ffi::{c_void, CString};
    use std::time::Duration;

    pub struct Duck {
        handle: usize,
    }

    impl Duck {
        pub fn start(factor: f32) -> Option<Duck> {
            let p = unsafe { macos::vocailo_mac_duck_start(factor) };
            (!p.is_null()).then_some(Duck { handle: p as usize })
        }
    }

    impl Drop for Duck {
        fn drop(&mut self) {
            if self.handle != 0 {
                unsafe { macos::vocailo_mac_duck_stop(self.handle as *mut c_void) };
                self.handle = 0;
            }
        }
    }

    pub fn foreground() -> isize {
        unsafe { macos::vocailo_mac_foreground_pid() as isize }
    }

    pub fn restore_foreground(pid: isize) {
        if pid > 0 {
            unsafe { macos::vocailo_mac_restore_foreground(pid as i32) };
        }
    }

    pub fn anchor() -> Option<Anchor> {
        let (mut x, mut y, mut caret) = (0i32, 0i32, false);
        let ok = unsafe { macos::vocailo_mac_anchor(&mut x, &mut y, &mut caret) };
        ok.then_some(Anchor { x, y, caret })
    }

    pub fn set_text(text: &str) -> Result<(), String> {
        let c = CString::new(text).map_err(|_| "NUL byte in clipboard text".to_string())?;
        if unsafe { macos::vocailo_mac_clipboard_set_text(c.as_ptr()) } {
            Ok(())
        } else {
            Err(tr!("Presse-papiers indisponible", "Clipboard unavailable", "Portapapeles no disponible", "Zwischenablage nicht verfügbar"))
        }
    }

    pub fn paste(text: &str, restore: bool) -> Result<(), String> {
        unsafe { macos::vocailo_mac_wait_modifiers_up() };
        let snap = if restore { unsafe { macos::vocailo_mac_clipboard_snapshot() as usize } } else { 0 };
        if let Err(e) = set_text(text) {
            if snap != 0 {
                unsafe { macos::vocailo_mac_clipboard_drop_snapshot(snap as *mut c_void) };
            }
            return Err(e);
        }
        if !unsafe { macos::vocailo_mac_send_cmd_v() } {
            if snap != 0 {
                unsafe { macos::vocailo_mac_clipboard_drop_snapshot(snap as *mut c_void) };
            }
            return Err(tr!(
                "Collage bloqué par macOS (autoriser Accessibilité ; texte copié)",
                "Paste blocked by macOS (enable Accessibility; text copied)",
                "Pegado bloqueado por macOS (habilitar Accesibilidad; texto copiado)",
                "Einfügen von macOS blockiert (Bedienungshilfen aktivieren; Text kopiert)"
            ));
        }
        if snap != 0 {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(700));
                unsafe { macos::vocailo_mac_clipboard_restore(snap as *mut c_void) };
            });
        }
        Ok(())
    }

    pub fn send_shortcut(_: &str) -> bool {
        false
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use super::Anchor;

    pub struct Duck;
    impl Duck {
        pub fn start(_: f32) -> Option<Duck> {
            None
        }
    }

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
    pub fn send_shortcut(_: &str) -> bool {
        false
    }
}

pub use imp::{anchor, Duck, foreground, paste, restore_foreground, send_shortcut, set_text};
