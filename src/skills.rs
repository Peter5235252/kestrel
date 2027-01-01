/// Local skill registry: built-in Linux actions and custom `[[skills]]` entries.
use crate::config::parse_config_string;
use std::fs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillAction {
    Terminal,
    Browser,
    Files,
    Lock,
    MediaPlayPause,
    MediaNext,
    MediaPrevious,
    VolumeUp,
    VolumeDown,
    VolumeMute,
    Screenshot,
    ScreenContext,
    WindowNext,
    WindowPrevious,
    WindowClose,
    Dictate,
    OpenHex,
    OpenCode,
    ContinueOpenCode,
    StopOpenCode,
    Cancel,
    Shell,
}

#[derive(Clone, Debug)]
pub struct Skill {
    pub name: String,
    pub phrase: String,
    pub normalized: String,
    pub normalized_words: String,
    pub action: SkillAction,
    pub command: String,
    pub needs_screen: bool,
}

#[derive(Clone, Debug)]
pub struct CustomSkillDef {
    pub name: String,
    pub phrase: String,
    pub command: String,
    pub needs_screen: bool,
}

/// Lowercase ASCII letters/digits; drops punctuation and keeps a single space
/// between words. Apostrophes are dropped ("what's" -> "whats").
pub fn normalize_words(text: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for c in text.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            out.push(c);
        } else if c.is_ascii_uppercase() {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            out.push(c.to_ascii_lowercase());
        } else if c == '\'' {
            // Apostrophes are dropped.
        } else {
            pending_space = true;
        }
    }
    out
}

fn words_contain(haystack: &str, needle: &str) -> bool {
    if haystack.is_empty() || needle.is_empty() {
        return false;
    }
    let padded_haystack = format!(" {} ", haystack);
    let padded_needle = format!(" {} ", needle);
    padded_haystack.contains(&padded_needle)
}

pub fn text_contains_phrase(text: &str, phrase: &str) -> bool {
    words_contain(&normalize_words(text), &normalize_words(phrase))
}

pub fn strip_leading_phrase(text: &str, phrase: &str) -> String {
    match wake_remainder(text, phrase) {
        Some(remainder) => remainder,
        None => text.to_string(),
    }
}

fn add_skill(
    skills: &mut Vec<Skill>,
    name: &str,
    phrase: &str,
    action: SkillAction,
) -> Result<(), String> {
    let normalized = normalize_words(phrase);
    if normalized.is_empty() {
        return Err(format!("skill phrase has no letters: {}", phrase));
    }
    if skills.iter().any(|s| s.normalized == normalized) {
        return Err(format!("duplicate skill phrase: {}", phrase));
    }
    skills.push(Skill {
        name: name.to_string(),
        phrase: phrase.to_string(),
        normalized: normalized.clone(),
        normalized_words: normalized,
        action,
        command: String::new(),
        needs_screen: false,
    });
    Ok(())
}

pub fn builtin_skills() -> Result<Vec<Skill>, String> {
    let mut s = Vec::with_capacity(56);
    add_skill(&mut s, "terminal", "open terminal", SkillAction::Terminal)?;
    add_skill(&mut s, "terminal", "open the terminal", SkillAction::Terminal)?;
    add_skill(&mut s, "terminal", "terminal", SkillAction::Terminal)?;
    add_skill(&mut s, "browser", "open browser", SkillAction::Browser)?;
    add_skill(&mut s, "browser", "open the browser", SkillAction::Browser)?;
    add_skill(&mut s, "browser", "browser", SkillAction::Browser)?;
    add_skill(&mut s, "files", "open files", SkillAction::Files)?;
    add_skill(&mut s, "files", "open file manager", SkillAction::Files)?;
    add_skill(&mut s, "files", "open the file manager", SkillAction::Files)?;
    add_skill(&mut s, "files", "file manager", SkillAction::Files)?;
    add_skill(&mut s, "lock", "lock screen", SkillAction::Lock)?;
    add_skill(&mut s, "lock", "lock the screen", SkillAction::Lock)?;
    add_skill(&mut s, "lock", "lock", SkillAction::Lock)?;
    add_skill(&mut s, "media-play", "play music", SkillAction::MediaPlayPause)?;
    add_skill(&mut s, "media-play", "pause music", SkillAction::MediaPlayPause)?;
    add_skill(&mut s, "media-play", "play pause", SkillAction::MediaPlayPause)?;
    add_skill(&mut s, "media-play", "pause", SkillAction::MediaPlayPause)?;
    add_skill(&mut s, "media-next", "next track", SkillAction::MediaNext)?;
    add_skill(&mut s, "media-next", "next song", SkillAction::MediaNext)?;
    add_skill(&mut s, "media-prev", "previous track", SkillAction::MediaPrevious)?;
    add_skill(&mut s, "media-prev", "previous song", SkillAction::MediaPrevious)?;
    add_skill(&mut s, "volume-up", "volume up", SkillAction::VolumeUp)?;
    add_skill(&mut s, "volume-up", "louder", SkillAction::VolumeUp)?;
    add_skill(&mut s, "volume-down", "volume down", SkillAction::VolumeDown)?;
    add_skill(&mut s, "volume-down", "quieter", SkillAction::VolumeDown)?;
    add_skill(&mut s, "mute", "mute", SkillAction::VolumeMute)?;
    add_skill(&mut s, "mute", "unmute", SkillAction::VolumeMute)?;
    add_skill(&mut s, "screenshot", "take screenshot", SkillAction::Screenshot)?;
    add_skill(&mut s, "screenshot", "take a screenshot", SkillAction::Screenshot)?;
    add_skill(&mut s, "screenshot", "screenshot", SkillAction::Screenshot)?;
    add_skill(&mut s, "screen-context", "what is on my screen", SkillAction::ScreenContext)?;
    add_skill(&mut s, "screen-context", "what's on my screen", SkillAction::ScreenContext)?;
    add_skill(&mut s, "screen-context", "look at screen", SkillAction::ScreenContext)?;
    add_skill(&mut s, "screen-context", "screen context", SkillAction::ScreenContext)?;
    add_skill(&mut s, "next-window", "next window", SkillAction::WindowNext)?;
    add_skill(&mut s, "next-window", "switch window", SkillAction::WindowNext)?;
    add_skill(&mut s, "previous-window", "previous window", SkillAction::WindowPrevious)?;
    add_skill(&mut s, "close-window", "close window", SkillAction::WindowClose)?;
    add_skill(&mut s, "dictate", "dictate", SkillAction::Dictate)?;
    add_skill(&mut s, "dictate", "toggle dictation", SkillAction::Dictate)?;
    add_skill(&mut s, "hex", "open hex", SkillAction::OpenHex)?;
    add_skill(&mut s, "opencode", "open opencode", SkillAction::OpenCode)?;
    add_skill(&mut s, "opencode-continue", "continue opencode", SkillAction::ContinueOpenCode)?;
    add_skill(&mut s, "opencode-continue", "resume opencode", SkillAction::ContinueOpenCode)?;
    add_skill(&mut s, "opencode-stop", "stop opencode", SkillAction::StopOpenCode)?;
    add_skill(&mut s, "cancel", "never mind", SkillAction::Cancel)?;
    add_skill(&mut s, "cancel", "cancel", SkillAction::Cancel)?;
    Ok(s)
}

fn parse_custom_bool(value: &str) -> Option<bool> {
    let lower = value.to_ascii_lowercase();
    if lower == "true" || lower == "yes" || value == "1" {
        Some(true)
    } else if lower == "false" || lower == "no" || value == "0" {
        Some(false)
    } else {
        None
    }
}

fn push_custom_def(
    defs: &mut Vec<CustomSkillDef>,
    line_no: usize,
    name: &str,
    phrase: &str,
    command: &str,
    needs_screen: bool,
) -> Result<(), String> {
    if phrase.is_empty() {
        return Err(format!(
            "config line {}: [[skills]] entry is missing phrase",
            line_no
        ));
    }
    if command.is_empty() {
        return Err(format!(
            "config line {}: [[skills]] entry \"{}\" is missing command",
            line_no, phrase
        ));
    }
    let final_name = if name.is_empty() { phrase } else { name };
    defs.push(CustomSkillDef {
        name: final_name.to_string(),
        phrase: phrase.to_string(),
        command: command.to_string(),
        needs_screen,
    });
    Ok(())
}

/// Parses `[[skills]]` sections from a config file.
pub fn load_custom_skill_defs(config_path: &str) -> Result<Vec<CustomSkillDef>, String> {
    let mut defs = Vec::new();
    if config_path.is_empty() {
        return Ok(defs);
    }
    let text = fs::read_to_string(config_path)
        .map_err(|_| format!("could not read config file: {}", config_path))?;
    let mut in_skills = false;
    let mut in_entry = false;
    let mut name = String::new();
    let mut phrase = String::new();
    let mut command = String::new();
    let mut needs_screen = false;
    let mut line_no = 0usize;

    for raw_line in text.lines() {
        line_no += 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[skills]]" {
            if in_entry {
                push_custom_def(&mut defs, line_no, &name, &phrase, &command, needs_screen)?;
                name.clear();
                phrase.clear();
                command.clear();
                needs_screen = false;
            }
            in_skills = true;
            in_entry = true;
            continue;
        }
        if line.starts_with("[[") {
            if in_entry {
                push_custom_def(&mut defs, line_no, &name, &phrase, &command, needs_screen)?;
                in_entry = false;
                name.clear();
                phrase.clear();
                command.clear();
                needs_screen = false;
            }
            in_skills = false;
            continue;
        }
        if !in_skills {
            continue;
        }
        if line.starts_with('[') {
            if in_entry {
                push_custom_def(&mut defs, line_no, &name, &phrase, &command, needs_screen)?;
                in_entry = false;
                name.clear();
                phrase.clear();
                command.clear();
                needs_screen = false;
            }
            in_skills = false;
            continue;
        }
        let eq = match line.find('=') {
            Some(i) => i,
            None => {
                return Err(format!(
                    "{}: line {}: expected key = value in [[skills]]",
                    config_path, line_no
                ))
            }
        };
        let key = line[..eq].trim();
        let raw_value = line[eq + 1..].trim();
        let value = parse_config_string(raw_value)
            .map_err(|e| format!("{}: line {}: {}", config_path, line_no, e))?;
        match key {
            "name" => name = value,
            "phrase" => phrase = value,
            "command" => command = value,
            "needs_screen" => {
                needs_screen = parse_custom_bool(&value).ok_or_else(|| {
                    format!(
                        "{}: line {}: needs_screen must be true or false",
                        config_path, line_no
                    )
                })?
            }
            _ => {
                return Err(format!(
                    "{}: line {}: unknown skill key '{}' (expected name, phrase, command, or needs_screen)",
                    config_path, line_no, key
                ))
            }
        }
    }
    if in_entry {
        push_custom_def(&mut defs, line_no, &name, &phrase, &command, needs_screen)?;
    }
    Ok(defs)
}

/// Loads built-in and custom skills.
pub fn load_skills(config_path: &str) -> Result<Vec<Skill>, String> {
    let mut skills = builtin_skills()?;
    let defs = load_custom_skill_defs(config_path)?;
    for def in defs {
        let normalized = normalize_words(&def.phrase);
        if normalized.is_empty() {
            return Err(format!("custom skill phrase has no letters: {}", def.phrase));
        }
        if skills.iter().any(|s| s.normalized == normalized) {
            return Err(format!(
                "custom skill phrase \"{}\" conflicts with an existing skill",
                def.phrase
            ));
        }
        skills.push(Skill {
            name: def.name,
            phrase: def.phrase,
            normalized: normalized.clone(),
            normalized_words: normalized,
            action: SkillAction::Shell,
            command: def.command,
            needs_screen: def.needs_screen,
        });
    }
    Ok(skills)
}

/// Finds the first skill phrase contained in a transcript (word-boundary match).
pub fn find_skill_in_text(skills: &[Skill], text: &str) -> Option<usize> {
    let words = normalize_words(text);
    if words.is_empty() {
        return None;
    }
    skills
        .iter()
        .position(|s| words_contain(&words, &s.normalized_words))
}

fn normalized_word_list(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let n = normalize_words(word);
        if !n.is_empty() {
            out.push(n);
        }
    }
    out
}

fn edit_distance_at_most(a: &str, b: &str, limit: usize) -> usize {
    let a = a.as_bytes();
    let b = b.as_bytes();
    let n = a.len();
    let m = b.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }
    if n > limit && n - limit > m {
        return limit + 1;
    }
    if m > limit && m - limit > n {
        return limit + 1;
    }
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut cur = vec![0usize; m + 1];
    for i in 1..=n {
        cur[0] = i;
        let mut row_min = i;
        for j in 1..=m {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            let best = (prev[j] + 1)
                .min(cur[j - 1] + 1)
                .min(prev[j - 1] + cost);
            cur[j] = best;
            if best < row_min {
                row_min = best;
            }
        }
        if row_min > limit {
            return limit + 1;
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[m]
}

/// Rough English consonant skeleton used only for wake-word tokens.
fn phonetic_skeleton(word: &str) -> String {
    let mut out = String::new();
    let mut previous: u8 = 0;
    for raw in word.bytes() {
        let c = raw.to_ascii_lowercase();
        let mapped = match c {
            b'c' | b'k' | b'q' => b'k',
            b's' | b'z' | b'x' => b's',
            b'f' | b'v' | b'p' | b'b' => b'p',
            b'd' | b't' => b't',
            b'g' | b'j' => b'k',
            b'm' | b'n' => b'n',
            b'a' | b'e' | b'i' | b'o' | b'u' | b'y' | b'h' | b'w' => 0,
            b'r' | b'l' => c,
            _ => 0,
        };
        if mapped != 0 && mapped != previous {
            out.push(mapped as char);
            previous = mapped;
        }
    }
    out
}

fn token_matches_wake(heard: &str, expected: &str) -> bool {
    if heard == expected {
        return true;
    }
    if expected.len() < 2 {
        return false;
    }
    let max_dist = if expected.len() >= 8 { 2 } else { 1 };
    if edit_distance_at_most(heard, expected, max_dist) <= max_dist {
        return true;
    }
    if expected.len() < 5 {
        return false;
    }
    let expected_skel = phonetic_skeleton(expected);
    let heard_skel = phonetic_skeleton(heard);
    if expected_skel.len() < 4 || heard_skel.len() < 2 {
        return false;
    }
    if heard.len() >= 3 && expected_skel.starts_with(&heard_skel) {
        return true;
    }
    let skeleton_dist = if expected_skel.len() >= 8 { 2 } else { 1 };
    edit_distance_at_most(&heard_skel, &expected_skel, skeleton_dist) <= skeleton_dist
}

fn wake_window_matches(tokens: &[String], start: usize, expected: &[String]) -> bool {
    for (j, exp) in expected.iter().enumerate() {
        if !token_matches_wake(&tokens[start + j], exp) {
            return false;
        }
    }
    true
}

/// Splits a comma-separated alias list and returns the primary phrase followed by
/// unique aliases (compared after normalization).
pub fn wake_phrases(primary: &str, aliases: &str) -> Vec<String> {
    let mut out = Vec::new();
    let first = primary.trim();
    if !first.is_empty() {
        out.push(first.to_string());
    }
    for part in aliases.split(',') {
        let alias = part.trim();
        if alias.is_empty() {
            continue;
        }
        let normalized = normalize_words(alias);
        if normalized.is_empty() {
            continue;
        }
        if out.iter().any(|e| normalize_words(e) == normalized) {
            continue;
        }
        out.push(alias.to_string());
    }
    out
}

/// Removes the first exact or near-match of a wake phrase and returns the
/// remaining words (empty string means the wake phrase was heard alone).
pub fn wake_remainder(text: &str, phrase: &str) -> Option<String> {
    let expected = normalized_word_list(phrase);
    if expected.is_empty() {
        return None;
    }
    let originals: Vec<&str> = text.split_whitespace().collect();
    let mut tokens = Vec::with_capacity(originals.len());
    let mut indices = Vec::with_capacity(originals.len());
    for (idx, original) in originals.iter().enumerate() {
        let normalized = normalize_words(original);
        if !normalized.is_empty() {
            tokens.push(normalized);
            indices.push(idx);
        }
    }
    if tokens.len() < expected.len() {
        return None;
    }
    let mut start = 0usize;
    while start + expected.len() <= tokens.len() {
        if wake_window_matches(&tokens, start, &expected) {
            let last_original = indices[start + expected.len() - 1];
            let rest = originals[last_original + 1..].join(" ");
            return Some(rest.trim().to_string());
        }
        start += 1;
    }
    None
}

pub fn wake_remainder_any(text: &str, primary: &str, aliases: &str) -> Option<String> {
    for phrase in wake_phrases(primary, aliases) {
        if let Some(remainder) = wake_remainder(text, &phrase) {
            return Some(remainder);
        }
    }
    None
}

/// Plain-text hotword list (one lowercase phrase per line) for sherpa-onnx.
pub fn wake_hotword_text(primary: &str, aliases: &str) -> String {
    let mut out = String::new();
    for phrase in wake_phrases(primary, aliases) {
        let trimmed = phrase.trim().to_lowercase();
        if trimmed.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&trimmed);
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

pub fn text_contains_wake(text: &str, primary: &str, aliases: &str) -> bool {
    wake_remainder_any(text, primary, aliases).is_some()
}

/// Finds the longest skill phrase that starts the command.
pub fn find_leading_skill(skills: &[Skill], text: &str) -> Option<usize> {
    let command = normalize_words(text);
    if command.is_empty() {
        return None;
    }
    let mut best: Option<usize> = None;
    let mut best_len = 0usize;
    for (i, skill) in skills.iter().enumerate() {
        let phrase = &skill.normalized;
        let matches = command == *phrase
            || (command.starts_with(phrase)
                && command.len() > phrase.len()
                && command.as_bytes()[phrase.len()] == b' ');
        if matches && phrase.len() > best_len {
            best = Some(i);
            best_len = phrase.len();
        }
    }
    best
}

pub fn find_skill_by_phrase(skills: &[Skill], text: &str) -> Option<usize> {
    let normalized = normalize_words(text);
    skills.iter().position(|s| s.normalized == normalized)
}
