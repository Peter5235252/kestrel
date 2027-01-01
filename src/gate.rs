/// Adaptive RMS gate in front of the always-on wake-word spotter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateAction {
    Skip,
    Deactivate,
    Feed,
}

#[derive(Clone, Debug)]
pub struct WakeGate {
    pub threshold: f32,
    pub noise_floor: f32,
    pub preroll: Vec<f32>,
    pub preroll_cap: usize,
    pub quiet_samples: usize,
    pub quiet_limit: usize,
    pub active: bool,
}

impl WakeGate {
    pub fn new(sample_rate: u32, threshold: f32) -> Self {
        let sr = sample_rate.max(8000) as usize;
        WakeGate {
            threshold,
            noise_floor: 0.0,
            preroll: Vec::with_capacity(sr / 2),
            preroll_cap: sr / 2,
            quiet_samples: 0,
            quiet_limit: sr,
            active: false,
        }
    }

    pub fn effective_threshold(&self) -> f32 {
        if self.threshold <= 0.0 {
            return 0.0;
        }
        let adaptive = (self.noise_floor * 3.0).min(0.05);
        self.threshold.max(adaptive)
    }

    fn update_noise_floor(&mut self, rms: f32) {
        if rms < self.noise_floor {
            self.noise_floor += 0.20 * (rms - self.noise_floor);
        } else {
            self.noise_floor += 0.015 * (rms - self.noise_floor);
        }
        if self.noise_floor < 0.0 {
            self.noise_floor = 0.0;
        }
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.quiet_samples = 0;
        self.preroll.clear();
    }

    fn push_preroll(&mut self, samples: &[f32]) {
        self.preroll.extend_from_slice(samples);
        if self.preroll.len() > self.preroll_cap {
            let drop = self.preroll.len() - self.preroll_cap;
            self.preroll.drain(0..drop);
        }
    }

    pub fn filter(&mut self, samples: &[f32]) -> (GateAction, Vec<f32>) {
        if samples.is_empty() {
            return (GateAction::Skip, Vec::new());
        }
        if self.threshold <= 0.0 {
            return (GateAction::Feed, samples.to_vec());
        }
        let rms = audio_rms(samples);
        self.update_noise_floor(rms);
        let threshold = self.effective_threshold();
        if !self.active {
            if rms < threshold {
                self.push_preroll(samples);
                return (GateAction::Skip, Vec::new());
            }
            self.active = true;
            self.quiet_samples = 0;
            let mut out = Vec::with_capacity(self.preroll.len() + samples.len());
            out.extend_from_slice(&self.preroll);
            out.extend_from_slice(samples);
            self.preroll.clear();
            return (GateAction::Feed, out);
        }
        if rms >= threshold {
            self.quiet_samples = 0;
        } else {
            self.quiet_samples += samples.len();
        }
        if self.quiet_samples >= self.quiet_limit {
            self.reset();
            return (GateAction::Deactivate, Vec::new());
        }
        (GateAction::Feed, samples.to_vec())
    }
}

pub fn audio_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples.iter().map(|s| s * s).sum();
    (sum / samples.len() as f32).sqrt()
}

pub fn push_pending_history(history: &mut Vec<f32>, samples: &[f32], sample_rate: u32) {
    let max_samples = sample_rate as usize * 2;
    history.extend_from_slice(samples);
    if history.len() > max_samples {
        let drop = history.len() - max_samples;
        history.drain(0..drop);
    }
}
