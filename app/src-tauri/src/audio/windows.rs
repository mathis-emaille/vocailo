//! Backend Windows : WASAPI.
//!
//! - Micro : client de capture partagé classique.
//! - Son système : loopback du périphérique de sortie par défaut.
//! - Application : « process loopback » (Windows 10 2004+), qui capture uniquement
//!   le son d'un processus et de ses enfants (ex. Discord et ses sous-processus).

use super::{friendly_name, AudioApp, CaptureCtx, Chunk, InputDevice, SourceSpec, SAMPLE_RATE};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use wasapi::{
    initialize_mta, AudioClient, DeviceEnumerator, Direction, SampleType, SessionState, StreamMode,
    WaveFormat,
};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

struct ProcInfo {
    parent: u32,
    exe: String,
}

/// Instantané de tous les processus : pid -> (parent, exe en minuscules).
fn process_snapshot() -> HashMap<u32, ProcInfo> {
    let mut map = HashMap::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return map;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let exe = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
                map.insert(entry.th32ProcessID, ProcInfo { parent: entry.th32ParentProcessID, exe });
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    map
}

/// Remonte l'arbre tant que le parent porte le même nom d'exécutable :
/// on obtient le processus racine de l'application (ex. le Discord.exe principal).
fn root_of(pid: u32, procs: &HashMap<u32, ProcInfo>) -> u32 {
    let mut cur = pid;
    for _ in 0..64 {
        let Some(info) = procs.get(&cur) else { break };
        match procs.get(&info.parent) {
            Some(p) if p.exe == info.exe && info.parent != cur => cur = info.parent,
            _ => break,
        }
    }
    cur
}

fn is_descendant_of(pid: u32, ancestor: u32, procs: &HashMap<u32, ProcInfo>) -> bool {
    let mut cur = pid;
    for _ in 0..64 {
        if cur == ancestor {
            return true;
        }
        match procs.get(&cur) {
            Some(p) if p.parent != cur && p.parent != 0 => cur = p.parent,
            _ => return false,
        }
    }
    false
}

/// Sessions audio de rendu : liste de (pid, actif).
fn render_sessions() -> Result<Vec<(u32, bool)>, String> {
    let enumerator = DeviceEnumerator::new().map_err(|e| e.to_string())?;
    let collection = enumerator.get_device_collection(Direction::Render).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for dev in &collection {
        let Ok(dev) = dev else { continue };
        let Ok(manager) = dev.get_iaudiosessionmanager() else { continue };
        let Ok(sessions) = manager.get_audiosessionenumerator() else { continue };
        let count = sessions.get_count().unwrap_or(0);
        for i in 0..count {
            let Ok(ctrl) = sessions.get_session(i) else { continue };
            let Ok(state) = ctrl.get_state() else { continue };
            if state == SessionState::Expired {
                continue;
            }
            let Ok(pid) = ctrl.get_process_id() else { continue };
            if pid == 0 {
                continue; // sons système
            }
            out.push((pid, state == SessionState::Active));
        }
    }
    Ok(out)
}

pub fn list_apps() -> Result<Vec<AudioApp>, String> {
    let _ = initialize_mta();
    let procs = process_snapshot();
    let own = std::process::id();
    let mut apps: HashMap<String, AudioApp> = HashMap::new();
    for (pid, active) in render_sessions()? {
        // Ignore nos propres processus (WebView2 de l'interface) et le moteur audio Windows.
        if is_descendant_of(pid, own, &procs) {
            continue;
        }
        let Some(info) = procs.get(&pid) else { continue };
        if info.exe == "audiodg.exe" {
            continue;
        }
        let entry = apps.entry(info.exe.clone()).or_insert_with(|| AudioApp {
            exe: info.exe.clone(),
            name: friendly_name(&info.exe),
            active: false,
            running: true,
        });
        entry.active |= active;
    }
    let mut v: Vec<_> = apps.into_values().collect();
    v.sort_by(|a, b| b.active.cmp(&a.active).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(v)
}

/// Trouve le pid racine à capturer pour un exécutable.
fn resolve_root_pid(exe: &str) -> Option<u32> {
    let procs = process_snapshot();
    // Priorité : racines des processus qui ont une session audio.
    if let Ok(sessions) = render_sessions() {
        let mut roots: Vec<(u32, bool)> = sessions
            .into_iter()
            .filter(|(pid, _)| procs.get(pid).map(|p| p.exe == exe).unwrap_or(false))
            .map(|(pid, active)| (root_of(pid, &procs), active))
            .collect();
        roots.sort_by(|a, b| b.1.cmp(&a.1));
        if let Some((pid, _)) = roots.first() {
            return Some(*pid);
        }
    }
    // Sinon : n'importe quelle racine de cet exécutable.
    procs
        .iter()
        .filter(|(_, p)| p.exe == exe)
        .map(|(pid, _)| root_of(*pid, &procs))
        .next()
}

/// Chemin complet de l'exécutable d'une application en cours (pour son icône).
pub fn exe_path(exe: &str) -> Option<std::path::PathBuf> {
    use windows::core::PWSTR;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    let pid = resolve_root_pid(exe)?;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]).into())
    }
}

pub fn list_input_devices() -> Result<Vec<InputDevice>, String> {
    let _ = initialize_mta();
    let enumerator = DeviceEnumerator::new().map_err(|e| e.to_string())?;
    let default_id = enumerator
        .get_default_device(Direction::Capture)
        .ok()
        .and_then(|d| d.get_id().ok());
    let collection = enumerator.get_device_collection(Direction::Capture).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for dev in &collection {
        let Ok(dev) = dev else { continue };
        let (Ok(id), Ok(name)) = (dev.get_id(), dev.get_friendlyname()) else { continue };
        out.push(InputDevice { is_default: Some(&id) == default_id.as_ref(), id, name });
    }
    Ok(out)
}

/// Crée un client audio (non initialisé) pour une source. `pid` : processus déjà résolu
/// pour une application.
fn make_client(spec: &SourceSpec, pid: Option<u32>) -> Result<AudioClient, String> {
    let e = |err: wasapi::WasapiError| err.to_string();
    match spec {
        SourceSpec::Mic { device_id } => {
            let en = DeviceEnumerator::new().map_err(e)?;
            let dev = match device_id {
                Some(id) => en.get_device(id).map_err(e)?,
                None => en.get_default_device(Direction::Capture).map_err(e)?,
            };
            dev.get_iaudioclient().map_err(e)
        }
        SourceSpec::System => {
            let en = DeviceEnumerator::new().map_err(e)?;
            let dev = en.get_default_device(Direction::Render).map_err(e)?;
            // Client de rendu initialisé en capture => loopback.
            dev.get_iaudioclient().map_err(e)
        }
        SourceSpec::App { exe, name } => {
            let pid = pid
                .or_else(|| resolve_root_pid(exe))
                .ok_or_else(|| format!("{name} n'est pas lancé : impossible de capturer son audio."))?;
            AudioClient::new_application_loopback_client(pid, true)
                .map_err(|err| tr!("Capture de {name} impossible (Windows 10 2004+ requis) : {err}", "Could not capture {name} (Windows 10 2004+ required): {err}", "No se pudo capturar {name} (se requiere Windows 10 2004+): {err}", "{name} kann nicht aufgenommen werden (Windows 10 2004+ erforderlich): {err}"))
        }
    }
}

/// Ouvre et initialise le client. On essaie d'abord un buffer de 200 ms (robuste aux
/// ralentissements), puis la valeur par défaut du moteur audio.
fn open_client(spec: &SourceSpec, pid: Option<u32>, fmt: &WaveFormat) -> Result<AudioClient, String> {
    let mut last_err = String::new();
    for buf in [2_000_000i64, 0] {
        let mut client = make_client(spec, pid)?;
        let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: buf };
        match client.initialize_client(fmt, Direction::Capture, mode, None) {
            Ok(()) => return Ok(client),
            Err(err) => last_err = err.to_string(),
        }
    }
    Err(tr!("Initialisation audio impossible : {last_err}", "Audio initialization failed: {last_err}", "No se pudo inicializar el audio: {last_err}", "Audio-Initialisierung fehlgeschlagen: {last_err}"))
}

struct Stream {
    client: AudioClient,
    event: wasapi::Handle,
    capture: wasapi::AudioCaptureClient,
}

impl Stream {
    fn open(spec: &SourceSpec, pid: Option<u32>) -> Result<Self, String> {
        // Float 32 bits stéréo 48 kHz ; WASAPI convertit au besoin (autoconvert).
        let fmt = WaveFormat::new(32, 32, SampleType::Float, SAMPLE_RATE as usize, 2, None);
        let client = open_client(spec, pid, &fmt)?;
        let event = client.set_get_eventhandle().map_err(|e| e.to_string())?;
        let capture = client.get_audiocaptureclient().map_err(|e| e.to_string())?;
        client.start_stream().map_err(|e| e.to_string())?;
        Ok(Self { client, event, capture })
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.client.stop_stream();
    }
}

/// Le processus `pid` existe toujours et porte bien ce nom d'exécutable.
fn alive(pid: u32, exe: &str) -> bool {
    process_snapshot().get(&pid).is_some_and(|p| p.exe == exe)
}

/// Intervalle de surveillance du processus capturé.
const WATCH_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// Boucle de capture bloquante. Envoie `Ok(())` sur `ready` une fois le flux démarré.
///
/// Pour une application, le process loopback est lié à un pid : si l'application est
/// fermée puis relancée, l'ancien flux reste muet. On surveille donc le pid et on rouvre
/// le flux sur la nouvelle instance dès qu'elle apparaît (silence entre les deux).
pub fn capture_loop(
    spec: &SourceSpec,
    ctx: CaptureCtx,
    ready: Sender<Result<(), String>>,
) -> Result<(), String> {
    let _ = initialize_mta();
    let app_exe = match spec {
        SourceSpec::App { exe, .. } => Some(exe.clone()),
        _ => None,
    };
    let mut pid = app_exe.as_deref().and_then(resolve_root_pid);
    let mut stream = match Stream::open(spec, pid) {
        Ok(v) => {
            let _ = ready.send(Ok(()));
            Some(v)
        }
        Err(err) => {
            let _ = ready.send(Err(err.clone()));
            return Err(err);
        }
    };
    let mut last_watch = std::time::Instant::now();

    let mut queue: VecDeque<u8> = VecDeque::with_capacity(SAMPLE_RATE as usize * 8);
    loop {
        if ctx.stop.load(Ordering::Relaxed) {
            return Ok(());
        }

        if let Some(exe) = &app_exe {
            if last_watch.elapsed() >= WATCH_EVERY {
                last_watch = std::time::Instant::now();
                if stream.is_some() && !pid.is_some_and(|p| alive(p, exe)) {
                    stream = None; // application fermée : on attend son retour
                    pid = None;
                }
                if stream.is_none() {
                    if let Some(p) = resolve_root_pid(exe) {
                        if let Ok(s) = Stream::open(spec, Some(p)) {
                            stream = Some(s);
                            pid = Some(p);
                        }
                    }
                }
            }
        }

        let Some(st) = &stream else {
            std::thread::sleep(std::time::Duration::from_millis(100));
            continue;
        };
        // Timeout = pas de son (normal en loopback quand l'app est silencieuse).
        let _ = st.event.wait_for_event(100);
        let mut err = None;
        loop {
            match st.capture.get_next_packet_size() {
                Ok(Some(n)) if n > 0 => {
                    if let Err(e) = st.capture.read_from_device_to_deque(&mut queue) {
                        err = Some(e.to_string());
                        break;
                    }
                }
                Ok(_) => break,
                Err(e) => {
                    err = Some(e.to_string());
                    break;
                }
            }
        }
        if !queue.is_empty() {
            let bytes = queue.make_contiguous();
            let samples: Vec<f32> = bytes
                .chunks_exact(8)
                .map(|fr| {
                    let l = f32::from_le_bytes([fr[0], fr[1], fr[2], fr[3]]);
                    let r = f32::from_le_bytes([fr[4], fr[5], fr[6], fr[7]]);
                    (l + r) * 0.5
                })
                .collect();
            queue.clear();
            let at = ctx.started.elapsed().as_secs_f64();
            if ctx.tx.send(Chunk { at, samples }).is_err() {
                return Ok(());
            }
        }
        if let Some(e) = err {
            if app_exe.is_some() {
                // Flux d'application perdu : on retentera à la prochaine surveillance.
                queue.clear();
                stream = None;
                pid = None;
                continue;
            }
            return Err(tr!("Flux audio interrompu : {e}", "Audio stream interrupted: {e}", "Flujo de audio interrumpido: {e}", "Audiostream unterbrochen: {e}"));
        }
    }
}
