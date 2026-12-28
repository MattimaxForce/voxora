use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use serde::Serialize;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub const TARGET_SAMPLE_RATE: u32 = 16_000;

#[derive(Debug, Clone, Serialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone)]
pub enum AudioChunk {
    Pcm16 { samples: Vec<i16>, rms: f32 },
}

pub fn list_input_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.name().ok());
    let mut out = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                let lower = name.to_ascii_lowercase();
                // Filter out noisy non-mic virtual ALSA plugins while keeping USB, headset,
                // jack, Bluetooth, pipewire, pulse, and default devices!
                let is_junk = lower.starts_with("dmix")
                    || lower.starts_with("dsnoop")
                    || lower.starts_with("surround")
                    || lower.starts_with("iec958")
                    || lower.starts_with("spdif")
                    || lower.starts_with("hdmi")
                    || lower.starts_with("oss")
                    || lower == "null";
                if is_junk {
                    continue;
                }
                let is_default = default_name.as_deref() == Some(name.as_str());
                out.push(AudioDeviceInfo { name, is_default });
            }
        }
    }
    // Sort default first, then pipewire/pulse, then USB/hardware devices
    out.sort_by_key(|d| {
        let lower = d.name.to_ascii_lowercase();
        let rank = if d.is_default {
            0
        } else if lower == "default" || lower == "pipewire" || lower == "pulse" {
            1
        } else if lower.contains("usb") || lower.contains("headset") || lower.contains("mic") {
            2
        } else {
            3
        };
        (rank, d.name.clone())
    });
    out
}

pub fn has_input_device() -> bool {
    let host = cpal::default_host();
    host.default_input_device().is_some()
        || host
            .input_devices()
            .map(|mut it| it.next().is_some())
            .unwrap_or(false)
}

/// Convert interleaved multi-channel f32 samples into mono 16kHz i16 PCM + RMS level (0..=1).
pub fn convert_to_mono_16k_i16(
    input: &[f32],
    channels: usize,
    src_rate: u32,
) -> (Vec<i16>, f32) {
    if input.is_empty() || channels == 0 {
        return (Vec::new(), 0.0);
    }

    // Downmix to mono
    let frame_count = input.len() / channels;
    let mut mono = Vec::with_capacity(frame_count);
    let mut energy = 0.0f64;
    for f in 0..frame_count {
        let mut sum = 0.0f32;
        for c in 0..channels {
            sum += input[f * channels + c];
        }
        let s = (sum / channels as f32).clamp(-1.0, 1.0);
        energy += (s as f64) * (s as f64);
        mono.push(s);
    }
    let rms = ((energy / frame_count.max(1) as f64).sqrt() as f32 * 4.0).clamp(0.0, 1.0);

    // Resample linearly if needed
    let resampled = if src_rate == TARGET_SAMPLE_RATE || src_rate == 0 {
        mono
    } else {
        let ratio = src_rate as f64 / TARGET_SAMPLE_RATE as f64;
        let out_len = ((mono.len() as f64) / ratio).max(1.0) as usize;
        let mut out = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let pos = i as f64 * ratio;
            let idx = pos as usize;
            let frac = (pos - idx as f64) as f32;
            let a = mono.get(idx).copied().unwrap_or(0.0);
            let b = mono.get(idx + 1).copied().unwrap_or(a);
            out.push((a + (b - a) * frac).clamp(-1.0, 1.0));
        }
        out
    };

    let pcm: Vec<i16> = resampled
        .into_iter()
        .map(|s| (s * i16::MAX as f32).clamp(i16::MIN as f32, i16::MAX as f32) as i16)
        .collect();
    (pcm, rms)
}

pub struct CaptureHandle {
    _stream: Stream,
}

pub fn start_capture(preferred_device: &str, tx: Sender<AudioChunk>) -> Result<CaptureHandle> {
    let host = cpal::default_host();
    let device = if !preferred_device.is_empty() {
        host.input_devices()
            .ok()
            .and_then(|mut ds| ds.find(|d| d.name().ok().as_deref() == Some(preferred_device)))
            .or_else(|| host.default_input_device())
    } else {
        host.default_input_device()
    }
    .ok_or_else(|| anyhow!("no_mic"))?;

    let default_cfg = device
        .default_input_config()
        .map_err(|e| anyhow!("mic_busy: {}", e))?;

    let channels = default_cfg.channels() as usize;
    let src_rate = default_cfg.sample_rate().0;
    let stream_cfg: StreamConfig = default_cfg.clone().into();
    let tx = Arc::new(Mutex::new(tx));

    let err_fn = |err| {
        eprintln!("[voxora-audio] stream error: {}", err);
    };

    let stream = match default_cfg.sample_format() {
        SampleFormat::F32 => {
            let tx = tx.clone();
            device.build_input_stream(
                &stream_cfg,
                move |data: &[f32], _| {
                    let (samples, rms) = convert_to_mono_16k_i16(data, channels, src_rate);
                    if !samples.is_empty() {
                        if let Ok(sender) = tx.lock() {
                            let _ = sender.send(AudioChunk::Pcm16 { samples, rms });
                        }
                    }
                },
                err_fn,
                None,
            )?
        }
        SampleFormat::I16 => {
            let tx = tx.clone();
            device.build_input_stream(
                &stream_cfg,
                move |data: &[i16], _| {
                    let floats: Vec<f32> =
                        data.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
                    let (samples, rms) = convert_to_mono_16k_i16(&floats, channels, src_rate);
                    if !samples.is_empty() {
                        if let Ok(sender) = tx.lock() {
                            let _ = sender.send(AudioChunk::Pcm16 { samples, rms });
                        }
                    }
                },
                err_fn,
                None,
            )?
        }
        SampleFormat::U16 => {
            let tx = tx.clone();
            device.build_input_stream(
                &stream_cfg,
                move |data: &[u16], _| {
                    let floats: Vec<f32> = data
                        .iter()
                        .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                        .collect();
                    let (samples, rms) = convert_to_mono_16k_i16(&floats, channels, src_rate);
                    if !samples.is_empty() {
                        if let Ok(sender) = tx.lock() {
                            let _ = sender.send(AudioChunk::Pcm16 { samples, rms });
                        }
                    }
                },
                err_fn,
                None,
            )?
        }
        other => return Err(anyhow!("unsupported sample format: {:?}", other)),
    };

    stream.play().map_err(|e| anyhow!("mic_busy: {}", e))?;
    Ok(CaptureHandle { _stream: stream })
}

/// Synthesize a soft, brief (~75 ms) ascending two-tone WAV chime in memory.
pub fn build_listening_chime_wav() -> Vec<u8> {
    let sample_rate: u32 = 22_050;
    let total_samples: usize = (sample_rate as f32 * 0.085) as usize;
    let mut pcm = Vec::with_capacity(total_samples);

    for i in 0..total_samples {
        let t = i as f32 / sample_rate as f32;
        let freq = if t < 0.04 { 587.33 } else { 880.0 }; // D5 -> A5 subtle chime
        let local_t = if t < 0.04 { t } else { t - 0.04 };
        let env = (local_t / 0.005).min(1.0) * (-local_t * 38.0).exp();
        let val = (2.0 * std::f32::consts::PI * freq * t).sin() * env * 0.22;
        pcm.push((val * i16::MAX as f32).clamp(i16::MIN as f32, i16::MAX as f32) as i16);
    }

    let data_bytes = (pcm.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in pcm {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Play the brief listening confirmation chime asynchronously (no blocking).
pub fn play_listening_chime() {
    std::thread::spawn(|| {
        let wav = build_listening_chime_wav();
        let path = std::env::temp_dir().join("voxora-listen-chime.wav");
        if std::fs::write(&path, &wav).is_err() {
            return;
        }
        let path_str = path.to_string_lossy().to_string();
        for player in ["pw-play", "paplay", "aplay"] {
            let ok = std::process::Command::new(player)
                .arg(&path_str)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chime_wav_has_valid_header() {
        let wav = build_listening_chime_wav();
        assert!(wav.len() > 44);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
    }

    #[test]
    fn resample_48k_stereo_to_16k_mono() {
        let input: Vec<f32> = (0..960)
            .flat_map(|i| {
                let s = (i as f32 / 960.0).sin() * 0.5;
                [s, s]
            })
            .collect();
        let (pcm, rms) = convert_to_mono_16k_i16(&input, 2, 48_000);
        assert_eq!(pcm.len(), 320);
        assert!(rms > 0.1 && rms <= 1.0);
    }

    #[test]
    fn silence_has_zero_rms() {
        let input = vec![0.0f32; 320];
        let (pcm, rms) = convert_to_mono_16k_i16(&input, 1, 16_000);
        assert_eq!(pcm.len(), 320);
        assert_eq!(rms, 0.0);
    }
}
