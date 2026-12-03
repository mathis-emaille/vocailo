//! Lancement au démarrage de Windows : valeur `Vocailo` sous
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, sans droits administrateur.
//! La valeur pointe vers l'exécutable courant avec `--autostart` : l'app démarre alors réduite.
//! Synchronisée au lancement et à chaque enregistrement des réglages (suit aussi un déplacement de
//! l'exe). Jamais en build de développement : elle pointerait vers l'exe de `target`.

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

#[cfg(not(windows))]
mod imp {
    pub fn set(_: bool) -> Result<(), String> {
        Ok(())
    }
}
