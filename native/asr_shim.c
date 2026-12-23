/* Minimal C ABI shim around sherpa-onnx's streaming (online) recognizer.
 *
 * Blood owns the listening state and skill/planner routing; this shim only
 * hides the large OnlineRecognizerConfig layout and result lifetime rules.
 */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "c-api.h"

typedef struct ov_asr {
  const SherpaOnnxOnlineRecognizer *recognizer;
  const SherpaOnnxOnlineStream *stream;
} ov_asr;

static void copy_out(char *out, size_t cap, const char *text) {
  if (out == NULL || cap == 0) return;
  if (text == NULL) text = "";
  size_t n = strlen(text);
  if (n >= cap) n = cap - 1;
  memcpy(out, text, n);
  out[n] = '\0';
}

void *ov_asr_create(const char *encoder, const char *decoder,
                    const char *joiner, const char *tokens) {
  if (encoder == NULL || decoder == NULL || joiner == NULL || tokens == NULL) {
    return NULL;
  }
  SherpaOnnxOnlineRecognizerConfig config;
  memset(&config, 0, sizeof(config));
  config.feat_config.sample_rate = 16000;
  config.feat_config.feature_dim = 80;
  config.model_config.transducer.encoder = encoder;
  config.model_config.transducer.decoder = decoder;
  config.model_config.transducer.joiner = joiner;
  config.model_config.tokens = tokens;
  config.model_config.num_threads = 1;
  config.model_config.provider = "cpu";
  config.decoding_method = "greedy_search";
  config.max_active_paths = 4;
  config.enable_endpoint = 1;
  config.rule1_min_trailing_silence = 2.4f;
  config.rule2_min_trailing_silence = 1.2f;
  config.rule3_min_utterance_length = 20.0f;

  const SherpaOnnxOnlineRecognizer *recognizer =
      SherpaOnnxCreateOnlineRecognizer(&config);
  if (recognizer == NULL) return NULL;
  const SherpaOnnxOnlineStream *stream =
      SherpaOnnxCreateOnlineStream(recognizer);
  if (stream == NULL) {
    SherpaOnnxDestroyOnlineRecognizer(recognizer);
    return NULL;
  }
  ov_asr *asr = (ov_asr *)calloc(1, sizeof(ov_asr));
  if (asr == NULL) {
    SherpaOnnxDestroyOnlineStream(stream);
    SherpaOnnxDestroyOnlineRecognizer(recognizer);
    return NULL;
  }
  asr->recognizer = recognizer;
  asr->stream = stream;
  return asr;
}

int32_t ov_asr_accept(void *handle, int32_t sample_rate,
                      const float *samples, size_t count,
                      char *out, size_t out_cap) {
  ov_asr *asr = (ov_asr *)handle;
  if (out != NULL && out_cap > 0) out[0] = '\0';
  if (asr == NULL || asr->recognizer == NULL || asr->stream == NULL) return 0;
  if (samples != NULL && count > 0) {
    SherpaOnnxOnlineStreamAcceptWaveform(asr->stream, sample_rate, samples,
                                         (int32_t)count);
  }
  while (SherpaOnnxIsOnlineStreamReady(asr->recognizer, asr->stream)) {
    SherpaOnnxDecodeOnlineStream(asr->recognizer, asr->stream);
  }
  const SherpaOnnxOnlineRecognizerResult *result =
      SherpaOnnxGetOnlineStreamResult(asr->recognizer, asr->stream);
  if (result != NULL) {
    copy_out(out, out_cap, result->text);
    SherpaOnnxDestroyOnlineRecognizerResult(result);
  }
  return SherpaOnnxOnlineStreamIsEndpoint(asr->recognizer, asr->stream) ? 1 : 0;
}

void ov_asr_reset(void *handle) {
  ov_asr *asr = (ov_asr *)handle;
  if (asr == NULL || asr->recognizer == NULL || asr->stream == NULL) return;
  SherpaOnnxOnlineStreamReset(asr->recognizer, asr->stream);
}

void ov_asr_free(void *handle) {
  ov_asr *asr = (ov_asr *)handle;
  if (asr == NULL) return;
  if (asr->stream != NULL) SherpaOnnxDestroyOnlineStream(asr->stream);
  if (asr->recognizer != NULL) {
    SherpaOnnxDestroyOnlineRecognizer(asr->recognizer);
  }
  free(asr);
}

/* Minimal WAV reader wrapper used by --wav and `kestrel transcribe`. */
typedef struct ov_wave {
  const SherpaOnnxWave *wave;
  int32_t rate;
  int32_t count;
} ov_wave;

void *ov_wave_read(const char *path) {
  if (path == NULL) return NULL;
  const SherpaOnnxWave *wave = SherpaOnnxReadWave(path);
  if (wave == NULL) return NULL;
  ov_wave *out = (ov_wave *)calloc(1, sizeof(ov_wave));
  if (out == NULL) {
    SherpaOnnxFreeWave(wave);
    return NULL;
  }
  out->wave = wave;
  out->rate = wave->sample_rate;
  out->count = wave->num_samples;
  return out;
}

int32_t ov_wave_rate(void *handle) {
  ov_wave *wave = (ov_wave *)handle;
  return wave == NULL ? 0 : wave->rate;
}

int32_t ov_wave_len(void *handle) {
  ov_wave *wave = (ov_wave *)handle;
  return wave == NULL ? 0 : wave->count;
}

int32_t ov_wave_copy(void *handle, int32_t offset, float *out, size_t max) {
  ov_wave *wave = (ov_wave *)handle;
  if (wave == NULL || wave->wave == NULL || out == NULL || max == 0) return 0;
  if (offset < 0 || offset >= wave->count) return 0;
  int32_t available = wave->count - offset;
  int32_t n = available < (int32_t)max ? available : (int32_t)max;
  if (n <= 0) return 0;
  memcpy(out, wave->wave->samples + offset, (size_t)n * sizeof(float));
  return n;
}

void ov_wave_free(void *handle) {
  ov_wave *wave = (ov_wave *)handle;
  if (wave == NULL) return;
  if (wave->wave != NULL) SherpaOnnxFreeWave(wave->wave);
  free(wave);
}
