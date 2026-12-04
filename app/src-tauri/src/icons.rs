//! Icônes des applications audio, extraites de leur exécutable et gardées en cache PNG dans
//! `<app_data>/icons/<exe>.png`. Le cache permet d'afficher l'icône d'une appli fermée
//! (historique des sessions).

use base64::Engine as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Une icône en cache est réextraite au-delà de cet âge (mise à jour de l'appli).
const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600);
/// Taille demandée au système (affichée en 32 px max, nette en HiDPI).
const SIZE: u32 = 64;

pub fn init(dir: PathBuf) {
    let _ = DIR.set(dir);
}

/// Icône d'une application en data URL PNG, ou `None` (l'interface affiche une initiale).
pub fn get(exe: &str) -> Option<String> {
    let dir = DIR.get()?;
    // Nom de fichier sûr : exe en minuscules, caractères simples uniquement.
    let safe: String = exe.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' }).collect();
    let file = dir.join(format!("{safe}.png"));
    let fresh = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .is_ok_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() < MAX_AGE);
    if !fresh {
        if let Some(png) = crate::audio::exe_path(exe).and_then(|p| extract(&p)) {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(&file, &png);
        }
    }
    let png = std::fs::read(&file).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

#[cfg(windows)]
fn extract(path: &Path) -> Option<Vec<u8>> {
    use windows::core::HSTRING;
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::UI::Shell::SHDefExtractIconW;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

    unsafe {
        let mut icon = HICON::default();
        // niconsize : grande icône dans le mot bas.
        SHDefExtractIconW(&HSTRING::from(path.as_os_str()), 0, 0, Some(&mut icon), None, SIZE).ok().ok()?;
        if icon.is_invalid() {
            return None;
        }
        let mut info = ICONINFO::default();
        let res = GetIconInfo(icon, &mut info);
        let _ = DestroyIcon(icon);
        res.ok()?;

        let dc = GetDC(None);
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        // Premier appel : dimensions du bitmap.
        GetDIBits(dc, info.hbmColor, 0, 0, None, &mut bmi, DIB_RGB_COLORS);
        let (w, h) = (bmi.bmiHeader.biWidth.unsigned_abs(), bmi.bmiHeader.biHeight.unsigned_abs());
        let mut px = vec![0u8; (w * h * 4) as usize];
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;
        bmi.bmiHeader.biHeight = -(h as i32); // lignes de haut en bas
        let lines = if w > 0 { GetDIBits(dc, info.hbmColor, 0, h, Some(px.as_mut_ptr().cast()), &mut bmi, DIB_RGB_COLORS) } else { 0 };
        ReleaseDC(None, dc);
        let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        if lines == 0 {
            return None;
        }

        // BGRA -> RGBA. Icône ancienne sans canal alpha : on la rend opaque.
        let has_alpha = px.chunks_exact(4).any(|p| p[3] != 0);
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2);
            if !has_alpha {
                p[3] = 255;
            }
        }
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().ok()?.write_image_data(&px).ok()?;
        }
        Some(out)
    }
}

#[cfg(target_os = "macos")]
fn extract(path: &Path) -> Option<Vec<u8>> {
    use std::ffi::CString;
    let c_path = CString::new(path.to_str()?).ok()?;
    let mut len: usize = 0;
    let ptr = unsafe { crate::macos::vocailo_mac_extract_icon_png(c_path.as_ptr(), &mut len) };
    if ptr.is_null() || len == 0 {
        return None;
    }
    let out = unsafe { std::slice::from_raw_parts(ptr, len).to_vec() };
    unsafe { crate::macos::vocailo_mac_free(ptr.cast()) };
    Some(out)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn extract(_: &Path) -> Option<Vec<u8>> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn extracts_explorer_icon() {
        let png = super::extract(std::path::Path::new(r"C:\Windows\explorer.exe")).expect("icône extraite");
        assert_eq!(&png[1..4], b"PNG");
        let dec = png::Decoder::new(std::io::Cursor::new(&png)).read_info().unwrap();
        assert!(dec.info().width >= 32);
    }
}
