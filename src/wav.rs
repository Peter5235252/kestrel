/// Pure-Rust WAV reader and offline ASR wake/skill test mode.
use crate::asr::{self, Asr, AsrUpdate, AUDIO_CHUNK};
use crate::config::Config;
use crate::launcher::home_dir;
use crate::skills::{
    find_leading_skill, load_skills, wake_hotword_text, wake_remainder_any, Skill,
};
use crate::util;
use std::fs;

pub struct Wave {
    pub sample_rate: u32,
    pub length: u32,
    pub samples: Vec<f32>,
}

fn ascii_at(bytes: &[u8], pos: usize, tag: &[u8]) -> bool {
    if pos + tag.len() > bytes.len() {
        return false;
    }
    &bytes[pos..pos + tag.len()] == tag
}

impl Wave {
    pub fn open(path: &str) -> Result<Wave, String> {
        let metadata = fs::metadata(path).map_err(|_| format!("could not read WAV file: {}", path))?;
        if metadata.len() > 64 * 1024 * 1024 {
            return Err(format!("could not read WAV file: {}", path));
        }
        let bytes = fs::read(path).map_err(|_| format!("could not read WAV file: {}", path))?;
        if bytes.len() < 12 || !ascii_at(&bytes, 0, b"RIFF") || !ascii_at(&bytes, 8, b"WAVE") {
            return Err(format!("not a RIFF/WAVE file: {}", path));
        }
        let mut format_tag: u16 = 0;
        let mut channels: u16 = 0;
        let mut sample_rate: u32 = 0;
        let mut bits: u16 = 0;
        let mut data_offset: usize = 0;
        let mut data_size: usize = 0;
        let mut pos = 12usize;
        while pos + 8 <= bytes.len() {
            let chunk_size = u32::from_le_bytes([
                bytes[pos + 4],
                bytes[pos + 5],
                bytes[pos + 6],
                bytes[pos + 7],
            ]) as usize;
            let data_start = pos + 8;
            if ascii_at(&bytes, pos, b"fmt ") && data_start + 16 <= bytes.len() {
                format_tag = u16::from_le_bytes([bytes[data_start], bytes[data_start + 1]]);
                channels = u16::from_le_bytes([bytes[data_start + 2], bytes[data_start + 3]]);
                sample_rate = u32::from_le_bytes([
                    bytes[data_start + 4],
                    bytes[data_start + 5],
                    bytes[data_start + 6],
                    bytes[data_start + 7],
                ]);
                bits = u16::from_le_bytes([bytes[data_start + 14], bytes[data_start + 15]]);
            } else if ascii_at(&bytes, pos, b"data") {
                data_offset = data_start;
                let available = bytes.len().saturating_sub(data_start);
                data_size = chunk_size.min(available);
                break;
            }
            let padded = chunk_size + (chunk_size & 1);
            let next = data_start.saturating_add(padded);
            if next <= pos {
                break;
            }
            pos = next;
        }
        if data_offset == 0 && data_size == 0 {
            return Err(format!("WAV file has no data chunk: {}", path));
        }
        if format_tag != 1 {
            return Err(format!("unsupported WAV format (expected PCM): {}", path));
        }
        if channels != 1 {
            return Err(format!("unsupported WAV channel count (expected mono): {}", path));
        }
        if bits != 16 {
            return Err(format!("unsupported WAV bit depth (expected 16-bit PCM): {}", path));
        }
        if sample_rate == 0 {
            return Err("WAV file has an invalid sample rate".to_string());
        }
        let count = data_size / 2;
        let mut samples = Vec::with_capacity(count);
        for i in 0..count {
            let off = data_offset + i * 2;
            let raw = u16::from_le_bytes([bytes[off], bytes[off + 1]]);
            let value = if raw >= 32768 {
                (raw as f32 - 65536.0) / 32768.0
            } else {
                raw as f32 / 32768.0
            };
            samples.push(value);
        }
        Ok(Wave {
            sample_rate,
            length: count as u32,
            samples,
        })
    }
}

fn print_line(line: &str) {
    println!("{}", line);
}

pub fn run_wav(cfg: &Config) -> Result<(), String> {
    let wave = Wave::open(&cfg.wav)?;
    if !asr::asr_model_available(&cfg.asr_model_dir) {
        return Err(format!("streaming ASR model not found in {}", cfg.asr_model_dir));
    }
    let skills = load_skills(&cfg.config_path)?;
    let hotwords = wake_hotword_text(&cfg.wake_phrase, &cfg.wake_aliases);
    let mut asr = Asr::new(&cfg.asr_model_dir, &hotwords)?;
    let result = run_wav_loop(cfg, wave, &mut asr, &skills);
    asr.close();
    result
}

fn run_wav_loop(
    cfg: &Config,
    wave: Wave,
    asr: &mut Asr,
    skills: &[Skill],
) -> Result<(), String> {
    let sample_rate = wave.sample_rate;
    let padding = sample_rate as usize * 2;
    let total = wave.samples.len() + padding;
    let mut chunk_buf = vec![0.0f32; AUDIO_CHUNK as usize];
    let mut elapsed_ns: u64 = 0;
    let mut listening_until_ns: u64 = 0;
    let mut listening = false;
    let mut transcript = String::new();
    let mut offset = 0usize;
    while offset < total {
        let end = (offset + AUDIO_CHUNK as usize).min(total);
        let count = end - offset;
        let copied = if offset < wave.samples.len() {
            let remaining = wave.samples.len() - offset;
            let want = count.min(remaining);
            chunk_buf[..want].copy_from_slice(&wave.samples[offset..offset + want]);
            want
        } else {
            0
        };
        for slot in chunk_buf.iter_mut().take(count).skip(copied) {
            *slot = 0.0;
        }
        let samples = &chunk_buf[..count];
        let update: AsrUpdate = asr.accept(sample_rate, samples);
        let changed = !update.text.is_empty() && update.text != transcript;
        if !update.text.is_empty() {
            transcript = update.text.clone();
        }

        if listening {
            if changed {
                listening_until_ns = elapsed_ns + crate::LISTEN_WINDOW_NS;
            }
            let command = command_from_transcript(cfg, &transcript);
            if update.endpoint {
                if command.is_empty() {
                    print_line("wake only; still listening");
                    transcript.clear();
                    asr.reset();
                    listening_until_ns = elapsed_ns + crate::LISTEN_WINDOW_NS;
                } else {
                    if let Some(index) = find_leading_skill(skills, &command) {
                        print_line(&format!(
                            "detected: {} ({})",
                            skills[index].name, skills[index].phrase
                        ));
                    }
                    print_line(&format!("transcript: {}", command));
                    return Ok(());
                }
            }
        } else if let Some(remainder) =
            wake_remainder_any(&transcript, &cfg.wake_phrase, &cfg.wake_aliases)
        {
            print_line(&format!("detected: {} (listening)", cfg.wake_phrase));
            listening = true;
            listening_until_ns = elapsed_ns + crate::LISTEN_WINDOW_NS;
            let command = remainder.trim().to_string();
            if update.endpoint {
                if command.is_empty() {
                    transcript.clear();
                    asr.reset();
                } else {
                    if let Some(index) = find_leading_skill(skills, &command) {
                        print_line(&format!(
                            "detected: {} ({})",
                            skills[index].name, skills[index].phrase
                        ));
                    }
                    print_line(&format!("transcript: {}", command));
                    return Ok(());
                }
            }
        } else if update.endpoint {
            transcript.clear();
            asr.reset();
        }

        elapsed_ns += (count as u64 * 1_000_000_000u64) / sample_rate as u64;
        if listening && elapsed_ns >= listening_until_ns {
            let command = command_from_transcript(cfg, &transcript);
            if !command.is_empty() {
                if let Some(index) = find_leading_skill(skills, &command) {
                    print_line(&format!(
                        "detected: {} ({})",
                        skills[index].name, skills[index].phrase
                    ));
                }
                print_line(&format!("transcript: {}", command));
            } else {
                print_line("no command detected");
            }
            return Ok(());
        }
        offset = end;
    }
    if !listening {
        print_line("no trigger phrase detected");
    } else {
        print_line("no skill detected");
    }
    Ok(())
}

fn command_from_transcript(cfg: &Config, transcript: &str) -> String {
    match wake_remainder_any(transcript, &cfg.wake_phrase, &cfg.wake_aliases) {
        Some(remainder) => remainder,
        None => transcript.trim().to_string(),
    }
}

#[allow(dead_code)]
fn _unused(_: &str) {
    let _ = home_dir();
    let _ = util::home_dir();
}
