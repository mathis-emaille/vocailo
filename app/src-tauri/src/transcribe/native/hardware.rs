//! Détection du matériel pour choisir automatiquement le modèle de transcription.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Gpu {
    pub name: String,
    pub vendor: &'static str,
    /// Mémoire vidéo dédiée (Mo). Quelques centaines de Mo = GPU intégré.
    pub vram_mb: u64,
    pub integrated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hardware {
    pub gpus: Vec<Gpu>,
    pub threads: usize,
    pub ram_mb: u64,
    /// Ce binaire a été compilé avec l'accélération GPU (Vulkan sur Windows, Metal sur macOS).
    pub gpu_build: bool,
}

impl Hardware {
    /// GPU utilisable le plus puissant (dédié de préférence).
    pub fn best_gpu(&self) -> Option<&Gpu> {
        self.gpus.iter().max_by_key(|g| (!g.integrated, g.vram_mb))
    }
    /// L'accélération GPU sera effectivement utilisée.
    pub fn gpu_usable(&self) -> bool {
        self.gpu_build && self.best_gpu().is_some()
    }
}

pub fn detect() -> Hardware {
    Hardware {
        gpus: gpus(),
        threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4),
        ram_mb: ram_mb(),
        gpu_build: cfg!(any(feature = "gpu", target_os = "macos")),
    }
}

fn vendor_name(id: u32) -> &'static str {
    match id {
        0x10DE => "NVIDIA",
        0x1002 | 0x1022 => "AMD",
        0x8086 => "Intel",
        0x5143 => "Qualcomm",
        0x106B => "Apple",
        _ => "Autre",
    }
}

#[cfg(windows)]
fn gpus() -> Vec<Gpu> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
    let mut out = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return out;
    };
    let mut i = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(i) } {
        i += 1;
        let Ok(d) = (unsafe { adapter.GetDesc1() }) else { continue };
        if d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue; // « Microsoft Basic Render Driver »
        }
        let len = d.Description.iter().position(|&c| c == 0).unwrap_or(d.Description.len());
        let name = String::from_utf16_lossy(&d.Description[..len]).trim().to_string();
        let vram_mb = (d.DedicatedVideoMemory / (1024 * 1024)) as u64;
        if out.iter().any(|g: &Gpu| g.name == name) {
            continue; // même carte vue par plusieurs sorties
        }
        out.push(Gpu { name, vendor: vendor_name(d.VendorId), vram_mb, integrated: vram_mb < 1024 });
    }
    out
}

#[cfg(target_os = "macos")]
fn gpus() -> Vec<Gpu> {
    use std::ffi::CStr;
    let mut buf = [0u8; 256];
    let mut vram_mb = 0u64;
    let mut integrated = false;
    let ok = unsafe {
        crate::macos::vocailo_mac_gpu_info(buf.as_mut_ptr().cast(), buf.len(), &mut vram_mb, &mut integrated)
    };
    if !ok {
        return Vec::new();
    }
    let name = unsafe { CStr::from_ptr(buf.as_ptr().cast()) }.to_string_lossy().trim().to_string();
    if name.is_empty() {
        return Vec::new();
    }
    let lower = name.to_lowercase();
    let vendor = if lower.contains("apple") {
        "Apple"
    } else if lower.contains("amd") || lower.contains("radeon") {
        "AMD"
    } else if lower.contains("intel") {
        "Intel"
    } else if lower.contains("nvidia") {
        "NVIDIA"
    } else {
        "Autre"
    };
    vec![Gpu { name, vendor, vram_mb, integrated }]
}

#[cfg(not(any(windows, target_os = "macos")))]
fn gpus() -> Vec<Gpu> {
    Vec::new()
}

#[cfg(windows)]
fn ram_mb() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() {
        m.ullTotalPhys / (1024 * 1024)
    } else {
        0
    }
}

#[cfg(target_os = "macos")]
fn ram_mb() -> u64 {
    unsafe { crate::macos::vocailo_mac_ram_mb() }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn ram_mb() -> u64 {
    0
}

/// Mémoire vidéo du GPU principal, vue depuis ce processus.
#[derive(Debug, Clone, Serialize)]
pub struct VramUsage {
    pub gpu: String,
    /// VRAM dédiée totale (Mo).
    pub total_mb: u64,
    /// VRAM occupée par Vocailo (Mo), tous moteurs confondus.
    pub app_mb: u64,
    /// Part de VRAM que Windows accorde à ce processus (Mo).
    pub budget_mb: u64,
}

#[cfg(windows)]
pub fn vram_usage() -> Option<VramUsage> {
    use windows::core::Interface;
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO};
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok()?;
    let mut best: Option<(u64, String, IDXGIAdapter3)> = None;
    let mut i = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(i) } {
        i += 1;
        let Ok(d) = (unsafe { adapter.GetDesc1() }) else { continue };
        if d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue;
        }
        let vram = d.DedicatedVideoMemory as u64;
        if best.as_ref().is_some_and(|(v, _, _)| *v >= vram) {
            continue;
        }
        let Ok(a3) = adapter.cast::<IDXGIAdapter3>() else { continue };
        let len = d.Description.iter().position(|&c| c == 0).unwrap_or(d.Description.len());
        best = Some((vram, String::from_utf16_lossy(&d.Description[..len]).trim().to_string(), a3));
    }
    let (vram, gpu, a3) = best?;
    let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
    unsafe { a3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info) }.ok()?;
    let mb = |b: u64| b / (1024 * 1024);
    Some(VramUsage { gpu, total_mb: mb(vram), app_mb: mb(info.CurrentUsage), budget_mb: mb(info.Budget) })
}

#[cfg(not(windows))]
pub fn vram_usage() -> Option<VramUsage> {
    None
}
