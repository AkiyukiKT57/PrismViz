use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A single timed syllable/word span inside a lyric line (for karaoke / word-by-word animation).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LyricWord {
    pub start_sec: f32,
    pub end_sec: f32,
    pub text: String,
}

/// A single logical lyric line, supporting optional word-level spans and bilingual translations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LyricLine {
    pub start_sec: f32,
    pub end_sec: f32,
    /// Full clean text of the primary line (all markup tags stripped).
    pub text: String,
    /// Word/syllable-level timing spans when available (ELRC `<mm:ss.xxx>`, YRC, QRC, TTML, ASS).
    pub words: Vec<LyricWord>,
    /// Secondary translation / romanization lines sharing the same timestamp.
    pub translations: Vec<String>,
}

impl LyricLine {
    pub fn has_word_timings(&self) -> bool {
        self.words.len() > 1
            || (self.words.len() == 1 && (self.words[0].end_sec - self.words[0].start_sec) > 0.01)
    }
}

/// Active playback state within a `Lyrics` timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LyricPlaybackState {
    /// Before the first lyric starts (e.g., instrumental intro). `next_index` is usually 0.
    InstrumentalIntro {
        next_index: usize,
        until_next_sec: f32,
    },
    /// Actively singing line `index`. `since_start` is seconds since `line.start_sec`.
    Active {
        index: usize,
        since_start: f32,
    },
    /// Inside a long instrumental gap between `prev_index` and `next_index`.
    Interlude {
        prev_index: usize,
        next_index: Option<usize>,
        until_next_sec: f32,
    },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Lyrics {
    pub lines: Vec<LyricLine>,
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Returns detailed lyric playback state (handles intros, active lines, and instrumental interludes).
    pub fn playback_state(&self, time_sec: f32) -> Option<LyricPlaybackState> {
        if self.lines.is_empty() {
            return None;
        }
        let first_start = self.lines[0].start_sec;
        // Look ahead slightly (0.18s) so active line highlights right on cue.
        if time_sec + 0.18 < first_start {
            return Some(LyricPlaybackState::InstrumentalIntro {
                next_index: 0,
                until_next_sec: (first_start - time_sec).max(0.0),
            });
        }

        let mut active_idx = 0usize;
        for (i, line) in self.lines.iter().enumerate() {
            if line.start_sec <= time_sec + 0.18 {
                active_idx = i;
            } else {
                break;
            }
        }

        let cur = &self.lines[active_idx];
        let next = self.lines.get(active_idx + 1);

        // Detect genuine instrumental interlude only when current line clearly ended
        // and there is a noticeable gap before the next line.
        if time_sec > cur.end_sec + 1.2 {
            let until_next = next
                .map(|n| (n.start_sec - time_sec).max(0.0))
                .unwrap_or(999.0);
            if until_next > 1.5 {
                return Some(LyricPlaybackState::Interlude {
                    prev_index: active_idx,
                    next_index: next.map(|_| active_idx + 1),
                    until_next_sec: until_next,
                });
            }
        }

        Some(LyricPlaybackState::Active {
            index: active_idx,
            since_start: (time_sec - cur.start_sec).max(0.0),
        })
    }

    pub fn active_index(&self, time_sec: f32) -> Option<usize> {
        match self.playback_state(time_sec)? {
            LyricPlaybackState::Active { index, .. } => Some(index),
            _ => None,
        }
    }
}

/// Automatically discover and load a sidecar lyric file next to an audio track
/// (`.elrc`, `.lrc`, `.ttml`, `.yrc`, `.qrc`, `.srt`, `.vtt`, `.ass`).
pub fn find_and_load_sidecar_lyrics(audio_path: &Path) -> Option<Lyrics> {
    for ext in ["elrc", "lrc", "ttml", "yrc", "qrc", "srt", "vtt", "ass"] {
        let p = audio_path.with_extension(ext);
        if p.exists() {
            if let Ok(lrc) = load_lyrics_file(&p) {
                if !lrc.is_empty() {
                    return Some(lrc);
                }
            }
        }
    }
    None
}

pub fn load_lyrics_file(path: &Path) -> Result<Lyrics> {
    let bytes = std::fs::read(path)?;
    // Handle UTF-8 BOM or UTF-16 LE/BE gracefully
    let text = decode_text_bytes(&bytes);
    Ok(parse_lyrics(&text))
}

fn decode_text_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        let s = String::from_utf8_lossy(bytes);
        s.strip_prefix('\u{FEFF}').unwrap_or(&s).to_string()
    }
}

/// Universal lyrics parser supporting:
/// - Standard LRC (`[mm:ss.xx] text`, multi-timestamp `[t1][t2]text`, `[offset:ms]`)
/// - Enhanced LRC / Apple Music ELRC (`[mm:ss.xxx]<mm:ss.xxx>word <mm:ss.xxx>word` & inline `[mm:ss.xxx]word`)
/// - NetEase Cloud Music YRC (`[start_ms,dur_ms](w_start,w_dur,0)word...`)
/// - QQ Music QRC (`[start_ms,dur_ms]word(w_start,w_dur)...`)
/// - Apple Music TTML XML (`<p begin="..." end="..."><span begin="..." end="...">word</span></p>`)
/// - SRT / WebVTT (`00:01:05,100 --> 00:01:08,500`)
/// - ASS / SSA (`Dialogue: ...,{\k...}word`)
///
/// Automatically groups bilingual/translation lines sharing the same timestamp and infers end times.
pub fn parse_lyrics(raw: &str) -> Lyrics {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Lyrics::default();
    }

    // 1. TTML XML detection
    if (trimmed.contains("<tt") || trimmed.contains("<body") || trimmed.contains("<p "))
        && trimmed.contains("begin=")
    {
        let ttml = parse_ttml(trimmed);
        if !ttml.is_empty() {
            return ttml;
        }
    }

    // 2. SRT / WebVTT detection
    if trimmed.contains("-->") {
        let srt = parse_srt_vtt(trimmed);
        if !srt.is_empty() {
            return srt;
        }
    }

    // 3. ASS / SSA detection
    if trimmed.contains("[Events]") && trimmed.contains("Dialogue:") {
        let ass = parse_ass(trimmed);
        if !ass.is_empty() {
            return ass;
        }
    }

    // 4. Unified LRC / ELRC / YRC / QRC parser
    parse_lrc_family(trimmed)
}

#[derive(Clone, Debug)]
struct RawEntry {
    start_sec: f32,
    explicit_end_sec: Option<f32>,
    text: String,
    words: Vec<LyricWord>,
    order: usize,
}

fn parse_lrc_family(raw: &str) -> Lyrics {
    let mut offset_sec = 0.0f32;
    let mut entries: Vec<RawEntry> = Vec::new();
    let mut order_counter = 0usize;

    for line_raw in raw.lines() {
        let line = line_raw.trim();
        if line.is_empty() {
            continue;
        }

        // Skip JSON metadata lines occasionally present in YRC (`{"t":0,"c":[...]}`)
        if line.starts_with('{') && line.ends_with('}') {
            continue;
        }

        // Check `[offset:+/-ms]` or standard metadata tags (`[ti:]`, `[ar:]`, `[al:]`, `[by:]`, `[re:]`, `[ve:]`)
        if let Some(meta_inner) = strip_single_bracket_tag(line) {
            if let Some((k, v)) = meta_inner.split_once(':') {
                let kl = k.trim().to_ascii_lowercase();
                if kl == "offset" {
                    if let Ok(ms) = v.trim().parse::<f32>() {
                        // LRC convention: positive offset shifts lyrics earlier (or subtract ms/1000)
                        offset_sec = -ms / 1000.0;
                    }
                    continue;
                }
                if matches!(
                    kl.as_str(),
                    "ti" | "ar" | "al" | "au" | "by" | "re" | "ve" | "length" | "la" | "tool" | "id"
                ) {
                    continue;
                }
            }
        }

        // Case A: YRC or QRC line starting with `[start_ms,dur_ms]`
        if let Some((start_ms, dur_ms, rest)) = parse_ms_dur_prefix(line) {
            let start_sec = start_ms as f32 / 1000.0;
            let end_sec = (start_ms + dur_ms) as f32 / 1000.0;
            let (words, clean_text) = if rest.contains('(') && rest.contains(',') {
                parse_yrc_or_qrc_body(rest, start_sec, end_sec)
            } else {
                (Vec::new(), strip_inline_markup(rest))
            };
            if !clean_text.trim().is_empty() {
                entries.push(RawEntry {
                    start_sec,
                    explicit_end_sec: Some(end_sec),
                    text: clean_text,
                    words,
                    order: order_counter,
                });
                order_counter += 1;
            }
            continue;
        }

        // Case B: Standard LRC or Enhanced LRC `[mm:ss.xxx]...` (possibly multiple leading timestamps)
        let mut cursor = line;
        let mut leading_ts = Vec::new();
        while cursor.starts_with('[') {
            if let Some(end) = cursor.find(']') {
                let inside = &cursor[1..end];
                if let Some(sec) = parse_clock_timestamp(inside) {
                    leading_ts.push(sec);
                    cursor = &cursor[end + 1..];
                    continue;
                }
            }
            break;
        }

        // Case C: Line starts directly with `<mm:ss.xxx>` without `[mm:ss.xxx]` prefix
        if leading_ts.is_empty() && cursor.starts_with('<') {
            if let Some(end) = cursor.find('>') {
                if let Some(sec) = parse_clock_timestamp(&cursor[1..end]) {
                    leading_ts.push(sec);
                }
            }
        }

        if leading_ts.is_empty() {
            continue;
        }

        let body = cursor.trim_start_matches(' ');
        if body.trim().is_empty() {
            // Empty timestamp line can serve as an explicit end marker for the previous line!
            if let Some(last) = entries.last_mut() {
                if last.explicit_end_sec.is_none() && leading_ts[0] > last.start_sec {
                    last.explicit_end_sec = Some(leading_ts[0]);
                }
            }
            continue;
        }

        // Parse word-level Enhanced LRC (`<mm:ss.xxx>` or inline `[mm:ss.xxx]`)
        for &line_start in &leading_ts {
            let (words, clean_text, explicit_end) = parse_elrc_body(body, line_start);
            let clean_trimmed = clean_text.trim().to_string();
            if clean_trimmed.is_empty() {
                continue;
            }
            // If leading_ts had multiple timestamps (repeated chorus), shift word timestamps if needed
            let delta = line_start - leading_ts[0];
            let shifted_words: Vec<LyricWord> = words
                .into_iter()
                .map(|mut w| {
                    w.start_sec += delta;
                    w.end_sec += delta;
                    w
                })
                .collect();

            let actual_start = shifted_words
                .first()
                .map(|w| w.start_sec.min(line_start))
                .unwrap_or(line_start);

            entries.push(RawEntry {
                start_sec: actual_start,
                explicit_end_sec: explicit_end.map(|e| e + delta),
                text: clean_trimmed,
                words: shifted_words,
                order: order_counter,
            });
            order_counter += 1;
        }
    }

    finalize_entries(entries, offset_sec)
}

/// Parses Enhanced LRC word tags like `<01:05.100>I'm <01:05.250>so <01:05.550>alone<01:06.400>`
/// or inline `[01:05.100]I'm [01:05.250]so [01:05.550]alone`.
fn parse_elrc_body(body: &str, line_start: f32) -> (Vec<LyricWord>, String, Option<f32>) {
    // Strip optional Apple Music / ELRC speaker prefixes like `v1:`, `v2:`, `bg:`
    let body = strip_speaker_prefix(body);
    let mut tokens: Vec<(Option<f32>, String)> = Vec::new();
    let mut cur_ts: Option<f32> = None;
    let mut buf = String::new();
    let bytes = body.as_bytes();
    let mut i = 0usize;
    let mut saw_inline_ts = false;
    let mut trailing_end_ts: Option<f32> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'<' || b == b'[' {
            let close = if b == b'<' { b'>' } else { b']' };
            if let Some(rel_end) = bytes[i + 1..].iter().position(|&c| c == close) {
                let end = i + 1 + rel_end;
                let inner = &body[i + 1..end];
                if let Some(ts) = parse_clock_timestamp(inner) {
                    saw_inline_ts = true;
                    if !buf.is_empty() {
                        tokens.push((cur_ts, std::mem::take(&mut buf)));
                    }
                    cur_ts = Some(ts);
                    i = end + 1;
                    continue;
                }
            }
        }
        // Safe UTF-8 char step
        if let Some(ch) = body[i..].chars().next() {
            buf.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    if !buf.is_empty() {
        tokens.push((cur_ts, buf));
    } else if saw_inline_ts {
        // A trailing timestamp with no text after it (e.g. `<01:06.400>` at end of line) marks exact line end!
        trailing_end_ts = cur_ts;
    }

    if !saw_inline_ts {
        let clean = strip_inline_markup(body);
        return (Vec::new(), clean, None);
    }

    let mut words: Vec<LyricWord> = Vec::new();
    let mut full_text = String::new();

    for idx in 0..tokens.len() {
        let (ts_opt, ref txt) = tokens[idx];
        let start = ts_opt.unwrap_or_else(|| {
            words
                .last()
                .map(|w| w.end_sec)
                .unwrap_or(line_start)
        });
        let next_start = tokens
            .get(idx + 1)
            .and_then(|(nts, _)| *nts)
            .or(trailing_end_ts);
        let end = next_start
            .filter(|&e| e > start)
            .unwrap_or(start + estimate_word_duration(txt));

        full_text.push_str(txt);
        words.push(LyricWord {
            start_sec: start,
            end_sec: end,
            text: txt.clone(),
        });
    }

    let explicit_end = trailing_end_ts.or_else(|| {
        words
            .last()
            .filter(|w| w.end_sec > w.start_sec)
            .map(|w| w.end_sec)
    });

    (words, full_text, explicit_end)
}

/// Parse NetEase YRC `(start_ms,dur_ms,0)word` or QQ Music QRC `word(start_ms,dur_ms)` body.
fn parse_yrc_or_qrc_body(body: &str, line_start: f32, line_end: f32) -> (Vec<LyricWord>, String) {
    let mut words = Vec::new();
    let mut full = String::new();

    // Detect YRC: starts with `(start,dur,flag)text`
    if body.trim_start().starts_with('(') {
        let mut rest = body;
        while let Some(open) = rest.find('(') {
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find(')') else {
                break;
            };
            let inside = &after_open[..close];
            let after_close = &after_open[close + 1..];
            let next_open = after_close.find('(').unwrap_or(after_close.len());
            let word_text = &after_close[..next_open];
            rest = &after_close[next_open..];

            let parts: Vec<&str> = inside.split(',').collect();
            if parts.len() >= 2 {
                if let (Ok(s_ms), Ok(d_ms)) = (
                    parts[0].trim().parse::<f32>(),
                    parts[1].trim().parse::<f32>(),
                ) {
                    if !word_text.is_empty() {
                        full.push_str(word_text);
                        words.push(LyricWord {
                            start_sec: s_ms / 1000.0,
                            end_sec: (s_ms + d_ms.max(40.0)) / 1000.0,
                            text: word_text.to_string(),
                        });
                    }
                }
            }
        }
    } else {
        // QRC: `word(start_ms,dur_ms)word(start_ms,dur_ms)`
        let mut rest = body;
        while let Some(open) = rest.find('(') {
            let word_text = &rest[..open];
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find(')') else {
                break;
            };
            let inside = &after_open[..close];
            rest = &after_open[close + 1..];
            let parts: Vec<&str> = inside.split(',').collect();
            if parts.len() >= 2 {
                if let (Ok(s_ms), Ok(d_ms)) = (
                    parts[0].trim().parse::<f32>(),
                    parts[1].trim().parse::<f32>(),
                ) {
                    if !word_text.is_empty() {
                        full.push_str(word_text);
                        words.push(LyricWord {
                            start_sec: s_ms / 1000.0,
                            end_sec: (s_ms + d_ms.max(40.0)) / 1000.0,
                            text: word_text.to_string(),
                        });
                    }
                }
            }
        }
    }

    if words.is_empty() {
        let clean = strip_inline_markup(body);
        if !clean.is_empty() {
            return (
                vec![LyricWord {
                    start_sec: line_start,
                    end_sec: line_end,
                    text: clean.clone(),
                }],
                clean,
            );
        }
    }
    (words, full)
}

fn parse_ttml(raw: &str) -> Lyrics {
    let mut entries = Vec::new();
    let mut order = 0usize;
    let mut cursor = raw;

    while let Some(p_start) = cursor.find("<p") {
        let after_p = &cursor[p_start + 2..];
        // Make sure `<p` is `<p ` or `<p>` (not `<param`)
        if !after_p.starts_with(' ') && !after_p.starts_with('>') {
            cursor = after_p;
            continue;
        }
        let Some(tag_end) = after_p.find('>') else {
            break;
        };
        let attrs = &after_p[..tag_end];
        let body_start = &after_p[tag_end + 1..];
        let Some(close_p) = body_start.find("</p>") else {
            break;
        };
        let body = &body_start[..close_p];
        cursor = &body_start[close_p + 4..];

        let Some(p_begin) = extract_xml_attr(attrs, "begin").and_then(|s| parse_clock_timestamp(&s))
        else {
            continue;
        };
        let p_end = extract_xml_attr(attrs, "end").and_then(|s| parse_clock_timestamp(&s));

        // Parse nested `<span begin="..." end="...">word</span>`
        let mut words: Vec<LyricWord> = Vec::new();
        let mut full = String::new();
        let mut sc = body;
        while let Some(sp) = sc.find("<span") {
            let prefix = decode_xml_entities(&strip_xml_tags(&sc[..sp]));
            if !prefix.is_empty() && !words.is_empty() {
                full.push_str(&prefix);
                if let Some(last) = words.last_mut() {
                    last.text.push_str(&prefix);
                }
            }
            let after_sp = &sc[sp + 5..];
            let Some(st_end) = after_sp.find('>') else {
                break;
            };
            let sp_attrs = &after_sp[..st_end];
            let sp_body = &after_sp[st_end + 1..];
            let Some(sp_close) = sp_body.find("</span>") else {
                break;
            };
            let sp_text = decode_xml_entities(&strip_xml_tags(&sp_body[..sp_close]));
            sc = &sp_body[sp_close + 7..];

            if let Some(wb) = extract_xml_attr(sp_attrs, "begin").and_then(|s| parse_clock_timestamp(&s)) {
                let we = extract_xml_attr(sp_attrs, "end")
                    .and_then(|s| parse_clock_timestamp(&s))
                    .unwrap_or(wb + estimate_word_duration(&sp_text));
                if !sp_text.is_empty() {
                    full.push_str(&sp_text);
                    words.push(LyricWord {
                        start_sec: wb,
                        end_sec: we,
                        text: sp_text,
                    });
                }
            }
        }

        let clean = if words.is_empty() {
            decode_xml_entities(&strip_xml_tags(body)).trim().to_string()
        } else {
            full.trim().to_string()
        };

        if !clean.is_empty() {
            entries.push(RawEntry {
                start_sec: p_begin,
                explicit_end_sec: p_end,
                text: clean,
                words,
                order,
            });
            order += 1;
        }
    }

    finalize_entries(entries, 0.0)
}

fn parse_srt_vtt(raw: &str) -> Lyrics {
    let mut entries = Vec::new();
    let mut order = 0usize;
    let blocks: Vec<&str> = raw.split("\n\n").collect();

    for block in blocks {
        let lines: Vec<&str> = block.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
        let Some(ts_pos) = lines.iter().position(|l| l.contains("-->")) else {
            continue;
        };
        let ts_line = lines[ts_pos];
        let Some((lhs, rhs)) = ts_line.split_once("-->") else {
            continue;
        };
        let rhs_clean = rhs.split_whitespace().next().unwrap_or(rhs);
        let Some(start) = parse_clock_timestamp(lhs.trim()) else {
            continue;
        };
        let end = parse_clock_timestamp(rhs_clean.trim());
        let text_lines: Vec<String> = lines[ts_pos + 1..]
            .iter()
            .map(|l| strip_xml_tags(l).trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        for tl in text_lines {
            entries.push(RawEntry {
                start_sec: start,
                explicit_end_sec: end,
                text: tl,
                words: Vec::new(),
                order,
            });
            order += 1;
        }
    }

    finalize_entries(entries, 0.0)
}

fn parse_ass(raw: &str) -> Lyrics {
    let mut entries = Vec::new();
    let mut order = 0usize;
    for line in raw.lines() {
        let Some(rest) = line.trim().strip_prefix("Dialogue:") else {
            continue;
        };
        // ASS Dialogue has 9 comma-separated fields before Text
        let parts: Vec<&str> = rest.splitn(10, ',').collect();
        if parts.len() < 10 {
            continue;
        }
        let Some(start) = parse_clock_timestamp(parts[1].trim()) else {
            continue;
        };
        let end = parse_clock_timestamp(parts[2].trim());
        let text_raw = parts[9].replace("\\N", "\n").replace("\\n", "\n");
        let (words, clean) = parse_ass_karaoke(&text_raw, start);
        if !clean.is_empty() {
            entries.push(RawEntry {
                start_sec: start,
                explicit_end_sec: end,
                text: clean,
                words,
                order,
            });
            order += 1;
        }
    }
    finalize_entries(entries, 0.0)
}

fn parse_ass_karaoke(raw: &str, line_start: f32) -> (Vec<LyricWord>, String) {
    let mut words = Vec::new();
    let mut full = String::new();
    let mut cur_t = line_start;
    let mut cur_dur: Option<f32> = None;
    let mut buf = String::new();
    let mut has_k = false;
    let mut chars = raw.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '{' {
            let mut tag = String::new();
            for c2 in chars.by_ref() {
                if c2 == '}' {
                    break;
                }
                tag.push(c2);
            }
            if let Some(k_dur) = extract_ass_k_duration(&tag) {
                has_k = true;
                if !buf.is_empty() {
                    let d = cur_dur.unwrap_or(0.25);
                    full.push_str(&buf);
                    words.push(LyricWord {
                        start_sec: cur_t,
                        end_sec: cur_t + d,
                        text: std::mem::take(&mut buf),
                    });
                    cur_t += d;
                }
                cur_dur = Some(k_dur);
            }
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        let d = cur_dur.unwrap_or(estimate_word_duration(&buf));
        full.push_str(&buf);
        if has_k {
            words.push(LyricWord {
                start_sec: cur_t,
                end_sec: cur_t + d,
                text: buf,
            });
        }
    }
    (if has_k { words } else { Vec::new() }, full.trim().to_string())
}

fn extract_ass_k_duration(tag: &str) -> Option<f32> {
    for seg in tag.split('\\') {
        let s = seg.trim();
        let num_str = s
            .strip_prefix("kf")
            .or_else(|| s.strip_prefix("ko"))
            .or_else(|| s.strip_prefix('K'))
            .or_else(|| s.strip_prefix('k'));
        if let Some(ns) = num_str {
            let digits: String = ns.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(cs) = digits.parse::<f32>() {
                return Some(cs / 100.0); // ASS \k is in centiseconds
            }
        }
    }
    None
}

/// Group same-timestamp bilingual lines, apply offset, sort, and infer clean end timestamps.
fn finalize_entries(mut entries: Vec<RawEntry>, offset_sec: f32) -> Lyrics {
    if entries.is_empty() {
        return Lyrics::default();
    }

    for e in &mut entries {
        e.start_sec = (e.start_sec + offset_sec).max(0.0);
        if let Some(ref mut end) = e.explicit_end_sec {
            *end = (*end + offset_sec).max(e.start_sec + 0.1);
        }
        for w in &mut e.words {
            w.start_sec = (w.start_sec + offset_sec).max(0.0);
            w.end_sec = (w.end_sec + offset_sec).max(w.start_sec + 0.04);
        }
    }

    entries.sort_by(|a, b| {
        a.start_sec
            .total_cmp(&b.start_sec)
            .then_with(|| a.order.cmp(&b.order))
    });

    // Merge entries whose start times match within 60ms (bilingual original + translation/romaji)
    let mut grouped: Vec<LyricLine> = Vec::new();
    for entry in entries {
        let is_same_group = grouped
            .last()
            .map(|prev| (entry.start_sec - prev.start_sec).abs() <= 0.06)
            .unwrap_or(false);

        if is_same_group {
            let prev = grouped.last_mut().unwrap();
            // Skip exact duplicate lines
            if prev.text == entry.text || prev.translations.iter().any(|t| t == &entry.text) {
                continue;
            }
            // If incoming line has word-level karaoke timings and current primary doesn't, promote incoming!
            if !entry.words.is_empty() && prev.words.is_empty() {
                let old_primary = std::mem::replace(&mut prev.text, entry.text);
                prev.words = entry.words;
                if let Some(e) = entry.explicit_end_sec {
                    prev.end_sec = prev.end_sec.max(e);
                }
                prev.translations.insert(0, old_primary);
            } else {
                prev.translations.push(entry.text);
            }
        } else {
            let end_sec = entry.explicit_end_sec.unwrap_or(0.0);
            grouped.push(LyricLine {
                start_sec: entry.start_sec,
                end_sec,
                text: entry.text,
                words: entry.words,
                translations: Vec::new(),
            });
        }
    }

    // Infer end times cleanly for every line and finalize last word end times
    let n = grouped.len();
    for i in 0..n {
        let next_start = grouped.get(i + 1).map(|l| l.start_sec);
        let line = &mut grouped[i];

        if line.end_sec <= line.start_sec {
            let words_end = line.words.last().map(|w| w.end_sec).unwrap_or(0.0);
            line.end_sec = if words_end > line.start_sec + 0.1 {
                words_end
            } else if let Some(ns) = next_start {
                (ns - 0.05).max(line.start_sec + 0.4).min(line.start_sec + 7.5)
            } else {
                line.start_sec + 4.5
            };
        }

        // Clamp line end so it doesn't overrun the next line
        if let Some(ns) = next_start {
            if line.end_sec > ns && ns > line.start_sec + 0.15 {
                line.end_sec = ns;
            }
        }

        // Ensure the last word in word-timed lines finishes smoothly with the line end
        if let Some(last_w) = line.words.last_mut() {
            if last_w.end_sec <= last_w.start_sec + 0.02 {
                last_w.end_sec = line.end_sec.max(last_w.start_sec + 0.25);
            } else if last_w.end_sec > line.end_sec {
                line.end_sec = last_w.end_sec;
            }
        }
    }

    Lyrics { lines: grouped }
}

/// Parse timestamps in `mm:ss.xxx`, `mm:ss:xx`, `hh:mm:ss.xxx`, `hh:mm:ss,xxx`, or `12.34s` formats.
pub fn parse_clock_timestamp(raw: &str) -> Option<f32> {
    let s = raw.trim();
    if let Some(sec_s) = s.strip_suffix('s') {
        return sec_s.trim().parse::<f32>().ok();
    }
    let normalized = s.replace(',', ".");
    let parts: Vec<&str> = normalized.split(':').collect();
    match parts.len() {
        2 => {
            let mins: f32 = parts[0].trim().parse().ok()?;
            let secs: f32 = parts[1].trim().parse().ok()?;
            if mins >= 0.0 && secs >= 0.0 {
                Some(mins * 60.0 + secs)
            } else {
                None
            }
        }
        3 => {
            // Could be hh:mm:ss.xxx OR mm:ss:cs (rare LRC centisecond colon syntax)
            let p0: f32 = parts[0].trim().parse().ok()?;
            let p1: f32 = parts[1].trim().parse().ok()?;
            if parts[2].contains('.') {
                let p2: f32 = parts[2].trim().parse().ok()?;
                Some(p0 * 3600.0 + p1 * 60.0 + p2)
            } else if parts[2].len() <= 2 && p0 < 60.0 {
                // `mm:ss:xx` (centiseconds)
                let cs: f32 = parts[2].trim().parse().ok()?;
                Some(p0 * 60.0 + p1 + cs / 100.0)
            } else {
                let p2: f32 = parts[2].trim().parse().ok()?;
                Some(p0 * 3600.0 + p1 * 60.0 + p2)
            }
        }
        _ => None,
    }
}

fn parse_ms_dur_prefix(line: &str) -> Option<(u64, u64, &str)> {
    let rest = line.strip_prefix('[')?;
    let end = rest.find(']')?;
    let inside = &rest[..end];
    let (a, b) = inside.split_once(',')?;
    let start_ms = a.trim().parse::<u64>().ok()?;
    let dur_ms = b.trim().parse::<u64>().ok()?;
    Some((start_ms, dur_ms, &rest[end + 1..]))
}

fn strip_single_bracket_tag(line: &str) -> Option<&str> {
    if line.starts_with('[') && line.ends_with(']') && line[1..line.len() - 1].find(']').is_none() {
        Some(&line[1..line.len() - 1])
    } else {
        None
    }
}

fn strip_inline_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut inner = String::new();
            let mut closed = false;
            for c2 in chars.by_ref() {
                if c2 == '>' {
                    closed = true;
                    break;
                }
                inner.push(c2);
            }
            if !closed {
                out.push('<');
                out.push_str(&inner);
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn strip_xml_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        if c == '<' {
            in_tag = true;
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(c);
        }
    }
    out
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn extract_xml_attr(attrs: &str, name: &str) -> Option<String> {
    let pat = format!("{name}=");
    let pos = attrs.find(&pat)?;
    let after = attrs[pos + pat.len()..].trim_start();
    let quote = after.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let inner = &after[1..];
    let end = inner.find(quote)?;
    Some(inner[..end].to_string())
}

fn strip_speaker_prefix(s: &str) -> &str {
    let trimmed = s.trim_start();
    for prefix in ["v1:", "v2:", "v3:", "bg:", "V1:", "V2:", "BG:"] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return rest.trim_start();
        }
    }
    s
}

fn estimate_word_duration(text: &str) -> f32 {
    let chars = text.trim().chars().count().max(1) as f32;
    (0.16 + chars * 0.055).clamp(0.18, 1.4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_enhanced_lrc_with_bilingual_translation() {
        let sample = r#"
[ti:Prism Sky]
[ar:Neon Synth]
[01:05.100]<01:05.100>Drift <01:05.250>through <01:05.550>light<01:06.400>
[01:05.100]漫步星夜之中
[01:07.000]<01:07.000>Echoes <01:07.400>across <01:07.800>the <01:08.100>sky
[01:07.000]回响在无垠天际
"#;
        let lrc = parse_lyrics(sample);
        assert_eq!(lrc.lines.len(), 2);
        let l0 = &lrc.lines[0];
        assert_eq!(l0.text, "Drift through light");
        assert_eq!(l0.translations, vec!["漫步星夜之中".to_string()]);
        assert_eq!(l0.words.len(), 3);
        assert_eq!(l0.words[0].text, "Drift ");
        assert!((l0.words[0].start_sec - 65.10).abs() < 0.01);
        assert!((l0.words[0].end_sec - 65.25).abs() < 0.01);
        assert_eq!(l0.words[2].text, "light");
        assert!((l0.words[2].end_sec - 66.40).abs() < 0.01);

        // At 00:36 (36.0s), must be InstrumentalIntro, NOT Active!
        assert!(matches!(
            lrc.playback_state(36.0),
            Some(LyricPlaybackState::InstrumentalIntro { next_index: 0, .. })
        ));
        assert!(matches!(
            lrc.playback_state(65.30),
            Some(LyricPlaybackState::Active { index: 0, .. })
        ));
    }

    #[test]
    fn parses_yrc_and_qrc_word_timings() {
        let yrc = "[1000,2000](1000,500,0)夜(1500,500,0)色(2000,1000,0)漫过";
        let l = parse_lyrics(yrc);
        assert_eq!(l.lines.len(), 1);
        assert_eq!(l.lines[0].text, "夜色漫过");
        assert_eq!(l.lines[0].words.len(), 3);

        let qrc = "[2000,1800]星(2000,600)光(2600,1200)";
        let l2 = parse_lyrics(qrc);
        assert_eq!(l2.lines.len(), 1);
        assert_eq!(l2.lines[0].text, "星光");
        assert_eq!(l2.lines[0].words.len(), 2);
    }

    #[test]
    fn parses_ttml_word_spans() {
        let ttml = r#"<tt><body><div><p begin="00:01:05.100" end="00:01:06.400"><span begin="00:01:05.100" end="00:01:05.250">Drift </span><span begin="00:01:05.250" end="00:01:05.550">through </span><span begin="00:01:05.550" end="00:01:06.400">light</span></p></div></body></tt>"#;
        let l = parse_lyrics(ttml);
        assert_eq!(l.lines.len(), 1);
        assert_eq!(l.lines[0].text, "Drift through light");
        assert_eq!(l.lines[0].words.len(), 3);
    }
}
