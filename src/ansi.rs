use eframe::egui::{text::LayoutJob, Color32, FontId, TextFormat};

/// SGR foreground colors; unsupported terminal controls are stripped.
pub fn layout(text: &str, font: f32, base: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut color = base;
    let mut rest = text;
    while let Some(start) = rest.find('\u{1b}') {
        job.append(
            &rest[..start],
            0.0,
            TextFormat {
                font_id: FontId::monospace(font),
                color,
                ..Default::default()
            },
        );
        rest = &rest[start + 1..];
        if let Some(csi) = rest.strip_prefix('[') {
            if let Some(end) = csi.find(|c: char| ('@'..='~').contains(&c)) {
                if csi.as_bytes()[end] == b'm' {
                    let codes = csi[..end]
                        .split(';')
                        .map(|s| s.parse::<u16>().unwrap_or(0))
                        .collect::<Vec<_>>();
                    let mut i = 0;
                    while i < codes.len() {
                        match codes[i] {
                            0 | 39 => color = base,
                            n @ (30..=37 | 90..=97) => {
                                let palette = [
                                    Color32::BLACK,
                                    Color32::from_rgb(205, 49, 49),
                                    Color32::from_rgb(13, 188, 121),
                                    Color32::from_rgb(229, 229, 16),
                                    Color32::from_rgb(36, 114, 200),
                                    Color32::from_rgb(188, 63, 188),
                                    Color32::from_rgb(17, 168, 205),
                                    Color32::LIGHT_GRAY,
                                ];
                                color = palette[usize::from(if n >= 90 { n - 90 } else { n - 30 })];
                            }
                            38 if codes.get(i + 1) == Some(&2) && codes.len() > i + 4 => {
                                color = Color32::from_rgb(
                                    codes[i + 2].min(255) as u8,
                                    codes[i + 3].min(255) as u8,
                                    codes[i + 4].min(255) as u8,
                                );
                                i += 4;
                            }
                            _ => {}
                        }
                        i += 1;
                    }
                }
                rest = &csi[end + 1..];
            } else {
                rest = "";
            }
        }
    }
    job.append(
        rest,
        0.0,
        TextFormat {
            font_id: FontId::monospace(font),
            color,
            ..Default::default()
        },
    );
    job
}
