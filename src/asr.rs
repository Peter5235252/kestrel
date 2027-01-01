/// Streaming speech recognition via direct FFI to sherpa-onnx 2.0.4.
use crate::bpe::ensure_bpe_vocab;
use crate::wav::Wave;
use std::ffi::{CStr, CString};
use std::fs;
use std::os::raw::{c_char, c_void};

pub const ASR_ENCODER_FILE: &str = "encoder.int8.onnx";
pub const ASR_DECODER_FILE: &str = "decoder.onnx";
pub const ASR_JOINER_FILE: &str = "joiner.int8.onnx";
pub const ASR_TOKENS_FILE: &str = "tokens.txt";
pub const AUDIO_CHUNK: u64 = 1600;

#[derive(Clone, Debug)]
pub struct AsrUpdate {
    pub text: String,
    pub endpoint: bool,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct OnlineTransducerConfig {
    encoder: *const c_char,
    decoder: *const c_char,
    joiner: *const c_char,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct OnlineParaformerConfig {
    encoder: *const c_char,
    decoder: *const c_char,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct OnlineSingleModelConfig {
    model: *const c_char,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct KaldiModelConfig {
    model_dir: *const c_char,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct OnlineModelConfig {
    transducer: OnlineTransducerConfig,
    paraformer: OnlineParaformerConfig,
    zipformer2_ctc: OnlineSingleModelConfig,
    tokens: *const c_char,
    num_threads: i32,
    provider: *const c_char,
    debug: i32,
    model_type: *const c_char,
    modeling_unit: *const c_char,
    bpe_vocab: *const c_char,
    tokens_buf: *const c_char,
    tokens_buf_size: i32,
    nemo_ctc: OnlineSingleModelConfig,
    t_one_ctc: OnlineSingleModelConfig,
    kaldi: KaldiModelConfig,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct FeatureConfig {
    sample_rate: i32,
    feature_dim: i32,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct OnlineCtcFstDecoderConfig {
    graph: *const c_char,
    max_active: i32,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct HomophoneReplacerConfig {
    dict_dir: *const c_char,
    lexicon: *const c_char,
    rule_fsts: *const c_char,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct OnlineRecognizerConfig {
    feat_config: FeatureConfig,
    model_config: OnlineModelConfig,
    decoding_method: *const c_char,
    max_active_paths: i32,
    enable_endpoint: i32,
    rule1_min_trailing_silence: f32,
    rule2_min_trailing_silence: f32,
    rule3_min_utterance_length: f32,
    hotwords_file: *const c_char,
    hotwords_score: f32,
    ctc_fst_decoder_config: OnlineCtcFstDecoderConfig,
    rule_fsts: *const c_char,
    rule_fars: *const c_char,
    blank_penalty: f32,
    hotwords_buf: *const c_char,
    hotwords_buf_size: i32,
    hr: HomophoneReplacerConfig,
}

extern "C" {
    fn SherpaOnnxCreateOnlineRecognizer(
        config: *const OnlineRecognizerConfig,
    ) -> *const c_void;
    fn SherpaOnnxDestroyOnlineRecognizer(recognizer: *const c_void);
    fn SherpaOnnxCreateOnlineStream(recognizer: *const c_void) -> *const c_void;
    fn SherpaOnnxDestroyOnlineStream(stream: *const c_void);
    fn SherpaOnnxOnlineStreamAcceptWaveform(
        stream: *const c_void,
        sample_rate: i32,
        samples: *const f32,
        n: i32,
    );
    fn SherpaOnnxIsOnlineStreamReady(
        recognizer: *const c_void,
        stream: *const c_void,
    ) -> i32;
    fn SherpaOnnxDecodeOnlineStream(recognizer: *const c_void, stream: *const c_void);
    fn SherpaOnnxGetOnlineStreamResultAsJson(
        recognizer: *const c_void,
        stream: *const c_void,
    ) -> *const c_char;
    fn SherpaOnnxDestroyOnlineStreamResultJson(json: *const c_char);
    fn SherpaOnnxOnlineStreamIsEndpoint(
        recognizer: *const c_void,
        stream: *const c_void,
    ) -> i32;
    fn SherpaOnnxOnlineStreamReset(recognizer: *const c_void, stream: *const c_void);
}

fn empty_single() -> OnlineSingleModelConfig {
    OnlineSingleModelConfig {
        model: std::ptr::null(),
    }
}

#[allow(clippy::too_many_arguments)]
fn make_recognizer_config(
    encoder: *const c_char,
    decoder: *const c_char,
    joiner: *const c_char,
    tokens: *const c_char,
    provider: *const c_char,
    decoding_method: *const c_char,
    modeling_unit: *const c_char,
    bpe_vocab: *const c_char,
    hotwords: *const c_char,
    hotwords_len: i32,
) -> OnlineRecognizerConfig {
    let null = std::ptr::null();
    OnlineRecognizerConfig {
        feat_config: FeatureConfig {
            sample_rate: 16000,
            feature_dim: 80,
        },
        model_config: OnlineModelConfig {
            transducer: OnlineTransducerConfig {
                encoder,
                decoder,
                joiner,
            },
            paraformer: OnlineParaformerConfig {
                encoder: null,
                decoder: null,
            },
            zipformer2_ctc: empty_single(),
            tokens,
            num_threads: 1,
            provider,
            debug: 0,
            model_type: null,
            modeling_unit,
            bpe_vocab,
            tokens_buf: null,
            tokens_buf_size: 0,
            nemo_ctc: empty_single(),
            t_one_ctc: empty_single(),
            kaldi: KaldiModelConfig { model_dir: null },
        },
        decoding_method,
        max_active_paths: 4,
        enable_endpoint: 1,
        rule1_min_trailing_silence: 2.4,
        rule2_min_trailing_silence: 1.2,
        rule3_min_utterance_length: 20.0,
        hotwords_file: null,
        hotwords_score: 2.0,
        ctc_fst_decoder_config: OnlineCtcFstDecoderConfig {
            graph: null,
            max_active: 0,
        },
        rule_fsts: null,
        rule_fars: null,
        blank_penalty: 0.0,
        hotwords_buf: hotwords,
        hotwords_buf_size: hotwords_len,
        hr: HomophoneReplacerConfig {
            dict_dir: null,
            lexicon: null,
            rule_fsts: null,
        },
    }
}

pub fn model_file(model_dir: &str, name: &str) -> Result<String, String> {
    let path = format!("{}/{}", model_dir.trim_end_matches('/'), name);
    let regular = fs::metadata(&path).map(|m| m.is_file()).unwrap_or(false);
    if !regular {
        return Err(format!(
            "missing ASR model file: {}\nRun install.sh to download the streaming ASR model.",
            path
        ));
    }
    Ok(path)
}

pub fn asr_model_available(model_dir: &str) -> bool {
    if model_dir.is_empty() {
        return false;
    }
    for name in [
        ASR_ENCODER_FILE,
        ASR_DECODER_FILE,
        ASR_JOINER_FILE,
        ASR_TOKENS_FILE,
    ] {
        let path = format!("{}/{}", model_dir.trim_end_matches('/'), name);
        let regular = fs::metadata(&path).map(|m| m.is_file()).unwrap_or(false);
        if !regular {
            return false;
        }
    }
    true
}

pub struct Asr {
    recognizer: *const c_void,
    stream: *const c_void,
}

fn parse_result_text(json: *const c_char) -> String {
    if json.is_null() {
        return String::new();
    }
    // SAFETY: sherpa-onnx returns a valid NUL-terminated string for this call.
    let text = unsafe { CStr::from_ptr(json) }.to_string_lossy().to_string();
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("text").and_then(|t| t.as_str()).map(|s| s.to_string()))
        .unwrap_or_default()
}

impl Asr {
    pub fn new(model_dir: &str, hotwords: &str) -> Result<Asr, String> {
        let encoder = model_file(model_dir, ASR_ENCODER_FILE)?;
        let decoder = model_file(model_dir, ASR_DECODER_FILE)?;
        let joiner = model_file(model_dir, ASR_JOINER_FILE)?;
        let tokens = model_file(model_dir, ASR_TOKENS_FILE)?;

        let bpe_path = if hotwords.trim().is_empty() {
            None
        } else {
            ensure_bpe_vocab(model_dir)
        };
        let biased = bpe_path.is_some();
        let bpe_text = bpe_path.unwrap_or_default();
        let hotword_text = if biased {
            hotwords.to_string()
        } else {
            String::new()
        };

        let c_encoder = CString::new(encoder).map_err(|_| "streaming ASR model path contains a NUL byte".to_string())?;
        let c_decoder = CString::new(decoder).map_err(|_| "streaming ASR model path contains a NUL byte".to_string())?;
        let c_joiner = CString::new(joiner).map_err(|_| "streaming ASR model path contains a NUL byte".to_string())?;
        let c_tokens = CString::new(tokens).map_err(|_| "streaming ASR model path contains a NUL byte".to_string())?;
        let c_provider = CString::new("cpu").unwrap();
        let decoding_method = if biased {
            "modified_beam_search"
        } else {
            "greedy_search"
        };
        let c_decoding = CString::new(decoding_method).unwrap();
        let unit_text = if biased { "bpe" } else { "" };
        let c_unit = CString::new(unit_text).unwrap();
        let c_bpe = CString::new(bpe_text).map_err(|_| "streaming ASR model path contains a NUL byte".to_string())?;
        let c_hotwords = CString::new(hotword_text.clone()).map_err(|_| "hotwords contain a NUL byte".to_string())?;
        let hotwords_len = if biased {
            hotword_text.len() as i32
        } else {
            0
        };
        let config = make_recognizer_config(
            c_encoder.as_ptr(),
            c_decoder.as_ptr(),
            c_joiner.as_ptr(),
            c_tokens.as_ptr(),
            c_provider.as_ptr(),
            c_decoding.as_ptr(),
            c_unit.as_ptr(),
            c_bpe.as_ptr(),
            c_hotwords.as_ptr(),
            hotwords_len,
        );
        // SAFETY: all C strings live until the call returns; config is repr(C).
        let recognizer = unsafe { SherpaOnnxCreateOnlineRecognizer(&config) };
        if recognizer.is_null() {
            return Err(format!(
                "could not create the streaming ASR recognizer from {}",
                model_dir
            ));
        }
        // SAFETY: recognizer is valid. Stream takes a reference to it.
        let stream = unsafe { SherpaOnnxCreateOnlineStream(recognizer) };
        if stream.is_null() {
            // SAFETY: recognizer was created by us and is not used again.
            unsafe { SherpaOnnxDestroyOnlineRecognizer(recognizer) };
            return Err(format!("could not create an ASR stream from {}", model_dir));
        }
        Ok(Asr { recognizer, stream })
    }

    pub fn accept(&mut self, sample_rate: u32, samples: &[f32]) -> AsrUpdate {
        if !samples.is_empty() {
            // SAFETY: pointers come from the valid recognizer/stream pair.
            unsafe {
                SherpaOnnxOnlineStreamAcceptWaveform(
                    self.stream,
                    sample_rate as i32,
                    samples.as_ptr(),
                    samples.len() as i32,
                );
            }
        }
        loop {
            // SAFETY: valid recognizer/stream pointers.
            let ready = unsafe { SherpaOnnxIsOnlineStreamReady(self.recognizer, self.stream) };
            if ready == 0 {
                break;
            }
            // SAFETY: valid recognizer/stream pointers.
            unsafe { SherpaOnnxDecodeOnlineStream(self.recognizer, self.stream) };
        }
        // SAFETY: valid pointers; result string is freed below.
        let json = unsafe { SherpaOnnxGetOnlineStreamResultAsJson(self.recognizer, self.stream) };
        let text = if json.is_null() {
            String::new()
        } else {
            let value = parse_result_text(json);
            // SAFETY: json was returned by sherpa-onnx and is owned by us.
            unsafe { SherpaOnnxDestroyOnlineStreamResultJson(json) };
            value
        };
        // SAFETY: valid recruiter/stream pointers.
        let endpoint = unsafe { SherpaOnnxOnlineStreamIsEndpoint(self.recognizer, self.stream) } != 0;
        AsrUpdate { text, endpoint }
    }

    pub fn reset(&mut self) {
        // SAFETY: valid recognizer/stream pointers.
        unsafe { SherpaOnnxOnlineStreamReset(self.recognizer, self.stream) };
    }

    pub fn close(self) {
        drop(self);
    }
}

impl Drop for Asr {
    fn drop(&mut self) {
        // SAFETY: both pointers were created by sherpa-onnx and are valid.
        unsafe {
            SherpaOnnxDestroyOnlineStream(self.stream);
            SherpaOnnxDestroyOnlineRecognizer(self.recognizer);
        }
    }
}

/// Offline CLI test: transcribe a WAV file with the streaming model.
pub fn run_transcribe(model_dir: &str, wav_path: &str) -> Result<(), String> {
    if !asr_model_available(model_dir) {
        return Err(format!("streaming ASR model not found in {}", model_dir));
    }
    let wave = Wave::open(wav_path)?;
    if wave.sample_rate == 0 {
        return Err("WAV file has an invalid sample rate".to_string());
    }
    let mut asr = Asr::new(model_dir, "")?;
    let mut chunk = vec![0.0f32; AUDIO_CHUNK as usize];
    let mut offset = 0usize;
    let mut last_text = String::new();
    while offset < wave.samples.len() {
        let remaining = wave.samples.len() - offset;
        let want = remaining.min(AUDIO_CHUNK as usize);
        chunk[..want].copy_from_slice(&wave.samples[offset..offset + want]);
        let update = asr.accept(wave.sample_rate, &chunk[..want]);
        if !update.text.is_empty() {
            last_text = update.text.clone();
        }
        if update.endpoint {
            if !last_text.is_empty() {
                println!("{}", last_text);
                last_text.clear();
            }
            asr.reset();
        }
        offset += want;
    }
    let silence = vec![0.0f32; AUDIO_CHUNK as usize];
    let mut flush = 0;
    while flush < 20 && !last_text.is_empty() && wave.sample_rate > 0 {
        let update = asr.accept(wave.sample_rate, &silence);
        if !update.text.is_empty() {
            last_text = update.text.clone();
        }
        if update.endpoint {
            break;
        }
        flush += 1;
    }
    if !last_text.is_empty() {
        println!("{}", last_text);
    }
    asr.close();
    Ok(())
}
