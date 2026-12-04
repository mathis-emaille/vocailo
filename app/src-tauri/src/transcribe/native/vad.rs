//! Détection de parole (Silero VAD v4 sur ONNX Runtime) et environnement ORT partagé.
//!
//! Remplace le wrapper sherpa-onnx pour Silero VAD : un seul runtime ONNX pour la VAD et la
//! diarisation, pas de conflit de symboles.

use super::models;
use crate::transcribe::chunks;
use ndarray::{Array2, Array3};
use ort::environment::Environment;
use ort::logging::LogLevel;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;
use std::collections::VecDeque;
use std::sync::OnceLock;

/// Taille d'une fenêtre Silero VAD à 16 kHz (32 ms).
pub const WINDOW: usize = 512;

const VAD_MODEL: &str = "silero_vad.onnx";
const THRESHOLD: f32 = 0.5;
const MIN_SILENCE_S: f64 = 0.5;
const MIN_SPEECH_S: f64 = 0.25;
const MAX_SPEECH_S: f64 = 25.0;
const SR: f64 = chunks::SR as f64;

static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

/// Environnement ONNX Runtime partagé (initialisé une seule fois, silencieux).
pub fn ort_env() -> Result<&'static Environment, String> {
    ORT_ENV
        .get_or_init(|| {
            let env = ort::init().with_name("vocailo").build().map_err(|e| format!("ONNX Runtime : {e}"))?;
            env.set_log_level(LogLevel::Error);
            Ok(env)
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Détecteur d'activité vocale Silero VAD v4 au fil de l'eau.
pub struct SileroVad {
    session: Session,
    h: Array3<f32>,
    c: Array3<f32>,
    buf: Vec<f32>,
    state: State,
    out: VecDeque<(f64, f64)>,
}

/// Machine à états de découpage en tours de parole (hystérésis silence/parole).
struct State {
    pos: usize,
    triggered: bool,
    speech_start: usize,
    temp_end: Option<usize>,
    min_silence: usize,
    min_speech: usize,
    max_speech: usize,
}

impl State {
    fn new() -> Self {
        Self {
            pos: 0,
            triggered: false,
            speech_start: 0,
            temp_end: None,
            min_silence: (MIN_SILENCE_S * SR) as usize,
            min_speech: (MIN_SPEECH_S * SR) as usize,
            max_speech: (MAX_SPEECH_S * SR) as usize,
        }
    }

    /// Met à jour l'état après une fenêtre de `WINDOW` échantillons de probabilité `prob`.
    fn step(&mut self, prob: f32, out: &mut VecDeque<(f64, f64)>) {
        let win_start = self.pos;
        self.pos += WINDOW;

        if prob >= THRESHOLD {
            if !self.triggered {
                self.triggered = true;
                self.speech_start = win_start;
                self.temp_end = None;
            } else {
                self.temp_end = None;
                if self.pos - self.speech_start >= self.max_speech {
                    self.emit(self.pos, out);
                    self.speech_start = self.pos;
                }
            }
            return;
        }

        if !self.triggered {
            return;
        }
        // Hystérésis : on maintient la parole tant que la probabilité ne chute pas sous seuil - 0,15.
        if prob >= THRESHOLD - 0.15 {
            if self.pos - self.speech_start >= self.max_speech {
                self.emit(self.pos, out);
                self.speech_start = self.pos;
                self.temp_end = None;
            }
            return;
        }

        let silence_start = *self.temp_end.get_or_insert(win_start);
        if self.pos - silence_start >= self.min_silence {
            if silence_start.saturating_sub(self.speech_start) >= self.min_speech {
                self.emit(silence_start, out);
            }
            self.triggered = false;
            self.temp_end = None;
        }
    }

    fn flush(&mut self, out: &mut VecDeque<(f64, f64)>) {
        if self.triggered {
            let end = self.temp_end.unwrap_or(self.pos);
            if end.saturating_sub(self.speech_start) >= self.min_speech {
                self.emit(end, out);
            }
            self.triggered = false;
            self.temp_end = None;
        }
    }

    fn emit(&self, end: usize, out: &mut VecDeque<(f64, f64)>) {
        if end > self.speech_start {
            out.push_back((self.speech_start as f64 / SR, end as f64 / SR));
        }
    }
}

impl SileroVad {
    pub fn new() -> Result<Self, String> {
        let env = ort_env()?;
        let path = models::bundled(VAD_MODEL)?;
        let b = Session::builder(env).map_err(|e| format!("VAD : {e}"))?;
        let b = b.with_optimization_level(GraphOptimizationLevel::Level3).map_err(|e| format!("VAD : {e}"))?;
        let b = b.with_intra_threads(1).map_err(|e| format!("VAD : {e}"))?;
        let mut b = b.with_inter_threads(1).map_err(|e| format!("VAD : {e}"))?;
        let session = b.commit_from_file(&path).map_err(|e| format!("VAD : {e}"))?;
        Ok(Self {
            session,
            h: Array3::zeros((2, 1, 64)),
            c: Array3::zeros((2, 1, 64)),
            buf: Vec::with_capacity(WINDOW),
            state: State::new(),
            out: VecDeque::new(),
        })
    }

    /// Ajoute de l'audio mono 16 kHz. Chaque fenêtre complète de 512 échantillons est analysée.
    pub fn accept_waveform(&mut self, samples: &[f32]) -> Result<(), String> {
        self.buf.extend_from_slice(samples);
        let mut offset = 0;
        let mut win = [0.0f32; WINDOW];
        while offset + WINDOW <= self.buf.len() {
            win.copy_from_slice(&self.buf[offset..offset + WINDOW]);
            let prob = self.infer(&win)?;
            self.state.step(prob, &mut self.out);
            offset += WINDOW;
        }
        if offset > 0 {
            self.buf.drain(..offset);
        }
        Ok(())
    }

    /// Termine le flux : analyse l'éventuelle dernière fenêtre incomplète et ferme le tour en cours.
    pub fn flush(&mut self) -> Result<(), String> {
        if !self.buf.is_empty() {
            let mut pad = vec![0.0f32; WINDOW];
            let n = self.buf.len().min(WINDOW);
            pad[..n].copy_from_slice(&self.buf[..n]);
            self.buf.clear();
            let prob = self.infer(&pad)?;
            self.state.step(prob, &mut self.out);
        }
        self.state.flush(&mut self.out);
        Ok(())
    }

    pub fn pop(&mut self) -> Option<(f64, f64)> {
        self.out.pop_front()
    }

    fn infer(&mut self, window: &[f32]) -> Result<f32, String> {
        let x = Array2::from_shape_vec((1, WINDOW), window.to_vec()).map_err(|e| e.to_string())?;
        let outputs = self
            .session
            .run(ort::inputs![
                "x" => TensorRef::from_array_view(x.view()).map_err(|e| e.to_string())?,
                "h" => TensorRef::from_array_view(self.h.view()).map_err(|e| e.to_string())?,
                "c" => TensorRef::from_array_view(self.c.view()).map_err(|e| e.to_string())?,
            ])
            .map_err(|e| format!("VAD : {e}"))?;
        let prob_arr = outputs["prob"].try_extract_array::<f32>().map_err(|e| e.to_string())?;
        let prob = *prob_arr.iter().next().unwrap_or(&0.0);
        let new_h = outputs["new_h"].try_extract_array::<f32>().map_err(|e| e.to_string())?;
        let new_c = outputs["new_c"].try_extract_array::<f32>().map_err(|e| e.to_string())?;
        self.h.assign(&new_h);
        self.c.assign(&new_c);
        Ok(prob)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_machine_detects_speech_and_filters_short_bursts() {
        let mut st = State::new();
        let mut out = VecDeque::new();
        // 0,5 s de silence (~16 fenêtres)
        for _ in 0..16 {
            st.step(0.05, &mut out);
        }
        // Bruit bref de 3 fenêtres (~96 ms < min_speech 250 ms) puis silence 0,6 s (20 fenêtres)
        for _ in 0..3 {
            st.step(0.9, &mut out);
        }
        for _ in 0..20 {
            st.step(0.05, &mut out);
        }
        assert!(out.is_empty(), "bruit trop court ignoré");

        // Parole de 1 s (32 fenêtres) puis silence 0,6 s (20 fenêtres)
        for _ in 0..32 {
            st.step(0.85, &mut out);
        }
        for _ in 0..20 {
            st.step(0.05, &mut out);
        }
        assert_eq!(out.len(), 1);
        let (s, e) = out.pop_front().unwrap();
        assert!((e - s - 1.024).abs() < 0.05, "durée attendue ~1 s, obtenu {s}..{e}");
    }

    #[test]
    fn state_machine_splits_long_speech_and_flushes_tail() {
        let mut st = State::new();
        let mut out = VecDeque::new();
        // 30 s continus de parole (~938 fenêtres) -> coupé à 25 s + reste au flush
        for _ in 0..938 {
            st.step(0.9, &mut out);
        }
        assert_eq!(out.len(), 1);
        let (s0, e0) = out.pop_front().unwrap();
        assert!((e0 - s0 - 25.0).abs() < 0.1);
        st.flush(&mut out);
        assert_eq!(out.len(), 1);
        let (s1, e1) = out.pop_front().unwrap();
        assert!((e1 - s1 - 5.0).abs() < 0.1);
    }
}
