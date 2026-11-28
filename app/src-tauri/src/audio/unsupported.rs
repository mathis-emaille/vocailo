use super::{AudioApp, CaptureCtx, InputDevice, SourceSpec};

const MSG: &str = "La capture audio n'est pas encore disponible sur ce système (Windows uniquement pour l'instant).";

pub fn list_apps() -> Result<Vec<AudioApp>, String> {
    Err(MSG.into())
}

pub fn list_input_devices() -> Result<Vec<InputDevice>, String> {
    Err(MSG.into())
}

pub fn capture_loop(
    _spec: &SourceSpec,
    _ctx: CaptureCtx,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let _ = ready.send(Err(MSG.into()));
    Err(MSG.into())
}
