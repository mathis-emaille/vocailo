//! Lancement au démarrage de la session :
//! - Windows : valeur `Vocailo` sous `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//! - macOS : LaunchAgent `~/Library/LaunchAgents/com.vocailo.app.plist`.
//! L'exécutable est lancé avec `--autostart` : l'app démarre alors réduite.
//! Synchronisé au lancement et à chaque enregistrement des réglages. Jamais en build de dev.

/// Argument passé par Windows au lancement automatique.
pub const ARG: &str = "--autostart";

/// L'app a été lancée par Windows à l'ouverture de session.
pub fn launched_at_login() -> bool {
    std::env::args().any(|a| a == ARG)
}

pub fn sync(enabled: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    if let Err(e) = imp::set(enabled) {
        eprintln!("lancement au démarrage : {e}");
    }
}

#[cfg(windows)]
mod imp {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

    const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const NAME: PCWSTR = w!("Vocailo");

    pub fn set(enabled: bool) -> Result<(), String> {
        unsafe {
            if !enabled {
                // Valeur absente : rien à faire.
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME);
                return Ok(());
            }
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = format!("\"{}\" {}", exe.display(), super::ARG);
            let data = HSTRING::from(cmd);
            let bytes = (data.len() + 1) * 2; // UTF-16 avec le zéro final
            RegSetKeyValueW(HKEY_CURRENT_USER, KEY, NAME, REG_SZ.0, Some(data.as_ptr().cast()), bytes as u32)
                .ok()
                .map_err(|e| e.to_string())
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::path::PathBuf;

    const LABEL: &str = "com.vocailo.app";

    fn plist_path() -> Result<PathBuf, String> {
        let home = std::env::var_os("HOME").ok_or_else(|| "HOME manquant".to_string())?;
        Ok(PathBuf::from(home).join("Library/LaunchAgents").join(format!("{LABEL}.plist")))
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        let path = plist_path()?;
        if !enabled {
            let _ = std::fs::remove_file(&path);
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_s = xml_escape(&exe.to_string_lossy());
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>Label</key>\n\
  <string>{LABEL}</string>\n\
  <key>ProgramArguments</key>\n\
  <array>\n\
    <string>{exe_s}</string>\n\
    <string>{arg}</string>\n\
  </array>\n\
  <key>RunAtLoad</key>\n\
  <true/>\n\
</dict>\n\
</plist>\n",
            arg = super::ARG
        );
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, plist).map_err(|e| e.to_string())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    pub fn set(_: bool) -> Result<(), String> {
        Ok(())
    }
}
