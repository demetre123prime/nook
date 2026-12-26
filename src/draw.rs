use super::*;
const BG: u32 = 0x191820;
const SIDE: u32 = 0x211f2a;
const PANEL: u32 = 0x302e3c;
const WHITE: u32 = 0xfff6eb;
const MUTED: u32 = 0xbcb6c9;
const GOLD: u32 = 0xffd188;
const PET: [u32; 6] = [0x83d5fc, 0xffaf7b, 0xc5a1ff, 0x89e1bd, 0xff95b4, 0xffe182];
pub fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
pub fn inside(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}
pub unsafe fn font(size: i32, bold: bool) -> HFONT {
    CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
    )
}
unsafe fn fill(dc: HDC, r: RECT, color: u32, rad: i32) {
    let b = CreateSolidBrush(rgb(color));
    let old = SelectObject(dc, b);
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, rad, rad);
    SelectObject(dc, old);
    SelectObject(dc, pen);
    DeleteObject(b);
}
unsafe fn text(dc: HDC, r: RECT, s: &str, size: i32, c: u32, center: bool) {
    let f = font(size, size != 13);
    let old = SelectObject(dc, f);
    SetTextColor(dc, rgb(c));
    SetBkMode(dc, TRANSPARENT as i32);
    let mut t = wide(s);
    let mut r = r;
    DrawTextW(
        dc,
        t.as_mut_ptr(),
        -1,
        &mut r,
        DT_SINGLELINE
            | DT_VCENTER
            | DT_NOPREFIX
            | DT_END_ELLIPSIS
            | if center { DT_CENTER } else { 0 },
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
fn bubble(s: &str, n: usize) -> String {
    let clean = s
        .chars()
        .take(240)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if clean.chars().count() > n {
        clean.chars().take(n).collect::<String>() + "…"
    } else {
        clean
    }
}
impl Room {
    unsafe fn button(&mut self, dc: HDC, id: usize, r: RECT, label: &str, active: bool) {
        self.hits.push((id, r));
        fill(dc, r, if active { self.accent() } else { PANEL }, 16);
        text(
            dc,
            rect(r.left + 3, r.top, r.right - r.left - 6, r.bottom - r.top),
            label,
            if label == "Contacts" { 13 } else { 14 },
            if active { BG } else { WHITE },
            true,
        )
    }
    pub unsafe fn paint(&mut self, out: HDC) {
        let (w, h, s) = (self.w, self.h, self.side());
        if self.widget_mode {
            self.mini(out);
            return;
        }
        if w < 500 || h < 300 {
            return;
        }
        let dc = CreateCompatibleDC(out);
        let bmp = CreateCompatibleBitmap(out, w, h);
        let prev = SelectObject(dc, bmp);
        self.hits.clear();
        fill(dc, rect(0, 0, w, h), BG, 0);
        fill(dc, rect(s, 66, w - s, h - 66), SIDE, 0);
        fill(dc, rect(22, 20, 32, 27), self.accent(), 14);
        text(dc, rect(22, 16, 32, 31), "••", 19, BG, true);
        text(dc, rect(65, 0, 102, 65), "Nook", 25, WHITE, false);
        self.button(
            dc,
            1,
            rect(158, 15, 195, 36),
            &format!(
                "▱   {}   ▾",
                self.dir.file_name().unwrap_or_default().to_string_lossy()
            ),
            false,
        );
        self.button(dc, 2, rect(365, 15, 117, 36), "Open folder  ↗", false);
        for (j, name) in ["Room", "AI Lab", "Contacts", "Style"].iter().enumerate() {
            self.button(
                dc,
                1000 + j,
                rect(490 + j as i32 * 74, 15, 71, 36),
                name,
                self.page == j,
            )
        }
        let status = if self.busy {
            format!(
                "{}   /   {} s",
                self.status,
                self.turn_started.elapsed().as_secs()
            )
        } else {
            self.status.clone()
        };
        text(
            dc,
            rect(s + 18, h - 245, w - s - 36, 34),
            &status,
            13,
            self.accent(),
            false,
        );
        self.button(dc, 1060, rect(w - 204, 15, 84, 36), "◫ Widget", false);
        self.button(
            dc,
            3,
            rect(w - 113, 15, 98, 36),
            &format!("Agents  {}", self.agents.len()),
            false,
        );
        let selected = self.team();
        if self.page == 1 {
            self.lab(dc)
        } else if self.page == 2 {
            self.contacts(dc)
        } else if self.page == 3 {
            self.style(dc)
        } else {
            let (x, y, rw, rh) = (18, 81, s - 36, h - 186);
            let n = selected.len();
            let coords: &[(i32, i32)] = match n {
                1 => &[(50, 56)],
                2 => &[(32, 57), (68, 57)],
                3 => &[(24, 57), (76, 57), (50, 49)],
                _ => &[(23, 56), (77, 56), (12, 86), (88, 86), (50, 47), (50, 88)],
            };
            let art = &self.art;
            let mut pixels = art[..480000].to_vec();
            let mut labels = vec![];
            let t = if self.option(4) == 2 {
                0.
            } else {
                self.start.elapsed().as_secs_f32()
            };
            for (j, a) in selected.iter().enumerate() {
                let (cx, cy) = coords[j];
                let cx = cx * 4;
                let cy = cy * 3;
                let working = self.busy && self.status.starts_with(&a.name);
                let bounce = ((t * if working { 10.0 } else { 2.0 } + j as f32).sin()
                    * if working { 5.0 } else { 1.45 }) as i32;
                let scale = [100, 76, 119][self.option(3)];
                let ph = (if n >= 4 { 43 } else { 54 }) * scale / 100 + bounce;
                let pw = (if n >= 4 { 52 } else { 64 }) * scale / 100;
                let i = self.pet(&a.name);
                let art = self.sprite(&a.name);
                for yy in 0..ph {
                    for xx in 0..pw {
                        let src = 4 * ((yy * 54 / ph) * 64 + xx * 64 / pw) as usize;
                        let dst = 4 * ((cy - ph + yy) * 400 + cx - pw / 2 + xx) as usize;
                        let alpha = art[src + 3] as u32;
                        for k in 0..3 {
                            pixels[dst + k] = ((art[src + k] as u32 * alpha
                                + pixels[dst + k] as u32 * (255 - alpha))
                                / 255) as u8;
                        }
                    }
                }
                labels.push((
                    x + cx * rw / 400,
                    y + cy * rh / 300,
                    ph * rh / 300,
                    i % 6,
                    working,
                ))
            }
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = 400;
            bi.bmiHeader.biHeight = -300;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let region = CreateRoundRectRgn(x, y, x + rw + 1, y + rh + 1, 32, 32);
            SelectClipRgn(dc, region);
            StretchDIBits(
                dc,
                x,
                y,
                rw,
                rh,
                0,
                0,
                400,
                300,
                pixels.as_ptr().cast(),
                &bi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            SelectClipRgn(dc, null_mut());
            DeleteObject(region);
            fill(dc, rect(x + 13, y + 14, 120, 30), SIDE, 28);
            text(
                dc,
                rect(x + 13, y + 14, 120, 30),
                &format!("●    {} seated", n),
                14,
                0xa4efce,
                true,
            );
            self.button(dc, 4, rect(x + rw - 51, y + 13, 38, 31), "↺", false);
            if n == 0 {
                fill(dc, rect(s / 2 - 126, y + rh / 2 - 22, 252, 44), SIDE, 20);
                text(
                    dc,
                    rect(s / 2 - 126, y + rh / 2 - 22, 252, 44),
                    if self.scanning {
                        "Finding your agents…"
                    } else {
                        "Choose agents to join the room"
                    },
                    15,
                    WHITE,
                    true,
                )
            }
            for (j, &(cx, cy, ph, i, working)) in labels.iter().enumerate() {
                let a = &selected[j];
                let width = (a.name.chars().count() as i32 * 8 + 24).clamp(72, 155);
                fill(dc, rect(cx - width / 2, cy - 2, width, 24), SIDE, 12);
                text(
                    dc,
                    rect(cx - width / 2 + 4, cy - 2, width - 8, 24),
                    &a.name,
                    14,
                    PET[i],
                    true,
                );
                if self.option(7) == 1 || self.option(7) == 2 && !working {
                    continue;
                }
                let msg = if working {
                    "Working…"
                } else {
                    self.rows
                        .iter()
                        .rev()
                        .find(|v| v["name"] == a.name)
                        .and_then(|v| v["text"].as_str())
                        .unwrap_or("Ready")
                };
                let (dx, dy) = self.offset[j];
                let wobble = if self.wobble.0 == j {
                    let dt = self.wobble.1.elapsed().as_secs_f32();
                    ((dt * 25.).sin() * 17. * (-dt * 5.).exp()) as i32
                } else {
                    0
                };
                let compact =
                    msg.chars().take(14).count() < 14 || self.option(9) == 1 || n >= 4 && rh < 540;
                let bw = (if n >= 4 { rw / 4 - 8 } else { rw / 3 - 8 }).min(if compact {
                    128
                } else {
                    205
                }) + wobble;
                let left = (cx - bw / 2 + dx).clamp(x + 3, x + rw - bw - 3);
                let top = (cy - ph - if compact { 41 } else { 57 } + dy).clamp(y + 4, y + rh - 56);
                let br = rect(left, top, bw, (if compact { 31 } else { 47 }) - wobble / 2);
                fill(dc, br, 0xfff6df, 26);
                let mut pts = [
                    POINT {
                        x: left + bw / 2 - 7,
                        y: br.bottom - 2,
                    },
                    POINT {
                        x: left + bw / 2 + 7,
                        y: br.bottom - 2,
                    },
                    POINT {
                        x: left + bw / 2,
                        y: br.bottom + 7,
                    },
                ];
                let b = CreateSolidBrush(rgb(0xfff6df));
                let ob = SelectObject(dc, b);
                let pen = SelectObject(dc, GetStockObject(NULL_PEN));
                Polygon(dc, pts.as_mut_ptr(), 3);
                SelectObject(dc, ob);
                SelectObject(dc, pen);
                DeleteObject(b);
                self.hits.push((40 + j, br));
                let short = bubble(
                    msg,
                    if compact {
                        12
                    } else {
                        (bw / 7 * 2 - 7).max(10) as usize
                    },
                );
                let mut tr = rect(left + 9, top + 6, bw - 18, 36);
                let f = font(13, false);
                let old = SelectObject(dc, f);
                SetTextColor(dc, rgb(BG));
                let mut buf = wide(&short);
                if !compact && short.chars().count() as i32 * 7 < bw - 18 {
                    tr.top += 8;
                }
                DrawTextW(
                    dc,
                    buf.as_mut_ptr(),
                    -1,
                    &mut tr,
                    DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
                SelectObject(dc, old);
                DeleteObject(f);
            }
            text(
                dc,
                rect(21, h - 94, s - 200, 35),
                "At the table",
                17,
                WHITE,
                false,
            );
            text(
                dc,
                rect(s - 210, h - 94, 190, 35),
                "Drag a speech bubble",
                13,
                MUTED,
                true,
            );
            let cw = (rw / n.max(1) as i32).min(245);
            for (j, a) in selected.iter().enumerate() {
                let r = rect(x + j as i32 * cw, h - 56, cw - 7, 41);
                fill(dc, r, PANEL, 15);
                text(
                    dc,
                    rect(r.left + 5, r.top, cw - 17, 40),
                    short_name(&a.name),
                    14,
                    PET[labels[j].3],
                    true,
                );
                self.hits.push((
                    4500 + self
                        .agents
                        .iter()
                        .position(|v| v.name == a.name)
                        .unwrap_or(0),
                    r,
                ))
            }
        }
        if let Some(who) = self.direct.clone() {
            self.button(dc, 1050, rect(s + 15, 77, 92, 31), "← Room", false);
            text(
                dc,
                rect(s + 116, 72, w - s - 214, 42),
                &who,
                16,
                WHITE,
                false,
            )
        } else {
            text(dc, rect(s + 18, 72, 188, 42), "Room chat", 19, WHITE, false);
            self.button(dc, 1051, rect(w - 193, 77, 95, 31), "Contacts", false);
        }
        self.button(dc, 5, rect(w - 90, 77, 72, 31), "Clear", false);
        let z = w - s - 36;
        if self.rows.is_empty() {
            text(
                dc,
                rect(s + 20, 126, z, 42),
                "What are we making?",
                22,
                WHITE,
                true,
            );
            text(
                dc,
                rect(s + 18, 166, z, 30),
                if self.direct.is_some() {
                    "Direct conversation • only this agent"
                } else {
                    "One message goes to everyone at the table."
                },
                13,
                MUTED,
                true,
            );
            for (j, name) in [
                "Build a Roblox game",
                "Brainstorm together",
                "Find and fix bugs",
            ]
            .iter()
            .enumerate()
            {
                self.button(
                    dc,
                    20 + j,
                    rect(
                        s + 23,
                        (h - 415).clamp(198, 236) + j as i32 * 50,
                        z - 10,
                        42,
                    ),
                    name,
                    false,
                )
            }
        }
        fill(dc, rect(s + 12, h - 207, w - s - 24, 169), 0x2a2935, 22);
        self.button(dc, 6, rect(s + 20, h - 198, 90, 30), "+ Attach", false);
        self.button(dc, 7, rect(s + 117, h - 198, 88, 30), "Load text", false);
        if self.files.is_empty() {
            text(
                dc,
                rect(s + 213, h - 198, w - s - 233, 30),
                &format!("{} characters", GetWindowTextLengthW(self.input)),
                13,
                MUTED,
                true,
            )
        } else {
            self.button(
                dc,
                8,
                rect(s + 214, h - 198, w - s - 236, 30),
                &format!(
                    "{}  ▾",
                    if self.files.len() == 1 {
                        self.files[0]
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string()
                    } else {
                        format!("{} files", self.files.len())
                    }
                ),
                false,
            )
        }
        self.button(
            dc,
            9,
            rect(s + 20, h - 83, 100, 36),
            if self.build {
                "Build   ▾"
            } else {
                "Discuss   ▾"
            },
            false,
        );
        self.button(dc, 10, rect(s + 128, h - 83, 100, 36), "✦  Prompts", false);
        self.button(
            dc,
            11,
            rect(w - 105, h - 83, 85, 36),
            if self.busy { "Stop" } else { "Send  ↑" },
            true,
        );
        let hint = if self.build {
            selected
                .iter()
                .find(|a| a.builder())
                .map(|a| format!("{} can edit this project", a.name))
                .unwrap_or("Select Codex, OpenCode or Claude".into())
        } else {
            "Enter to send   ·   Shift + Enter for a new line".into()
        };
        text(
            dc,
            rect(s + 12, h - 38, w - s - 24, 34),
            &hint,
            13,
            MUTED,
            true,
        );
        BitBlt(out, 0, 0, w, h, dc, 0, 0, SRCCOPY);
        SelectObject(dc, prev);
        DeleteObject(bmp);
        DeleteDC(dc);
    }
}

include!("lab.rs");
include!("panels.rs");

fn short_name(s: &str) -> &str {
    match s {
        "DeepSeek Harness" => "DeepSeek",
        "nemotron-3.5-super-vl" => "Nemotron VL",
        "nemotron-3.5-lightning" => "Nemotron",
        "muse-ember-1.1" => "Muse Ember",
        _ => s,
    }
}
