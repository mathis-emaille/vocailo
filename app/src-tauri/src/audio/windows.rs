//! WASAPI. Mic: shared capture client. System: loopback of every active output, mixed.
//! App: process loopback (Windows 10 2004+), which captures a process and its children only.

use super::{friendly_name, AudioApp, CaptureCtx, Chunk, InputDevice, SourceSpec, SAMPLE_RATE};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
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

/// Exe names are lowercased.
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

/// Walks up while the parent has the same exe name, to reach the app's main process.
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

/// Audio sessions as (pid, active).
fn sessions(dir: Direction) -> Result<Vec<(u32, bool)>, String> {
    let enumerator = DeviceEnumerator::new().map_err(|e| e.to_string())?;
    let collection = enumerator.get_device_collection(dir).map_err(|e| e.to_string())?;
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
                continue; // system sounds
            }
            out.push((pid, state == SessionState::Active));
        }
    }
    Ok(out)
}

/// True while a process named `exe` holds an active microphone stream: voice apps open it only
/// during a call.
pub fn capturing(exe: &str) -> bool {
    let _ = initialize_mta();
    let Ok(list) = sessions(Direction::Capture) else { return false };
    let procs = process_snapshot();
    list.iter().any(|(pid, active)| *active && procs.get(pid).is_some_and(|p| p.exe.eq_ignore_ascii_case(exe)))
}

pub fn list_apps() -> Result<Vec<AudioApp>, String> {
    let _ = initialize_mta();
    let procs = process_snapshot();
    let own = std::process::id();
    let mut apps: HashMap<String, AudioApp> = HashMap::new();
    for (pid, active) in sessions(Direction::Render)? {
        // Skip our own processes (UI WebView2) and the Windows audio engine.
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

fn resolve_root_pid(exe: &str) -> Option<u32> {
    let procs = process_snapshot();
    // Prefer roots of processes that have an audio session.
    if let Ok(sessions) = sessions(Direction::Render) {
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
    procs
        .iter()
        .filter(|(_, p)| p.exe == exe)
        .map(|(pid, _)| root_of(*pid, &procs))
        .next()
}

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

fn mic_client(device_id: &Option<String>) -> Result<AudioClient, String> {
    let e = |err: wasapi::WasapiError| err.to_string();
    let en = DeviceEnumerator::new().map_err(e)?;
    let dev = match device_id {
        Some(id) => en.get_device(id).map_err(e)?,
        None => en.get_default_device(Direction::Capture).map_err(e)?,
    };
    dev.get_iaudioclient().map_err(e)
}

/// A render device's client initialized for capture gives its loopback.
fn output_client(device_id: &str) -> Result<AudioClient, String> {
    let e = |err: wasapi::WasapiError| err.to_string();
    DeviceEnumerator::new().map_err(e)?.get_device(device_id).map_err(e)?.get_iaudioclient().map_err(e)
}

fn app_client(name: &str, pid: u32) -> Result<AudioClient, String> {
    AudioClient::new_application_loopback_client(pid, true)
        .map_err(|err| tr!("Capture de {name} impossible (Windows 10 2004+ requis) : {err}", "Could not capture {name} (Windows 10 2004+ required): {err}", "No se pudo capturar {name} (se requiere Windows 10 2004+): {err}", "{name} kann nicht aufgenommen werden (Windows 10 2004+ erforderlich): {err}"))
}

/// Tries a 200 ms buffer first (survives stalls), then the audio engine default.
fn open_client(make: &dyn Fn() -> Result<AudioClient, String>, fmt: &WaveFormat) -> Result<AudioClient, String> {
    let mut last_err = String::new();
    for buf in [2_000_000i64, 0] {
        let mut client = make()?;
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
    queue: VecDeque<u8>,
}

impl Stream {
    fn open(make: &dyn Fn() -> Result<AudioClient, String>) -> Result<Self, String> {
        // WASAPI converts to this format as needed (autoconvert).
        let fmt = WaveFormat::new(32, 32, SampleType::Float, SAMPLE_RATE as usize, 2, None);
        let client = open_client(make, &fmt)?;
        let event = client.set_get_eventhandle().map_err(|e| e.to_string())?;
        let capture = client.get_audiocaptureclient().map_err(|e| e.to_string())?;
        client.start_stream().map_err(|e| e.to_string())?;
        Ok(Self { client, event, capture, queue: VecDeque::with_capacity(SAMPLE_RATE as usize * 8) })
    }

    /// Everything available, as mono.
    fn read(&mut self) -> Result<Vec<f32>, String> {
        loop {
            match self.capture.get_next_packet_size() {
                Ok(Some(n)) if n > 0 => self.capture.read_from_device_to_deque(&mut self.queue).map_err(|e| e.to_string()).map(|_| ())?,
                Ok(_) => break,
                Err(e) => return Err(e.to_string()),
            }
        }
        let out = self
            .queue
            .make_contiguous()
            .chunks_exact(8)
            .map(|fr| (f32::from_le_bytes([fr[0], fr[1], fr[2], fr[3]]) + f32::from_le_bytes([fr[4], fr[5], fr[6], fr[7]])) * 0.5)
            .collect();
        self.queue.clear();
        Ok(out)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.client.stop_stream();
    }
}

/// Peak meters (0..1, after app volume) of every active output and of every app session on them.
#[derive(Default)]
struct Meters {
    outputs: Vec<(String, f32)>,
    sessions: Vec<(u32, f32)>,
}

fn meters() -> Meters {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::Media::Audio::{eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
    let mut m = Meters::default();
    unsafe {
        let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return m };
        let Ok(devs) = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return m };
        for i in 0..devs.GetCount().unwrap_or(0) {
            let Ok(dev) = devs.Item(i) else { continue };
            if let (Ok(id), Ok(meter)) = (dev.GetId(), dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)) {
                let s = id.to_string().unwrap_or_default();
                CoTaskMemFree(Some(id.0 as *const _));
                m.outputs.push((s, meter.GetPeakValue().unwrap_or(0.0)));
            }
            let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let Ok(list) = mgr.GetSessionEnumerator() else { continue };
            for j in 0..list.GetCount().unwrap_or(0) {
                let Ok(ctl) = list.GetSession(j) else { continue };
                let (Ok(ctl2), Ok(meter)) = (ctl.cast::<IAudioSessionControl2>(), ctl.cast::<IAudioMeterInformation>()) else { continue };
                let pid = ctl2.GetProcessId().unwrap_or(0);
                if pid != 0 {
                    m.sessions.push((pid, meter.GetPeakValue().unwrap_or(0.0)));
                }
            }
        }
    }
    m
}

/// Virtual cards that forward their sound to another output: capturing both would double it.
const ROUTERS: [&str; 4] = ["sonar", "voicemeeter", "vb-audio", "audiorelay"];

/// Active outputs to capture as (id, name). Routers only if asked, or if they are all there is.
fn outputs(with_routers: bool) -> Vec<(String, String)> {
    let Ok(en) = DeviceEnumerator::new() else { return Vec::new() };
    let Ok(coll) = en.get_device_collection(Direction::Render) else { return Vec::new() };
    let all: Vec<(String, String)> = (&coll)
        .into_iter()
        .filter_map(|d| d.ok())
        .filter_map(|d| Some((d.get_id().ok()?, d.get_friendlyname().unwrap_or_default())))
        .collect();
    let is_router = |n: &str| ROUTERS.iter().any(|r| n.to_lowercase().contains(r));
    if with_routers || all.iter().all(|(_, n)| is_router(n)) {
        return all;
    }
    all.into_iter().filter(|(_, n)| !is_router(n)).collect()
}

enum Source {
    Mic { stream: Option<Stream> },
    /// Every active output, mixed: sound reaches the track whatever device it plays on.
    System { streams: Vec<(String, String, Stream)>, with_routers: bool },
    /// Process loopback is bound to a pid: if the app restarts, the old stream stays silent,
    /// so the pid is watched and the stream reopened on the new instance.
    App { exe: String, name: String, pid: Option<u32>, own: Vec<u32>, stream: Option<Stream>, retries: u32 },
}

impl Source {
    fn label(&self) -> String {
        match self {
            Source::App { name, .. } => name.clone(),
            _ => tr!("le son du PC", "PC sound", "el sonido del PC", "der PC-Ton"),
        }
    }

    fn stream_count(&self) -> usize {
        match self {
            Source::Mic { stream, .. } | Source::App { stream, .. } => stream.is_some() as usize,
            Source::System { streams, .. } => streams.len(),
        }
    }

    /// Opens or follows the streams: new outputs, app restarted. Logs what changed.
    fn refresh(&mut self, log: &mut dyn FnMut(String)) {
        match self {
            Source::Mic { .. } => {}
            Source::System { streams, with_routers } => {
                let want = outputs(*with_routers);
                streams.retain(|(id, name, _)| {
                    let keep = want.iter().any(|(w, _)| w == id);
                    if !keep {
                        log(tr!("Sortie retirée : {name}", "Output removed: {name}", "Salida retirada: {name}", "Ausgabe entfernt: {name}"));
                    }
                    keep
                });
                for (id, name) in want {
                    if streams.iter().any(|(s, _, _)| *s == id) {
                        continue;
                    }
                    match Stream::open(&|| output_client(&id)) {
                        Ok(s) => streams.push((id, name, s)),
                        Err(e) => log(tr!("Sortie {name} non capturée : {e}", "Output {name} not captured: {e}", "Salida {name} no capturada: {e}", "Ausgabe {name} nicht aufgenommen: {e}")),
                    }
                }
            }
            Source::App { exe, name, pid, own, stream, .. } => {
                let procs = process_snapshot();
                if stream.is_some() && !pid.is_some_and(|p| procs.get(&p).is_some_and(|i| i.exe == *exe)) {
                    log(tr!("{name} fermé", "{name} closed", "{name} cerrado", "{name} geschlossen"));
                    *stream = None;
                    *pid = None;
                }
                if stream.is_none() {
                    if let Some(p) = resolve_root_pid(exe) {
                        if let Ok(s) = Stream::open(&|| app_client(name, p)) {
                            *stream = Some(s);
                            *pid = Some(p);
                        }
                    }
                }
                *own = procs.iter().filter(|(_, i)| i.exe == *exe).map(|(p, _)| *p).collect();
            }
        }
    }

    /// How loud the source plays right now, according to Windows.
    fn expected(&self, m: &Meters) -> f32 {
        match self {
            Source::Mic { .. } => 0.0,
            Source::System { .. } => m.outputs.iter().map(|o| o.1).fold(0.0, f32::max),
            Source::App { own, .. } => m.sessions.iter().filter(|s| own.contains(&s.0)).map(|s| s.1).fold(0.0, f32::max),
        }
    }

    /// Plays but captures nothing: reopens differently. System: adds routed outputs.
    /// App: targets the process that plays, alternately with its root (tree) and alone.
    fn restart(&mut self, m: &Meters) {
        match self {
            Source::Mic { .. } => {}
            Source::System { streams, with_routers } => {
                streams.clear();
                *with_routers = true;
            }
            Source::App { exe, name, pid, own, stream, retries } => {
                *retries += 1;
                let procs = process_snapshot();
                let loud = m.sessions.iter().filter(|s| own.contains(&s.0)).max_by(|a, b| a.1.total_cmp(&b.1)).map(|s| s.0);
                let target = loud.map(|p| if *retries % 2 == 1 { root_of(p, &procs) } else { p }).or_else(|| resolve_root_pid(exe));
                *stream = None;
                if let Some(p) = target {
                    if let Ok(s) = Stream::open(&|| app_client(name, p)) {
                        *stream = Some(s);
                        *pid = Some(p);
                    }
                }
            }
        }
    }

    /// Reads and mixes every stream. A lost stream is dropped (reopened at the next refresh),
    /// except the mic, whose loss ends the track.
    fn read(&mut self, log: &mut dyn FnMut(String)) -> Result<Vec<f32>, String> {
        let mut mix: Vec<f32> = Vec::new();
        let mut add = |v: Vec<f32>| {
            if mix.len() < v.len() {
                mix.resize(v.len(), 0.0);
            }
            for (m, s) in mix.iter_mut().zip(v) {
                *m += s;
            }
        };
        match self {
            Source::Mic { stream, .. } => {
                if let Some(s) = stream {
                    add(s.read().map_err(|e| tr!("Flux audio interrompu : {e}", "Audio stream interrupted: {e}", "Flujo de audio interrumpido: {e}", "Audiostream unterbrochen: {e}"))?);
                }
            }
            Source::System { streams, .. } => {
                streams.retain_mut(|(_, name, s)| match s.read() {
                    Ok(v) => {
                        add(v);
                        true
                    }
                    Err(e) => {
                        log(tr!("Sortie {name} perdue : {e}", "Output {name} lost: {e}", "Salida {name} perdida: {e}", "Ausgabe {name} verloren: {e}"));
                        false
                    }
                });
            }
            Source::App { name, stream, pid, .. } => {
                if let Some(s) = stream {
                    match s.read() {
                        Ok(v) => add(v),
                        Err(e) => {
                            log(tr!("Flux de {name} perdu : {e}", "{name} stream lost: {e}", "Flujo de {name} perdido: {e}", "Stream von {name} verloren: {e}"));
                            *stream = None;
                            *pid = None;
                        }
                    }
                }
            }
        }
        Ok(mix)
    }

    fn wait(&self) {
        match self {
            // A timeout is normal in loopback when nothing plays.
            Source::Mic { stream: Some(s), .. } | Source::App { stream: Some(s), .. } => {
                let _ = s.event.wait_for_event(100);
            }
            Source::System { streams, .. } if !streams.is_empty() => std::thread::sleep(Duration::from_millis(10)),
            _ => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

const WATCH_EVERY: Duration = Duration::from_secs(2);
const METER_EVERY: Duration = Duration::from_millis(250);
/// Meter peak above which the source is considered playing.
const PLAYING: f32 = 0.01;
/// Captured peak below which the track is considered silent (digital silence is 0).
const HEARD: f32 = 0.0005;
/// Silent watch windows while playing before restarting the stream, then between restarts.
const STALL_RESTART: u32 = 2;
const STALL_RETRY: u32 = 5;

/// Sends `Ok(())` on `ready` once the first stream has started.
///
/// Watches the Windows meters: if the source plays but the track stays silent, the stream is
/// restarted (a known WASAPI failure: process loopback silent for no reason), then the track is
/// flagged `silent` until sound arrives.
pub fn capture_loop(spec: &SourceSpec, ctx: CaptureCtx, ready: Sender<Result<(), String>>) -> Result<(), String> {
    let _ = initialize_mta();
    let health = ctx.health;
    let mut log = |msg: String| health.note(ctx.started, msg);
    let mut src = match spec {
        SourceSpec::Mic { device_id } => {
            let device_id = device_id.clone();
            match Stream::open(&|| mic_client(&device_id)) {
                Ok(s) => Source::Mic { stream: Some(s) },
                Err(e) => {
                    let _ = ready.send(Err(e.clone()));
                    return Err(e);
                }
            }
        }
        SourceSpec::System => Source::System { streams: Vec::new(), with_routers: false },
        SourceSpec::App { exe, name } => {
            let Some(p) = resolve_root_pid(exe) else {
                let e = format!("{name} n'est pas lancé : impossible de capturer son audio.");
                let _ = ready.send(Err(e.clone()));
                return Err(e);
            };
            match Stream::open(&|| app_client(name, p)) {
                Ok(s) => Source::App { exe: exe.clone(), name: name.clone(), pid: Some(p), own: Vec::new(), stream: Some(s), retries: 0 },
                Err(e) => {
                    let _ = ready.send(Err(e.clone()));
                    return Err(e);
                }
            }
        }
    };
    src.refresh(&mut log);
    if matches!(src, Source::System { .. }) && src.stream_count() == 0 {
        let e = tr!("Aucune sortie audio à capturer", "No audio output to capture", "Ninguna salida de audio para capturar", "Keine Audioausgabe zum Aufnehmen");
        let _ = ready.send(Err(e.clone()));
        return Err(e);
    }
    let _ = ready.send(Ok(()));
    if let Source::System { streams, .. } = &src {
        let names = streams.iter().map(|s| s.1.as_str()).collect::<Vec<_>>().join(", ");
        log(tr!("Sorties capturées : {names}", "Captured outputs: {names}", "Salidas capturadas: {names}", "Aufgenommene Ausgaben: {names}"));
    }

    let watched = !matches!(src, Source::Mic { .. });
    let (mut last_watch, mut last_meter) = (Instant::now(), Instant::now());
    let (mut expected, mut heard, mut stalls) = (0f32, 0f32, 0u32);
    let mut last_meters = Meters::default();
    loop {
        if ctx.stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        if watched && last_meter.elapsed() >= METER_EVERY {
            last_meter = Instant::now();
            last_meters = meters();
            expected = expected.max(src.expected(&last_meters));
        }
        if watched && last_watch.elapsed() >= WATCH_EVERY {
            last_watch = Instant::now();
            src.refresh(&mut log);
            if heard > HEARD {
                if health.silent.load(Ordering::Relaxed) {
                    log(tr!("Son de nouveau capté", "Sound captured again", "Sonido captado de nuevo", "Ton wieder aufgenommen"));
                }
                health.set_silent(false);
                stalls = 0;
            } else if expected > PLAYING {
                stalls += 1;
                if stalls == STALL_RESTART || (stalls > STALL_RESTART && (stalls - STALL_RESTART) % STALL_RETRY == 0) {
                    let label = src.label();
                    log(tr!("Silence alors que {label} joue du son : capture relancée", "Silent while {label} plays sound: capture restarted", "Silencio mientras {label} reproduce sonido: captura reiniciada", "Stille, obwohl {label} Ton abspielt: Aufnahme neu gestartet"));
                    src.restart(&last_meters);
                    src.refresh(&mut log);
                } else if stalls == STALL_RESTART + 1 {
                    health.set_silent(true);
                }
            }
            expected = 0.0;
            heard = 0.0;
        }
        src.wait();
        let samples = src.read(&mut log)?;
        if !samples.is_empty() {
            heard = samples.iter().fold(heard, |m, s| m.max(s.abs()));
            let at = ctx.started.elapsed().as_secs_f64();
            if ctx.tx.send(Chunk { at, samples }).is_err() {
                return Ok(());
            }
        }
    }
}
