//! Interactions avec le système pour la dictée : presse-papiers, collage (Ctrl+V / Cmd+V simulé),
//! position du curseur de saisie, baisse temporaire du volume. Windows et macOS.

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
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetGUIThreadInfo, GetWindowRect, GetWindowThreadProcessId, SetForegroundWindow, GUITHREADINFO};

    const CF_UNICODETEXT: u32 = 13;

    /// Baisse le son des applications pendant l'écoute, le remet à la destruction.
    /// Volume de chaque session audio (par appli), sur toutes les sorties actives : fonctionne aussi
    /// avec les cartes son virtuelles (SteelSeries Sonar, Voicemeeter) qui ignorent le volume général.
    /// Tout se passe sur un thread COM dédié : les interfaces y restent.
    pub struct Duck {
        stop: Option<std::sync::mpsc::Sender<()>>,
    }

    /// Mélangeurs audio : leur flux transporte déjà le son des applis baissées, on n'y touche pas.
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
        /// `factor` : part du volume conservée (0.2 = 20 %).
        pub fn start(factor: f32) -> Option<Duck> {
            use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            std::thread::spawn(move || unsafe {
                let init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                let ducked = duck_sessions(factor);
                let _ = rx.recv(); // fin de l'écoute (ou Duck détruit)
                for (v, before, set) in ducked {
                    // Volume changé par l'utilisateur entre-temps : on le laisse.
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

    /// Formats qui ne sont pas des blocs mémoire (handles GDI, rendu par l'appli) : impossibles à
    /// copier tels quels. Windows recrée CF_BITMAP à partir de CF_DIB, présent aussi pour une image.
    const NOT_HGLOBAL: [u32; 7] = [2, 3, 9, 14, 0x80, 0x82, 0x83];

    /// Contenu complet du presse-papiers (texte, image, fichiers...) : chaque format avec ses octets.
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
        let previous = if restore { snapshot() } else { None };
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
                let _ = put_back(&prev);
            });
        }
        Ok(())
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
}

pub use imp::{anchor, Duck, foreground, paste, restore_foreground, set_text};
