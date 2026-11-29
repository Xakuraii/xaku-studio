use crate::database::{SubtitleRecord, SubtitleStyleRecord};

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

fn escape_ass_text(text: &str) -> String {
    text.trim()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('{', "\\{")
        .replace('}', "\\}")
        .replace('\n', "\\N")
}

/// Render UTF-8 SubStation Alpha (`.ass`) content preserving Khmer font & styling for `libass`.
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
        let box_color = hex_to_ass_color("#000000", box_alpha);
        (3, box_color.clone(), box_color, 6.0_f64, 0.0_f64)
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
    let font_size = style.font_size.clamp(10, 140);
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
Style: {style_name},{font},{font_size},{primary},{primary},{outline_color},{back_color},{bold_flag},0,0,0,100,100,0,0,{border_style},{outline_w:.1},{shadow_d:.1},{alignment},32,32,{margin_v},1\n\n\
[Events]\n\
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        font = style.font_family.replace(',', " "),
    );

    for cue in cues {
        let start = format_ass_timestamp(cue.start_ms);
        let end = format_ass_timestamp(cue.end_ms.max(cue.start_ms + 100));
        let line = escape_ass_text(&cue.text);
        out.push_str(&format!(
            "Dialogue: 0,{start},{end},{style_name},,0,0,0,,{line}\n"
        ));
    }

    out
}
