use super::{AudioApp, CaptureCtx, InputDevice, SourceSpec};

fn msg() -> String {
    tr!(
        "La capture audio n'est pas encore disponible sur ce système.",
        "Audio capture is not available on this system yet.",
        "La captura de audio aún no está disponible en este sistema.",
        "Audioaufnahme ist auf diesem System noch nicht verfügbar."
    )
}

pub fn list_apps() -> Result<Vec<AudioApp>, String> {
    Err(msg())
}

pub fn list_input_devices() -> Result<Vec<InputDevice>, String> {
    Err(msg())
}

pub fn capture_loop(
    _spec: &SourceSpec,
    _ctx: CaptureCtx,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let _ = ready.send(Err(msg()));
    Err(msg())
}
