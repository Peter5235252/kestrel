/// Cancellable desktop-notification countdown for the listening window.
use crate::launcher::{home_dir, spawn_detached};
use crate::util;
use std::fs;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct ListeningNotice {
    pub active: bool,
    pub remaining: i32,
    pub next_update_ns: u64,
    pub notification_id: String,
    pub transcript: String,
    pub transcript_next_ns: u64,
}

pub fn listening_body(remaining: i32) -> String {
    format!(
        "I'm listening... {}\nSay open terminal, lock screen, what's on my screen, take screenshot,\nplay music, dictate, or never mind. No command cancels.",
        remaining
    )
}

pub fn listening_body_for(remaining: i32, transcript: &str) -> String {
    if transcript.is_empty() {
        listening_body(remaining)
    } else {
        format!("Listening... {}\n{}", remaining, transcript)
    }
}

pub fn listening_args(remaining: i32, notification_id: &str) -> Vec<String> {
    listening_args_with_transcript(remaining, notification_id, "")
}

pub fn listening_args_with_transcript(
    remaining: i32,
    notification_id: &str,
    transcript: &str,
) -> Vec<String> {
    let mut args = vec![
        "--app-name=kestrel".to_string(),
        "--urgency=normal".to_string(),
        "--expire-time=1500".to_string(),
        "--print-id".to_string(),
    ];
    if !notification_id.is_empty() {
        args.push("--replace-id".to_string());
        args.push(notification_id.to_string());
    }
    args.push("Kestrel".to_string());
    args.push(listening_body_for(remaining, transcript));
    args
}

pub fn play_cue(kind: &str) {
    let event = match kind {
        "error" => "dialog-error",
        "done" => "complete",
        _ => "message",
    };
    if let Some(program) = util::which("canberra-gtk-play") {
        let args = vec!["-i".to_string(), event.to_string()];
        let _ = spawn_detached(&program, &args, &home_dir());
        return;
    }
    let file_name = match kind {
        "error" => "dialog-error.oga",
        "done" => "complete.oga",
        _ => "message.oga",
    };
    for player in ["paplay", "pw-play"] {
        if let Some(program) = util::which(player) {
            let sound = format!("/usr/share/sounds/freedesktop/stereo/{}", file_name);
            if fs::metadata(&sound).is_ok() {
                let args = vec![sound];
                let _ = spawn_detached(&program, &args, &home_dir());
                return;
            }
        }
    }
}

pub fn send_summary_async(title: &str, body: &str, expire_ms: u64) {
    let args = vec![
        "--app-name=kestrel".to_string(),
        "--urgency=normal".to_string(),
        format!("--expire-time={}", expire_ms),
        title.to_string(),
        body.to_string(),
    ];
    let _ = spawn_detached("notify-send", &args, &home_dir());
}

impl ListeningNotice {
    pub fn new() -> Self {
        ListeningNotice {
            active: false,
            remaining: 0,
            next_update_ns: 0,
            notification_id: String::new(),
            transcript: String::new(),
            transcript_next_ns: 0,
        }
    }

    pub fn start(seconds: i32) -> Self {
        let mut notice = ListeningNotice {
            active: seconds > 0,
            remaining: seconds,
            next_update_ns: 0,
            notification_id: String::new(),
            transcript: String::new(),
            transcript_next_ns: 0,
        };
        if seconds <= 0 {
            notice.active = false;
            return notice;
        }
        send_summary_async(
            "Kestrel",
            &listening_body(seconds),
            (seconds as u64) * 1000,
        );
        notice
    }

    pub fn tick(&mut self, now_ns: u64) {
        if !self.active || self.remaining < 1 || now_ns < self.next_update_ns {
            return;
        }
        if self.remaining > 0 {
            self.remaining -= 1;
        }
        self.next_update_ns = now_ns + 1_000_000_000;
        if self.remaining < 1 {
            self.active = false;
        }
    }

    pub fn update_transcript(&mut self, text: &str, _now_ns: u64) {
        if !self.active || text == self.transcript {
            return;
        }
        self.transcript = text.to_string();
    }

    pub fn cancel(&mut self) {
        self.active = false;
        self.remaining = 0;
        self.transcript.clear();
    }
}

/// Shows a short summary notification synchronously.
pub fn send_summary(title: &str, body: &str) {
    let args = vec![
        "--app-name=kestrel".to_string(),
        "--urgency=normal".to_string(),
        "--expire-time=4000".to_string(),
        title.to_string(),
        body.to_string(),
    ];
    if let Err(e) = util::run_capture("notify-send", &args, Duration::from_secs(2)) {
        let _ = e;
    }
}
