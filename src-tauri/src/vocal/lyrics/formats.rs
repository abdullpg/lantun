//! Reading timed lyrics: LRC, enhanced LRC and TTML.

use super::*;

// --- LRC parsing ----------------------------------------------------------------------------

/// Parse LRC text (`[mm:ss.xx] line`) into sorted lines. Handles multiple timestamps per line
/// (`[t1][t2]text` — the line repeats at both cues) and skips metadata tags (`[ar:…]`).
/// Timestamped empty lines are kept: they're instrumental gaps the UI can show as such.
pub(super) fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(after) = rest.strip_prefix('[') {
            let Some(end) = after.find(']') else { break };
            match parse_lrc_time(&after[..end]) {
                Some(ms) => {
                    times.push(ms);
                    rest = after[end + 1..].trim_start();
                }
                // Not a timestamp: a metadata tag ([ar:…] — no times yet, line skipped) or
                // bracketed lyric text ("[Chorus]" — keep it as the line's text).
                None => break,
            }
        }
        for &ms in &times {
            out.push(LyricLine::simple(Some(ms), rest.to_owned()));
        }
    }
    out.sort_by_key(|l| l.time_ms);
    out
}

/// `mm:ss`, `mm:ss.xx`, or `mm:ss.xxx` → milliseconds.
pub(super) fn parse_lrc_time(tag: &str) -> Option<u64> {
    let (m, rest) = tag.split_once(':')?;
    let m: u64 = m.trim().parse().ok()?;
    let (s, frac) = match rest.split_once('.') {
        Some((s, f)) => (s, Some(f)),
        None => (rest, None),
    };
    let s: u64 = s.trim().parse().ok()?;
    let ms = match frac {
        Some(f) => {
            let digits: String = f.chars().filter(char::is_ascii_digit).take(3).collect();
            let val: u64 = digits.parse().ok()?;
            match digits.len() {
                1 => val * 100,
                2 => val * 10,
                _ => val,
            }
        }
        None => 0,
    };
    Some((m * 60 + s) * 1000 + ms)
}

pub(super) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// --- TTML / AAML / eLRC Parsing & LRCMux ----------------------------------------------------

pub(super) fn parse_time_val(v: &serde_json::Value) -> Option<u64> {
    if let Some(f) = v.as_f64() {
        if f < 500.0 {
            Some((f * 1000.0) as u64)
        } else {
            Some(f as u64)
        }
    } else if let Some(u) = v.as_u64() {
        if u < 500 {
            Some(u * 1000)
        } else {
            Some(u)
        }
    } else if let Some(s) = v.as_str() {
        if let Ok(f) = s.parse::<f64>() {
            if f < 500.0 {
                Some((f * 1000.0) as u64)
            } else {
                Some(f as u64)
            }
        } else {
            None
        }
    } else {
        None
    }
}

pub(super) fn parse_lrc_or_ttml(text: &str) -> Vec<LyricLine> {
    let trimmed = text.trim();

    // 1. JSON Array / KPOE / LyricsPlus format
    if (trimmed.starts_with('[') || trimmed.starts_with('{'))
        && (trimmed.contains("\"text\"")
            || trimmed.contains("\"time\"")
            || trimmed.contains("\"words\"")
            || trimmed.contains("\"start\"")
            || trimmed.contains("\"startTime\""))
    {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let mut out = Vec::new();
            let arr_opt = val
                .as_array()
                .or_else(|| val.get("lyrics").and_then(|v| v.as_array()))
                .or_else(|| val.get("lines").and_then(|v| v.as_array()))
                .or_else(|| val.get("element").and_then(|v| v.as_array()));
            if let Some(arr) = arr_opt {
                for item in arr {
                    let line_text = item
                        .get("text")
                        .or_else(|| item.get("words"))
                        .or_else(|| item.get("line"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let time_val = item
                        .get("time")
                        .or_else(|| item.get("startTime"))
                        .or_else(|| item.get("start"))
                        .or_else(|| item.get("t"))
                        .and_then(parse_time_val);

                    // Parse inner word array if present
                    let mut words = Vec::new();
                    if let Some(w_arr) = item.get("words").and_then(|v| v.as_array()) {
                        for w in w_arr {
                            let w_text = w
                                .get("text")
                                .or_else(|| w.get("word"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let w_start = w
                                .get("startTime")
                                .or_else(|| w.get("start"))
                                .or_else(|| w.get("time"))
                                .and_then(parse_time_val)
                                .or(time_val);
                            let w_end = w
                                .get("endTime")
                                .or_else(|| w.get("end"))
                                .and_then(parse_time_val)
                                .or_else(|| w_start.map(|s| s + 500));
                            if let (Some(b), Some(e)) = (w_start, w_end) {
                                words.push(LyricWord {
                                    text: w_text,
                                    start_ms: b,
                                    end_ms: e,
                                    bg: false,
                                });
                            }
                        }
                    }

                    if !line_text.is_empty() || time_val.is_some() {
                        out.push(LyricLine {
                            time_ms: time_val,
                            end_time_ms: None,
                            text: line_text,
                            words: if !words.is_empty() { Some(words) } else { None },
                            ..Default::default()
                        });
                    }
                }
                if !out.is_empty() {
                    out.sort_by_key(|l| l.time_ms);
                    return out;
                }
            }
        }
    }

    // 2. TTML / AAML XML
    if trimmed.starts_with('<') || trimmed.contains("<p ") || trimmed.contains("<tt") {
        let ttml_lines = parse_ttml_aaml(trimmed);
        if !ttml_lines.is_empty() {
            return ttml_lines;
        }
    }

    // 3. LRC / eLRC
    parse_elrc(text)
}

/// TTML and Apple Music AAML XML parser
pub(super) fn parse_ttml_aaml(xml: &str) -> Vec<LyricLine> {
    let readings = ttml_transliterations(xml);
    let mut lines = Vec::new();
    let mut pos = 0;
    while let Some(p_start) = xml[pos..].find("<p") {
        let abs_p_start = pos + p_start;
        let Some(p_tag_end) = xml[abs_p_start..].find('>') else {
            break;
        };
        let abs_p_tag_end = abs_p_start + p_tag_end;
        let p_tag_str = &xml[abs_p_start..abs_p_tag_end + 1];

        let Some(p_close) = xml[abs_p_tag_end..].find("</p>") else {
            break;
        };
        let abs_p_close = abs_p_tag_end + p_close;
        let inner_str = &xml[abs_p_tag_end + 1..abs_p_close];

        pos = abs_p_close + 4;

        let line_begin = parse_xml_attr(p_tag_str, "begin").and_then(|s| parse_ttml_time(&s));
        let line_end = parse_xml_attr(p_tag_str, "end").and_then(|s| parse_ttml_time(&s));
        let (full_text, words) = parse_ttml_spans(inner_str, line_begin, line_end);

        if !full_text.is_empty() || line_begin.is_some() {
            let reading = parse_xml_attr(p_tag_str, "itunes:key")
                .and_then(|k| readings.iter().find(|(key, ..)| *key == k))
                // Apple repeats a Latin line verbatim as its own reading.
                .filter(|(_, text, _)| *text != full_text);
            lines.push(LyricLine {
                time_ms: line_begin,
                end_time_ms: line_end,
                text: full_text,
                words,
                romanized: reading.map(|(_, text, _)| text.clone()),
                romanized_words: reading.and_then(|(.., w)| w.clone()),
                ..Default::default()
            });
        }
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

/// The text of one `<p>` (or `<text>`) and its timed `<span>`s. Text between spans, the spaces
/// that separate words, is appended to the word before it. Apple wraps background vocals in a
/// `<span ttm:role="x-bg">` around timed spans of their own, which overlap the lead's.
pub(super) fn parse_ttml_spans(
    inner_str: &str,
    line_begin: Option<u64>,
    line_end: Option<u64>,
) -> (String, Option<Vec<LyricWord>>) {
    let mut words: Vec<LyricWord> = Vec::new();
    let mut span_pos = 0;
    let mut plain_text_buf = String::new();
    // Inside an `x-bg` span: its `</span>` turns up between two words, where it ends.
    let mut in_bg = false;
    // Text on the wrapper before its first word, a `(`, opens the next word, not the lead's.
    let mut prefix = String::new();

    while let Some(s_start) = inner_str[span_pos..].find("<span") {
        let abs_s_start = span_pos + s_start;
        let Some(s_tag_end) = inner_str[abs_s_start..].find('>') else {
            break;
        };
        let abs_s_tag_end = abs_s_start + s_tag_end;
        let s_tag_str = &inner_str[abs_s_start..abs_s_tag_end + 1];

        let between = &inner_str[span_pos..abs_s_start];
        in_bg &= !between.contains("</span>");
        let before = strip_xml_tags(between);
        if !before.is_empty() {
            plain_text_buf.push_str(&before);
            match words.last_mut() {
                Some(last_w) if !in_bg || last_w.bg => last_w.text.push_str(&before),
                _ => prefix.push_str(&before),
            }
        }

        let Some(s_close) = inner_str[abs_s_tag_end..].find("</span>") else {
            break;
        };
        let abs_s_close = abs_s_tag_end + s_close;
        let content = &inner_str[abs_s_tag_end + 1..abs_s_close];
        let bg = in_bg || parse_xml_attr(s_tag_str, "role").as_deref() == Some("x-bg");
        if bg && !in_bg && content.contains("<span") {
            // The wrapper: its words are the spans inside it.
            in_bg = true;
            span_pos = abs_s_tag_end + 1;
            continue;
        }
        let w_text = strip_xml_tags(content);

        let w_begin =
            parse_xml_attr(s_tag_str, "begin").and_then(|s| parse_ttml_time(&s)).or(line_begin);
        let w_end = parse_xml_attr(s_tag_str, "end").and_then(|s| parse_ttml_time(&s)).or(line_end);

        if let (Some(b), Some(e)) = (w_begin, w_end) {
            if !w_text.is_empty() {
                let text = std::mem::take(&mut prefix).trim_start().to_owned() + &w_text;
                words.push(LyricWord { text, start_ms: b, end_ms: e, bg });
            }
        }
        plain_text_buf.push_str(&w_text);
        span_pos = abs_s_close + 7;
    }

    if span_pos < inner_str.len() {
        let rest = strip_xml_tags(&inner_str[span_pos..]);
        plain_text_buf.push_str(&rest);
        // A `)` closing the line's last wrapper.
        if let Some(last_w) = words.last_mut() {
            last_w.text.push_str(rest.trim_end());
        }
    }

    (plain_text_buf.trim().to_string(), (!words.is_empty()).then_some(words))
}

/// Apple's pronunciation lines (#202), keyed by the `itunes:key` of the line they read:
/// `<transliteration xml:lang="ja-Latn"><text for="L1"><span begin=…>yume</span> …</text>`.
/// Human-written and timed to the same syllables as the original, so they beat anything
/// `romanize` can produce. Empty when the TTML has none, which is most of them.
pub(super) fn ttml_transliterations(xml: &str) -> Vec<(String, String, Option<Vec<LyricWord>>)> {
    let Some(start) = xml.find("<transliteration ") else {
        return Vec::new();
    };
    let block = &xml[start..];
    let block = &block[..block.find("</transliteration>").unwrap_or(block.len())];
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(t) = block[pos..].find("<text ") {
        let tag_start = pos + t;
        let Some(tag_len) = block[tag_start..].find('>') else { break };
        let tag_end = tag_start + tag_len;
        let Some(close) = block[tag_end..].find("</text>") else { break };
        let inner = &block[tag_end + 1..tag_end + close];
        pos = tag_end + close;
        if let Some(key) = parse_xml_attr(&block[tag_start..=tag_end], "for") {
            let (text, words) = parse_ttml_spans(inner, None, None);
            if !text.is_empty() {
                out.push((key, text, words));
            }
        }
    }
    out
}

/// Enhanced LRC: `[00:10.50]<00:10.50>Hello <00:11.20>world <00:12.00>`. An inline tag is when the
/// word after it starts, so a word runs to the next tag, and text before the first tag starts with
/// the line. The last word ends at a closing tag when there is one, else at the next line's cue,
/// held to a few seconds so an instrumental break doesn't stretch it across the gap.
pub(super) fn parse_elrc(lrc: &str) -> Vec<LyricLine> {
    /// How long a last word with nothing to end it may run.
    const LAST_WORD_MAX_MS: u64 = 3000;
    let mut lines = parse_lrc(lrc);
    for line in &mut lines {
        let Some(start) = line.time_ms.filter(|_| line.text.contains('<')) else { continue };
        // (start, text) runs, split at every tag that reads as a time.
        let mut runs: Vec<(u64, String)> = vec![(start, String::new())];
        let mut rest = line.text.as_str();
        while let Some(open) = rest.find('<') {
            let run = &mut runs.last_mut().unwrap().1;
            run.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let tag = after.find('>').and_then(|end| Some((end, parse_lrc_time(&after[..end])?)));
            match tag {
                Some((end, ms)) => {
                    runs.push((ms, String::new()));
                    rest = &after[end + 1..];
                }
                None => {
                    run.push('<');
                    rest = after;
                }
            }
        }
        runs.last_mut().unwrap().1.push_str(rest);
        if runs.len() == 1 {
            continue; // no timing tags, just a `<` in the text
        }
        let words: Vec<LyricWord> = runs
            .iter()
            .enumerate()
            .filter(|(_, (_, text))| !text.is_empty())
            .map(|(i, (ms, text))| LyricWord {
                text: text.clone(),
                start_ms: *ms,
                end_ms: runs.get(i + 1).map_or(u64::MAX, |r| r.0),
                bg: false,
            })
            .collect();
        line.text = words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_owned();
        line.words = (!words.is_empty()).then_some(words);
    }
    for i in 0..lines.len() {
        let next = lines.get(i + 1).and_then(|l| l.time_ms).unwrap_or(u64::MAX);
        if let Some(w) = lines[i].words.as_mut().and_then(|w| w.last_mut()) {
            if w.end_ms == u64::MAX {
                w.end_ms = next.min(w.start_ms + LAST_WORD_MAX_MS).max(w.start_ms);
            }
        }
    }
    lines
}

/// LRCMux multiplexer: merges line lyrics with word timing or translations
pub(super) fn lrc_mux(mut primary: Vec<LyricLine>, word_source: Vec<LyricLine>) -> Vec<LyricLine> {
    if word_source.is_empty() {
        return primary;
    }
    for p in &mut primary {
        let Some(p_time) = p.time_ms else {
            continue;
        };
        let best = word_source.iter().find(|ws| {
            if let Some(ws_time) = ws.time_ms {
                (p_time as i64 - ws_time as i64).abs() <= 800
            } else {
                false
            }
        });
        if let Some(ws) = best {
            if p.words.is_none() && ws.words.is_some() {
                p.words = ws.words.clone();
            }
            if p.translation.is_none() && ws.translation.is_some() {
                p.translation = ws.translation.clone();
            }
            if p.end_time_ms.is_none() && ws.end_time_ms.is_some() {
                p.end_time_ms = ws.end_time_ms;
            }
        }
    }
    primary
}

pub(super) fn parse_ttml_time(s: &str) -> Option<u64> {
    let s = s.trim();
    if let Some(rest) = s.strip_suffix("ms") {
        return rest.parse::<u64>().ok();
    }
    if let Some(rest) = s.strip_suffix('s') {
        let secs: f64 = rest.parse().ok()?;
        return Some((secs * 1000.0) as u64);
    }
    if s.contains(':') {
        let parts: Vec<&str> = s.split(':').collect();
        if parts.len() == 3 {
            let h: u64 = parts[0].parse().ok()?;
            let m: u64 = parts[1].parse().ok()?;
            let secs: f64 = parts[2].parse().ok()?;
            return Some((h * 3600 + m * 60) * 1000 + (secs * 1000.0) as u64);
        } else if parts.len() == 2 {
            let m: u64 = parts[0].parse().ok()?;
            let secs: f64 = parts[1].parse().ok()?;
            return Some(m * 60 * 1000 + (secs * 1000.0) as u64);
        }
    }
    let secs: f64 = s.parse().ok()?;
    Some((secs * 1000.0) as u64)
}

pub(super) fn parse_xml_attr(tag: &str, attr: &str) -> Option<String> {
    let pattern = format!("{attr}=\"");
    if let Some(idx) = tag.find(&pattern) {
        let start = idx + pattern.len();
        let end = tag[start..].find('"')?;
        return Some(tag[start..start + end].to_string());
    }
    let pattern_single = format!("{attr}='");
    if let Some(idx) = tag.find(&pattern_single) {
        let start = idx + pattern_single.len();
        let end = tag[start..].find('\'')?;
        return Some(tag[start..start + end].to_string());
    }
    None
}

pub(super) fn strip_xml_tags(s: &str) -> String {
    let mut out = String::new();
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
    decode_xml_entities(&out)
}

/// `&apos;` and friends back into text (#695): Apple's TTML escapes every apostrophe. The five
/// XML names plus numeric references; anything else stays as written.
pub(super) fn decode_xml_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let decoded = rest.bytes().take(11).position(|b| b == b';').and_then(|end| {
            let c = match &rest[1..end] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                n => {
                    let n = n.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, end))
        });
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
