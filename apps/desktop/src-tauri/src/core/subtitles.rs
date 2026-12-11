use serde::{Deserialize, Serialize};

use crate::database::{SubtitleRecord, SubtitleStyleRecord};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KhmerFontInfo {
    pub family: String,
    pub filename: String,
    pub path: String,
}

/// Enumerate installed Khmer-capable fonts from Windows Fonts directory cleanly.
pub fn list_system_khmer_fonts() -> Vec<KhmerFontInfo> {
    let mut fonts = Vec::new();
    let known = [
        ("Noto Sans Khmer", "NotoSansKhmer"),
        ("Battambang", "Battambang"),
        ("Hanuman", "Hanuman"),
        ("Khmer OS", "KhmerOS"),
        ("Khmer OS Battambang", "KhmerOSbattambang"),
        ("Khmer OS Siemreap", "KhmerOSsiemreap"),
        ("Khmer OS Content", "KhmerOScontent"),
        ("Siemreap", "Siemreap"),
        ("Suwannaphum", "Suwannaphum"),
        ("Moul", "Moul"),
    ];
    let dir = std::path::Path::new("C:\\Windows\\Fonts");
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().into_owned();
            let lower = fname.to_ascii_lowercase();
            if !(lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".ttc")) {
                continue;
            }
            for (family, prefix) in &known {
                if lower.starts_with(&prefix.to_ascii_lowercase())
                    || lower.contains("khmer") && *family == "Khmer OS"
                {
                    if !fonts.iter().any(|f: &KhmerFontInfo| f.filename == fname) {
                        fonts.push(KhmerFontInfo {
                            family: (*family).to_string(),
                            filename: fname.clone(),
                            path: entry.path().to_string_lossy().into_owned(),
                        });
                    }
                    break;
                }
            }
        }
    }
    fonts.sort_by(|a, b| a.family.cmp(&b.family));
    fonts
}

/// Break Khmer text cleanly at ZWSP (`\u{200B}`) or whitespace boundaries without splitting consonant clusters.
pub fn wrap_khmer_text(text: &str, max_chars_per_line: usize) -> String {
    if max_chars_per_line < 12 {
        return text.trim().to_string();
    }
    let mut lines = Vec::new();
    for para in text.trim().replace("\r\n", "\n").split('\n') {
        let chars: Vec<char> = para.chars().collect();
        if chars.len() <= max_chars_per_line {
            lines.push(para.to_string());
            continue;
        }
        let mut current = String::new();
        let mut cur_len = 0usize;
        let mut token = String::new();
        let mut tok_len = 0usize;
        for ch in chars {
            token.push(ch);
            tok_len += 1;
            if ch == ' ' || ch == '\u{200B}' {
                if cur_len + tok_len > max_chars_per_line && cur_len > 0 {
                    lines.push(current.trim_end().to_string());
                    current.clear();
                    cur_len = 0;
                }
                current.push_str(&token);
                cur_len += tok_len;
                token.clear();
                tok_len = 0;
            }
        }
        if !token.is_empty() {
            if cur_len + tok_len > max_chars_per_line && cur_len > 0 {
                lines.push(current.trim_end().to_string());
                current = token;
            } else {
                current.push_str(&token);
            }
        }
        if !current.trim().is_empty() {
            lines.push(current.trim_end().to_string());
        }
    }
    lines.join("\n")
}

/// Format milliseconds as SRT timestamp `HH:MM:SS,mmm`.
pub fn format_srt_timestamp(ms: i64) -> String {
    let clamped = ms.max(0);
    let hours = clamped / 3_600_000;
    let minutes = (clamped % 3_600_000) / 60_000;
    let seconds = (clamped % 60_000) / 1_000;
    let millis = clamped % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02},{millis:03}")
}

/// Format milliseconds as WebVTT timestamp `HH:MM:SS.mmm`.
pub fn format_vtt_timestamp(ms: i64) -> String {
    let clamped = ms.max(0);
    let hours = clamped / 3_600_000;
    let minutes = (clamped % 3_600_000) / 60_000;
    let seconds = (clamped % 60_000) / 1_000;
    let millis = clamped % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}

/// Format milliseconds as ASS timestamp `H:MM:SS.cc`.
pub fn format_ass_timestamp(ms: i64) -> String {
    let clamped = ms.max(0);
    let hours = clamped / 3_600_000;
    let minutes = (clamped % 3_600_000) / 60_000;
    let seconds = (clamped % 60_000) / 1_000;
    let centis = (clamped % 1_000) / 10;
    format!("{hours}:{minutes:02}:{seconds:02}.{centis:02}")
}

/// Convert CSS `#RRGGBB` + transparency alpha (`00` opaque .. `FF` transparent) to ASS `&HAABBGGRR`.
pub fn hex_to_ass_color(hex: &str, ass_alpha: u8) -> String {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return format!("&H{ass_alpha:02X}{b:02X}{g:02X}{r:02X}");
        }
    }
    format!("&H{ass_alpha:02X}FFFFFF")
}

/// Render UTF-8 SubRip (`.srt`) subtitle file content.
pub fn generate_srt(cues: &[SubtitleRecord]) -> String {
    let mut out = String::new();
    for (idx, cue) in cues.iter().enumerate() {
        let start = format_srt_timestamp(cue.start_ms);
        let end = format_srt_timestamp(cue.end_ms.max(cue.start_ms + 100));
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(&format!("{}\n{} --> {}\n{}\n", idx + 1, start, end, cue.text.trim()));
    }
    out
}

/// Render UTF-8 WebVTT (`.vtt`) subtitle file content.
pub fn generate_vtt(cues: &[SubtitleRecord]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for (idx, cue) in cues.iter().enumerate() {
        let start = format_vtt_timestamp(cue.start_ms);
        let end = format_vtt_timestamp(cue.end_ms.max(cue.start_ms + 100));
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx + 1,
            start,
            end,
            cue.text.trim()
        ));
    }
    out
}

fn escape_ass_text(text: &str, max_line_chars: i64) -> String {
    let wrapped = if max_line_chars >= 14 {
        wrap_khmer_text(text, max_line_chars as usize)
    } else {
        text.trim().replace("\r\n", "\n").replace('\r', "\n")
    };
    wrapped
        .replace('{', "\\{")
        .replace('}', "\\}")
        .replace('\n', "\\N")
}

/// Render UTF-8 SubStation Alpha (`.ass`) content preserving Khmer font, margins, & styling for `libass`.
pub fn generate_ass(
    cues: &[SubtitleRecord],
    style: &SubtitleStyleRecord,
    play_res_x: i64,
    play_res_y: i64,
) -> String {
    let rx = play_res_x.max(320);
    let ry = play_res_y.max(240);
    let bold_flag = if style.font_weight >= 600 { -1 } else { 0 };
    let primary = hex_to_ass_color(&style.text_color, 0x00);

    let bg_opacity = style.bg_opacity.clamp(0.0, 1.0);
    let (border_style, outline_color, back_color, outline_w, shadow_d) = if bg_opacity >= 0.15 {
        let box_alpha = ((1.0 - bg_opacity) * 255.0).round() as u8;
        let box_hex = if style.bg_color.trim().is_empty() {
            "#000000"
        } else {
            style.bg_color.as_str()
        };
        let box_color = hex_to_ass_color(box_hex, box_alpha);
        (3, box_color.clone(), box_color, 6.0_f64, style.shadow_depth.clamp(0.0, 4.0))
    } else {
        (
            1,
            hex_to_ass_color(&style.outline_color, 0x00),
            hex_to_ass_color(&style.shadow_color, 0x40),
            style.outline_width.clamp(0.0, 8.0),
            style.shadow_depth.clamp(0.0, 8.0),
        )
    };

    let alignment = match style.alignment {
        1..=9 => style.alignment,
        _ => 2,
    };
    let margin_v = style.margin_v.clamp(0, 400);
    let margin_l = style.margin_l.clamp(8, 300);
    let margin_r = style.margin_r.clamp(8, 300);
    let line_spacing = style.line_spacing.clamp(0.0, 24.0);
    let font_size = style.font_size.clamp(10, 140);
    let max_chars = style.max_chars_per_line.clamp(14, 120);
    let style_name = style.name.replace(',', " ");

    let mut out = format!(
        "[Script Info]\n\
ScriptType: v4.00+\n\
Title: XakuStudio Khmer Subtitles\n\
PlayResX: {rx}\n\
PlayResY: {ry}\n\
WrapStyle: 0\n\
ScaledBorderAndShadow: yes\n\n\
[V4+ Styles]\n\
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
Style: {style_name},{font},{font_size},{primary},{primary},{outline_color},{back_color},{bold_flag},0,0,0,100,100,{line_spacing:.1},0,{border_style},{outline_w:.1},{shadow_d:.1},{alignment},{margin_l},{margin_r},{margin_v},1\n\n\
[Events]\n\
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        font = style.font_family.replace(',', " "),
    );

    for cue in cues {
        let start = format_ass_timestamp(cue.start_ms);
        let end = format_ass_timestamp(cue.end_ms.max(cue.start_ms + 100));
        let line = escape_ass_text(&cue.text, max_chars);
        out.push_str(&format!(
            "Dialogue: 0,{start},{end},{style_name},,0,0,0,,{line}\n"
        ));
    }

    out
}

fn parse_ts_ms(raw: &str) -> Option<i64> {
    let clean = raw.trim().replace(',', ".");
    let parts: Vec<&str> = clean.split(':').collect();
    if parts.len() == 3 {
        let h: i64 = parts[0].trim().parse().ok()?;
        let m: i64 = parts[1].trim().parse().ok()?;
        let mut s_parts = parts[2].split('.');
        let s: i64 = s_parts.next()?.trim().parse().ok()?;
        let ms_str = s_parts.next().unwrap_or("0").trim();
        let mut padded = ms_str.to_string();
        while padded.len() < 3 {
            padded.push('0');
        }
        let ms: i64 = padded[..3].parse().unwrap_or(0);
        return Some(h * 3_600_000 + m * 60_000 + s * 1000 + ms);
    }
    if parts.len() == 2 {
        let m: i64 = parts[0].trim().parse().ok()?;
        let mut s_parts = parts[1].split('.');
        let s: i64 = s_parts.next()?.trim().parse().ok()?;
        let ms_str = s_parts.next().unwrap_or("0").trim();
        let mut padded = ms_str.to_string();
        while padded.len() < 3 {
            padded.push('0');
        }
        let ms: i64 = padded[..3].parse().unwrap_or(0);
        return Some(m * 60_000 + s * 1000 + ms);
    }
    None
}

/// Parse `.srt`, `.vtt`, or `.ass` subtitle text into `(start_ms, end_ms, text)` cues.
pub fn parse_subtitle_content(format: &str, content: &str) -> Result<Vec<(i64, i64, String)>, String> {
    let fmt = format.trim().to_ascii_lowercase();
    let norm = content.replace("\r\n", "\n");
    let mut cues = Vec::new();
    match fmt.as_str() {
        "srt" | "vtt" => {
            for block in norm.split("\n\n") {
                let lines: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                if let Some((idx, arrow)) = lines
                    .iter()
                    .enumerate()
                    .find_map(|(i, l)| l.contains("-->").then_some((i, *l)))
                {
                    let mut parts = arrow.split("-->");
                    if let (Some(s), Some(e)) = (
                        parts.next().and_then(parse_ts_ms),
                        parts
                            .next()
                            .and_then(|r| r.split_whitespace().next())
                            .and_then(parse_ts_ms),
                    ) {
                        let txt = lines[idx + 1..].join("\n").trim().to_string();
                        if !txt.is_empty() {
                            cues.push((s.max(0), e.max(s + 100), txt));
                        }
                    }
                }
            }
        }
        "ass" | "ssa" => {
            for line in norm.lines() {
                if let Some(rest) = line.strip_prefix("Dialogue:") {
                    let cols: Vec<&str> = rest.splitn(10, ',').collect();
                    if cols.len() >= 10 {
                        if let (Some(s), Some(e)) = (parse_ts_ms(cols[1]), parse_ts_ms(cols[2])) {
                            let clean_txt = cols[9].replace("\\N", "\n").replace("\\n", "\n").trim().to_string();
                            if !clean_txt.is_empty() {
                                cues.push((s.max(0), e.max(s + 100), clean_txt));
                            }
                        }
                    }
                }
            }
        }
        other => return Err(format!("Unsupported subtitle format '{other}' (expected srt, vtt, ass)")),
    }
    Ok(cues)
}
