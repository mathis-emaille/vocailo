//! Splits a track into speech turns for models that return no timestamps: each chunk is
//! transcribed alone and keeps its start time. Side effect: silences are not billed.

use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymErr;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const SR: u32 = 16_000;

/// Seconds, like the constants below.
const MAX_CHUNK: f64 = 30.0;
const SPLIT_SILENCE: f64 = 0.6;
/// Shorter regions are clicks or noise.
const MIN_REGION: f64 = 0.35;
/// Margin around each chunk.
const PAD: f64 = 0.2;

pub struct AudioChunk {
    pub start: f64,
    pub end: f64,
    /// Mono 16-bit 16 kHz WAV.
    pub wav: Vec<u8>,
}

pub fn decode_mono_16k(path: &Path) -> Result<Vec<f32>, String> {
    let mut mono = Vec::new();
    let mut src_sr = 48_000;
    decode_mono(path, |sr, _, block| {
        src_sr = sr;
        mono.extend_from_slice(block);
        Ok(())
    })?;
    Ok(resample(&mono, src_sr, SR))
}

/// Streams any supported file (audio or video) as mono blocks. `f` gets the source rate and the
/// total frame count when the container knows it.
pub fn decode_mono(path: &Path, mut f: impl FnMut(u32, Option<u64>, &[f32]) -> Result<(), String>) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| tr!("Format audio non reconnu : {e}", "Unrecognized audio format: {e}", "Formato de audio no reconocido: {e}", "Unbekanntes Audioformat: {e}"))?;
    let mut format = probed.format;
    // Video containers list several tracks: take the first one with a decodable audio codec.
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some())
        .or_else(|| format.default_track())
        .ok_or_else(|| tr!("Aucune piste audio", "No audio track", "No hay pista de audio", "Keine Audiospur"))?;
    let track_id = track.id;
    let src_sr = track.codec_params.sample_rate.unwrap_or(48_000);
    let frames = track.codec_params.n_frames;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| tr!("Codec non pris en charge : {e}", "Unsupported codec: {e}", "Códec no compatible: {e}", "Nicht unterstützter Codec: {e}"))?;

    let mut mono = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymErr::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymErr::ResetRequired) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buf) => {
                let spec = *buf.spec();
                let ch = spec.channels.count().max(1);
                let mut sb = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
                sb.copy_interleaved_ref(buf);
                mono.clear();
                mono.extend(sb.samples().chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32));
                f(src_sr, frames, &mono)?;
            }
            Err(SymErr::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

/// Moving average + linear interpolation: crude but enough for voice.
fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || x.is_empty() {
        return x.to_vec();
    }
    let k = ((from as f32 / to as f32).round() as usize).max(1);
    let smoothed: Vec<f32> = if k > 1 {
        let mut acc = 0f32;
        let mut out = Vec::with_capacity(x.len());
        for i in 0..x.len() {
            acc += x[i];
            if i >= k {
                acc -= x[i - k];
            }
            out.push(acc / k.min(i + 1) as f32);
        }
        out
    } else {
        x.to_vec()
    };
    let ratio = from as f64 / to as f64;
    let n = (x.len() as f64 / ratio) as usize;
    (0..n)
        .map(|i| {
            let p = i as f64 * ratio;
            let i0 = p as usize;
            let i1 = (i0 + 1).min(smoothed.len() - 1);
            let f = (p - i0 as f64) as f32;
            smoothed[i0] * (1.0 - f) + smoothed[i1] * f
        })
        .collect()
}

/// Energy-based, with a threshold that adapts to the noise floor.
pub fn speech_regions(x: &[f32]) -> Vec<(f64, f64)> {
    const FRAME: usize = (SR as usize) * 30 / 1000;
    let db: Vec<f32> = x
        .chunks(FRAME)
        .map(|f| {
            let rms = (f.iter().map(|s| s * s).sum::<f32>() / f.len() as f32).sqrt();
            20.0 * rms.max(1e-6).log10()
        })
        .collect();
    if db.is_empty() {
        return vec![];
    }
    let mut sorted = db.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let floor = sorted[sorted.len() / 10]; // 10th percentile ~ noise floor
    let threshold = (floor + 12.0).max(-50.0);

    let fdur = FRAME as f64 / SR as f64;
    let mut regions: Vec<(f64, f64)> = Vec::new();
    for (i, &d) in db.iter().enumerate() {
        if d < threshold {
            continue;
        }
        let (s, e) = (i as f64 * fdur, (i + 1) as f64 * fdur);
        match regions.last_mut() {
            Some(last) if s - last.1 < SPLIT_SILENCE => last.1 = e,
            _ => regions.push((s, e)),
        }
    }
    regions.retain(|(s, e)| e - s >= MIN_REGION);
    regions
}

pub fn make_chunks(path: &Path) -> Result<Vec<AudioChunk>, String> {
    let audio = decode_mono_16k(path)?;
    let total = audio.len() as f64 / SR as f64;
    let mut groups: Vec<(f64, f64)> = Vec::new();
    for (s, e) in speech_regions(&audio) {
        // Long region without a pause: hard cut.
        let mut s = s;
        while e - s > MAX_CHUNK {
            groups.push((s, s + MAX_CHUNK));
            s += MAX_CHUNK;
        }
        match groups.last_mut() {
            Some(g) if e - g.0 <= MAX_CHUNK && s - g.1 < 1.5 => g.1 = e,
            _ => groups.push((s, e)),
        }
    }
    groups
        .into_iter()
        .map(|(s, e)| {
            let (s, e) = ((s - PAD).max(0.0), (e + PAD).min(total));
            let slice = &audio[(s * SR as f64) as usize..((e * SR as f64) as usize).min(audio.len())];
            Ok(AudioChunk { start: s, end: e, wav: wav_bytes(slice)? })
        })
        .collect()
}

fn wav_bytes(samples: &[f32]) -> Result<Vec<u8>, String> {
    let spec = hound::WavSpec { channels: 1, sample_rate: SR, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut cur = std::io::Cursor::new(Vec::with_capacity(samples.len() * 2 + 44));
    {
        let mut w = hound::WavWriter::new(&mut cur, spec).map_err(|e| e.to_string())?;
        for &s in samples {
            w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).map_err(|e| e.to_string())?;
        }
        w.finalize().map_err(|e| e.to_string())?;
    }
    Ok(cur.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_speech_between_silences() {
        // 1 s silence, 2 s voice (sine), 2 s silence, 1 s voice.
        let mut x = vec![0.0005f32; SR as usize];
        x.extend((0..2 * SR).map(|i| 0.3 * (i as f32 * 0.05).sin()));
        x.extend(vec![0.0005f32; 2 * SR as usize]);
        x.extend((0..SR).map(|i| 0.3 * (i as f32 * 0.05).sin()));
        let r = speech_regions(&x);
        assert_eq!(r.len(), 2, "{r:?}");
        assert!((r[0].0 - 1.0).abs() < 0.05 && (r[0].1 - 3.0).abs() < 0.05);
        assert!((r[1].0 - 5.0).abs() < 0.05);
    }

    #[test]
    fn resample_length() {
        let x = vec![0.0f32; 48_000];
        assert_eq!(resample(&x, 48_000, 16_000).len(), 16_000);
    }

    #[test]
    fn chunks_real_mp3_from_finalize() {
        use crate::session::{SessionMeta, Status, TrackMeta};
        let dir = std::env::temp_dir().join(format!("cs-chunks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(dir.join("app1.wav"), spec).unwrap();
        // 2 s silence, 3 s voice, 3 s silence, 2 s voice
        for (secs, voice) in [(2, false), (3, true), (3, false), (2, true)] {
            for i in 0..secs * 48_000 {
                let v = if voice { 0.3 * (i as f32 * 0.03).sin() } else { 0.0 };
                w.write_sample((v * 32767.0) as i16).unwrap();
            }
        }
        w.finalize().unwrap();
        let meta = SessionMeta {
            id: "t".into(), title: "t".into(), created_at: String::new(), status: Status::Finalizing, duration_s: 0.0,
            tracks: vec![TrackMeta { id: "app1".into(), kind: "app".into(), label: "Appel".into(), exe: None, wav: "app1.wav".into(), mp3: None, error: None, issues: Vec::new() }],
            mix: None, transcript: None, error: None, dir: String::new(), interrupted: false,
        };
        crate::finalize::finalize(&dir, meta, 128, false, |_| {}).unwrap();
        let chunks = make_chunks(&dir.join("app1.mp3")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(chunks.len(), 2, "{:?}", chunks.iter().map(|c| (c.start, c.end)).collect::<Vec<_>>());
        assert!((chunks[0].start - 1.8).abs() < 0.15, "{}", chunks[0].start);
        assert!((chunks[1].start - 7.8).abs() < 0.15, "{}", chunks[1].start);
        assert!(chunks[0].wav.len() > 44);
    }
}
