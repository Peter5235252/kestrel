/// Microphone capture implemented with cpal (safe Rust audio I/O).
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig, SupportedStreamConfig};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

pub const CAPTURE_SAMPLE_RATE: u32 = 16000;
const RING_CAP: usize = 32768;

pub struct Capture {
    _stream: cpal::Stream,
    buffer: Arc<Mutex<VecDeque<f32>>>,
    pub sample_rate: u32,
    pub device_name: String,
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

pub fn list_devices() -> Result<Vec<String>, String> {
    let host = cpal::default_host();
    let devices = host
        .input_devices()
        .map_err(|e| format!("could not initialize audio: {}", e))?;
    let mut names = Vec::new();
    for device in devices {
        names.push(device.to_string());
    }
    Ok(names)
}

fn push_samples<T>(data: &[T], channels: usize, buffer: &Arc<Mutex<VecDeque<f32>>>)
where
    T: SizedSample + Sample,
    f32: FromSample<T>,
{
    let channels = channels.max(1);
    let mut guard = match buffer.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    for frame in data.chunks(channels) {
        if guard.len() >= RING_CAP {
            break;
        }
        let sample: f32 = f32::from_sample(frame[0]);
        guard.push_back(sample);
    }
}

fn build_stream_for_format(
    device: &cpal::Device,
    config: StreamConfig,
    format: SampleFormat,
    buffer: Arc<Mutex<VecDeque<f32>>>,
) -> Result<cpal::Stream, String> {
    let channels = config.channels as usize;
    let err_fn = |_err| {};
    let result = match format {
        SampleFormat::F32 => device.build_input_stream::<f32, _, _>(
            config,
            move |data: &[f32], _: &_| push_samples(data, channels, &buffer),
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream::<i16, _, _>(
            config,
            move |data: &[i16], _: &_| push_samples(data, channels, &buffer),
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream::<u16, _, _>(
            config,
            move |data: &[u16], _: &_| push_samples(data, channels, &buffer),
            err_fn,
            None,
        ),
        SampleFormat::I32 => device.build_input_stream::<i32, _, _>(
            config,
            move |data: &[i32], _: &_| push_samples(data, channels, &buffer),
            err_fn,
            None,
        ),
        SampleFormat::I8 => device.build_input_stream::<i8, _, _>(
            config,
            move |data: &[i8], _: &_| push_samples(data, channels, &buffer),
            err_fn,
            None,
        ),
        SampleFormat::U8 => device.build_input_stream::<u8, _, _>(
            config,
            move |data: &[u8], _: &_| push_samples(data, channels, &buffer),
            err_fn,
            None,
        ),
        SampleFormat::F64 => device.build_input_stream::<f64, _, _>(
            config,
            move |data: &[f64], _: &_| push_samples(data, channels, &buffer),
            err_fn,
            None,
        ),
        other => return Err(format!("could not open audio input: unsupported sample format {}", other)),
    };
    result.map_err(|e| format!("could not open audio input: {}", e))
}

fn choose_config(device: &cpal::Device) -> Result<SupportedStreamConfig, String> {
    // Prefer a 16 kHz mono configuration when the device offers one.
    if let Ok(ranges) = device.supported_input_configs() {
        let mut best: Option<SupportedStreamConfig> = None;
        for range in ranges {
            if range.min_sample_rate() <= CAPTURE_SAMPLE_RATE
                && CAPTURE_SAMPLE_RATE <= range.max_sample_rate()
            {
                if let Some(cfg) = range.try_with_sample_rate(CAPTURE_SAMPLE_RATE) {
                    let score = (if cfg.channels() == 1 { 4 } else { 0 })
                        + (if cfg.sample_format() == SampleFormat::F32 { 2 } else { 0 });
                    let best_score = best
                        .map(|b| {
                            (if b.channels() == 1 { 4 } else { 0 })
                                + (if b.sample_format() == SampleFormat::F32 { 2 } else { 0 })
                        })
                        .unwrap_or(-1);
                    if score > best_score {
                        best = Some(cfg);
                    }
                }
            }
        }
        if let Some(cfg) = best {
            return Ok(cfg);
        }
    }
    device
        .default_input_config()
        .map_err(|e| format!("could not open audio input: {}", e))
}

pub fn open_capture(device_query: Option<&str>) -> Result<Capture, String> {
    let host = cpal::default_host();
    let devices: Vec<cpal::Device> = host
        .input_devices()
        .map_err(|e| format!("could not initialize audio: {}", e))?
        .collect();

    let mut matches = 0usize;
    let mut chosen: Option<cpal::Device> = None;
    let mut chosen_name = String::new();
    if let Some(query) = device_query {
        for device in &devices {
            let name = device.to_string();
            if contains_ci(&name, query) {
                matches += 1;
                if matches == 1 {
                    chosen = Some(device.clone());
                    chosen_name = name;
                }
            }
        }
        if matches == 0 {
            return Err(format!(
                "no input device matches \"{}\"; use --list-devices to see the available names",
                query
            ));
        }
    } else if let Some(device) = host.default_input_device() {
        chosen_name = device.to_string();
        chosen = Some(device);
    } else if let Some(device) = devices.into_iter().next() {
        chosen_name = device.to_string();
        chosen = Some(device);
    }

    let device = chosen.ok_or_else(|| "could not open audio input: no input device".to_string())?;
    if chosen_name.is_empty() {
        chosen_name = "default input".to_string();
    }
    if let Some(query) = device_query {
        if matches > 1 {
            eprintln!(
                "note: more than one input device matches \"{}\"; using {}",
                query, chosen_name
            );
        }
    }

    let supported = choose_config(&device)?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.config();
    let sample_rate = config.sample_rate;
    let buffer = Arc::new(Mutex::new(VecDeque::with_capacity(RING_CAP)));
    let stream = build_stream_for_format(&device, config, format, buffer.clone())?;
    stream
        .play()
        .map_err(|e| format!("could not start audio input: {}", e))?;
    Ok(Capture {
        _stream: stream,
        buffer,
        sample_rate: if sample_rate == 0 {
            CAPTURE_SAMPLE_RATE
        } else {
            sample_rate
        },
        device_name: chosen_name,
    })
}

impl Capture {
    pub fn read(&mut self, out: &mut [f32]) -> usize {
        let mut guard = match self.buffer.lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        let n = out.len().min(guard.len());
        for slot in out.iter_mut().take(n) {
            *slot = guard.pop_front().unwrap_or(0.0);
        }
        n
    }

    pub fn drain(&mut self) {
        if let Ok(mut guard) = self.buffer.lock() {
            guard.clear();
        }
    }
}
