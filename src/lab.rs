use std::f32::consts::TAU;
fn dib(dc: HDC, r: RECT, w: i32, h: i32, data: &[u8]) {
    let mut b = BITMAPINFO::default();
    b.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    b.bmiHeader.biWidth = w;
    b.bmiHeader.biHeight = -h;
    b.bmiHeader.biPlanes = 1;
    b.bmiHeader.biBitCount = 32;
    unsafe {
        StretchDIBits(
            dc,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            0,
            0,
            w,
            h,
            data.as_ptr().cast(),
            &b,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}
struct Ink {
    w: i32,
    h: i32,
    bytes: Vec<u8>,
    seed: u32,
}
impl Ink {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
    fn dot(&mut self, x: i32, y: i32, color: u32, p: f32) {
        if x < 0 || x >= self.w || y < 0 || y >= self.h {
            return;
        }
        let pos = ((y * self.w + x) * 4) as usize;
        for j in 0..3 {
            self.bytes[pos + j] =
                self.bytes[pos + j].saturating_add((((color >> (8 * j)) & 255) as f32 * p) as u8)
        }
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), color: u32, p: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let n = dx.abs().max(dy.abs()).ceil().max(1.) as usize;
        for j in 0..n {
            let k = j as f32 / n as f32;
            let (x, y) = (a.0 + dx * k, a.1 + dy * k);
            let (xi, yi) = (x.floor() as i32, y.floor() as i32);
            let (u, v) = (x - xi as f32, y - yi as f32);
            self.dot(xi, yi, color, p * (1. - u) * (1. - v));
            self.dot(xi + 1, yi, color, p * u * (1. - v));
            self.dot(xi, yi + 1, color, p * (1. - u) * v);
            self.dot(xi + 1, yi + 1, color, p * u * v);
        }
    }
    fn star(&mut self, x: f32, y: f32, c: u32) {
        for i in -4i32..=4 {
            for j in -4i32..=4 {
                self.dot(
                    x as i32 + i,
                    y as i32 + j,
                    c,
                    1.4 / (1. + (i * i + j * j) as f32 * 2.),
                )
            }
        }
    }
    fn field(
        &mut self,
        mode: usize,
        time: f32,
        accent: u32,
        density: usize,
        anchors: &[(f32, f32)],
    ) {
        let (w, h) = (self.w as f32, self.h as f32);
        let (cx, cy) = (w * 0.5, h * 0.5);
        for px in self.bytes.chunks_exact_mut(4) {
            px.copy_from_slice(&[20, 17, 12, 0])
        }
        for i in 0..self.w / 22 {
            for j in 0..self.h / 22 {
                self.dot(11 + i * 22, 11 + j * 22, accent, 0.19)
            }
        }
        let palette = [accent, accent, 0xffcc94, 0xa6caff, accent, 0xf8aeb2];
        for _ in 0..density * 9 {
            let u = self.random() * w;
            let v = self.random() * h;
            let a = self.random();
            self.dot(u as i32, v as i32, accent, a * 0.26)
        }
        let t = time * 0.22;
        match mode {
            0 => {
                for (g, (x, y, r)) in [
                    (0.51, 0.52, 0.453),
                    (0.18, 0.29, 0.19),
                    (0.82, 0.68, 0.257),
                    (0.8, 0.21, 0.117),
                    (0.28, 0.83, 0.136),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = r * h.min(w * 0.76);
                    for k in 0..if g == 0 { density } else { density / 4 } {
                        let (sa, ca) = (self.random() * TAU + t * 0.53).sin_cos();
                        let z = self.random() * 2. - 1.;
                        let d = (1. - z * z).sqrt();
                        let n = (r * 1.15).max(56.) as usize;
                        let phase = self.random() * TAU;
                        let radius = r * (0.96 + self.random() * 0.075);
                        let mut last = None;
                        let c = if g == 0 {
                            palette[k % 6]
                        } else {
                            palette[(g + 2) % 6]
                        };
                        for j in 0..=n {
                            let p = j as f32 / n as f32 * TAU;
                            let (s, b) = p.sin_cos();
                            let f = radius
                                * (1.
                                    + 0.022 * (7. * p + phase + t).sin()
                                    + 0.056 * (3. * p + phase).sin());
                            let v = (
                                x * w + f * (ca * b - sa * s * z),
                                y * h + f * (sa * b + ca * s * z),
                            );
                            if let Some(prev) = last {
                                self.line(
                                    prev,
                                    v,
                                    c,
                                    if k % 13 == 0 { 0.24 } else { 0.091 } * (1. + s * d * 0.6),
                                )
                            }
                            if j == (n as f32 * ((t * 0.2 + phase) % 1.)) as usize {
                                self.star(v.0, v.1, c)
                            }
                            last = Some(v)
                        }
                    }
                }
            }
            1 | 3 => {
                for i in 0..density * 2 {
                    let c = palette[i % 6];
                    let off = self.random() * TAU;
                    let lane = i as f32 / (density * 2) as f32 - 0.5;
                    let l = if anchors.is_empty() {
                        cy
                    } else {
                        anchors[i % anchors.len()].1
                    };
                    let r = if anchors.is_empty() {
                        cy
                    } else {
                        anchors[(i + 1) % anchors.len()].1
                    };
                    let mut last = None;
                    for j in 0..=108 {
                        let u = j as f32 / 108.;
                        let p = u * TAU;
                        let v = if mode == 1 {
                            let s = (u * std::f32::consts::PI).sin();
                            (
                                u * w,
                                l * (1. - u)
                                    + r * u
                                    + s * h * (0.22 * (p + off + t).sin() + lane * 0.63)
                                    + 8. * (off + p * 2.).sin(),
                            )
                        } else {
                            (
                                w * (0.08 + 0.84 * u),
                                cy + h
                                    * ((p * 1.3 + t + lane * 3.).sin()
                                        * (0.32 + lane * 0.15)
                                        * (p * 0.5).sin()
                                        + lane * 0.29
                                        + 0.015 * (off + t).sin()),
                            )
                        };
                        if let Some(prev) = last {
                            self.line(
                                prev,
                                v,
                                if mode == 3 {
                                    if i % 6 == 0 { 0xffebd4 } else { accent }
                                } else {
                                    c
                                },
                                if i % 17 == 0 { 0.41 } else { 0.065 },
                            )
                        }
                        if j == (108. * ((off + t * 0.4) % 1.)) as usize && i % 4 == 0 {
                            self.star(v.0, v.1, c)
                        }
                        last = Some(v)
                    }
                }
            }
            2 => {
                for i in 0..density * 2 {
                    let a = i as f32 * TAU / (density * 2) as f32;
                    let mut last = None;
                    let phase = self.random() * 0.4;
                    for j in 0..=80 {
                        let b = j as f32 / 80. * TAU;
                        let p = a + 0.37 * b + t;
                        let r = 0.68 + 0.28 * (b + phase).cos();
                        let v = (
                            cx + w * 0.41 * r * p.cos(),
                            cy + h * (0.26 * r * p.sin() + 0.21 * (b + phase).sin()),
                        );
                        if let Some(prev) = last {
                            self.line(prev, v, palette[i % 6], 0.12)
                        }
                        if j == ((a + t) % 1. * 80.) as usize {
                            self.star(v.0, v.1, palette[i % 6])
                        }
                        last = Some(v)
                    }
                }
            }
            _ => {
                let mut stars: Vec<(f32, f32)> = vec![];
                for i in 0..density * 3 {
                    let p = self.random() * TAU + t * 0.15;
                    let r = self.random().sqrt();
                    let v = (cx + 0.48 * w * p.cos() * r, cy + h * 0.48 * p.sin() * r);
                    for &b in stars.iter().rev().take(96) {
                        if (v.0 - b.0).powi(2) + (v.1 - b.1).powi(2) < h * h * 0.026 {
                            self.line(b, v, palette[i % 6], 0.18)
                        }
                    }
                    self.star(v.0, v.1, palette[i % 6]);
                    stars.push(v)
                }
            }
        }
    }
}
unsafe fn mono(dc: HDC, r: RECT, s: &str, c: u32) {
    let f = CreateFontW(
        -12,
        0,
        0,
        0,
        500,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Consolas").as_ptr(),
    );
    let old = SelectObject(dc, f);
    SetTextColor(dc, rgb(c));
    SetBkMode(dc, TRANSPARENT as i32);
    let mut r = r;
    let mut buf = wide(s);
    DrawTextW(
        dc,
        buf.as_mut_ptr(),
        -1,
        &mut r,
        DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
fn memory() -> u64 {
    use windows_sys::Win32::System::ProcessStatus::*;
    unsafe {
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size,
        );
        c.PrivateUsage as u64
    }
}
impl Room {
    unsafe fn lab(&mut self, dc: HDC) {
        let w = self.side() - 36;
        let h = self.h;
        let accent = self.accent();
        if self.sample_time.elapsed().as_secs() >= 1 || self.memory_samples.is_empty() {
            self.memory_samples.push_back(memory());
            if self.memory_samples.len() > 26 {
                self.memory_samples.pop_front();
            }
            self.sample_time = Instant::now();
        }
        let team = self.team();
        let n = team.len();
        let mode = self.option(0);
        fill(dc, rect(18, 77, w, h - 94), 0x0c1014, 20);
        mono(dc, rect(34, 82, 170, 32), "NOOK   /   AGENT LAB", accent);
        let step = (w - 174) / 5;
        for (i, m) in FIELDS.iter().enumerate() {
            let xx = 180 + i as i32 * step;
            self.hits.push((1600 + i, rect(xx, 80, step, 36)));
            text(
                dc,
                rect(xx, 80, step, 34),
                m,
                13,
                if mode == i { WHITE } else { MUTED },
                true,
            );
            if mode == i {
                fill(dc, rect(xx + 7, 113, step - 14, 2), accent, 0)
            }
        }
        let y = 120;
        let height = h - 311;
        let width = w.min([646, 440, 960][self.option(5)]);
        let hh = height * width / w;
        let mut ink = Ink {
            w: width,
            h: hh,
            seed: 766,
            bytes: vec![0; (width * hh * 4) as usize],
        };
        let mut points = vec![];
        for j in 0..n {
            let a = TAU * (j as f32 / n as f32 + 0.05);
            let p = if n == 1 {
                (0.5, 0.5)
            } else {
                (0.5 + 0.356 * a.cos(), 0.50 + 0.331 * a.sin())
            };
            points.push((width as f32 * p.0, hh as f32 * p.1));
        }
        let t = if self.option(4) == 2 {
            0.
        } else {
            self.start.elapsed().as_secs_f32()
        };
        ink.field(mode, t, accent, [108, 57, 186][self.option(5)], &points);
        for (j, &p) in points.iter().enumerate() {
            if n > 1 {
                let b = points[(j + 1) % n];
                ink.line(p, b, accent, 0.24);
                if self.busy {
                    let k = t % 1.;
                    ink.star(b.0 * k + p.0 * (1. - k), b.1 * k + p.1 * (1. - k), 0xffffff)
                }
            }
            ink.star(p.0, p.1, accent)
        }
        let clip = CreateRoundRectRgn(24, y, 12 + w, y + height, 16, 16);
        SelectClipRgn(dc, clip);
        dib(dc, rect(24, y, w - 12, height), width, hh, &ink.bytes);
        SelectClipRgn(dc, null_mut());
        DeleteObject(clip);
        mono(
            dc,
            rect(37, y + 6, w - 54, 24),
            &format!(
                "{} SEATED   /   {} DETECTED     +     {}",
                n,
                self.agents.len(),
                if self.busy { "RUNNING" } else { "STANDBY" }
            ),
            accent,
        );
        for (j, a) in team.iter().enumerate() {
            let p = points[j];
            let x = 24 + (p.0 * (w - 12) as f32 / width as f32) as i32;
            let yy = y + (p.1 * height as f32 / hh as f32) as i32;
            let active = self.busy && self.status.starts_with(&a.name);
            let card_w = if self.option(8) == 0 { 126 } else { 34 };
            let card = rect(x - card_w / 2, yy - 18, card_w, 36);
            if self.option(8) != 1 {
                fill(dc, card, if active { accent } else { 0x121c21 }, 12);
                fill(
                    dc,
                    rect(card.left + 7, yy - 4, 8, 8),
                    if active {
                        BG
                    } else {
                        PET[self.pet(&a.name) % 6]
                    },
                    8,
                );
                mono(
                    dc,
                    rect(card.left + 20, yy - 13, card_w - 26, 26),
                    if card_w > 40 {
                        short_name(&a.name)
                    } else {
                        ["1", "2", "3", "4", "5", "6"][j]
                    },
                    if active { BG } else { WHITE },
                );
                self.hits.push((
                    4500 + self
                        .agents
                        .iter()
                        .position(|ag| ag.name == a.name)
                        .unwrap_or(0),
                    card,
                ))
            }
        }
        if team.is_empty() {
            self.button(
                dc,
                1051,
                rect(18 + w / 2 - 91, y + height / 2 - 18, 182, 36),
                "Choose contacts",
                true,
            )
        }
        mono(
            dc,
            rect(35, y + height - 31, w - 37, 26),
            &format!(
                "FIG. 0{}    {}   /   {}",
                mode + 1,
                FIELDS[mode].to_uppercase(),
                if self.busy {
                    &self.status
                } else {
                    "SELECT A NODE FOR OPTIONS"
                }
            ),
            0xb7c7ca,
        );
        let cw = (w - 17) / 4;
        for i in 0..4 {
            let x = 29 + i as i32 * cw;
            let y = h - 180;
            let bw = cw - 6;
            let r = rect(x, y, bw, 151);
            fill(dc, r, 0x171c22, 12);
            self.hits.push((1500 + i, r));
            let k = self.widget(i);
            mono(
                dc,
                rect(x + 10, y + 6, bw - 18, 24),
                &format!("0{} / {}  +", i + 1, WIDGETS[k].to_uppercase()),
                MUTED,
            );
            let replies = self.rows.iter().filter(|v| v["kind"] == "reply").count();
            let errors = self.rows.iter().filter(|v| v["kind"] == "error").count();
            let files: usize = self
                .rows
                .iter()
                .filter_map(|v| v["files"].as_array())
                .map(|a| a.len())
                .sum();
            let latencies: Vec<_> = self
                .rows
                .windows(2)
                .filter(|p| p[1]["kind"] == "reply")
                .map(|p| {
                    p[1]["time"]
                        .as_u64()
                        .unwrap_or(0)
                        .saturating_sub(p[0]["time"].as_u64().unwrap_or(0))
                })
                .collect();
            let mem = memory() as f32 / 1048576.;
            let value = match k {
                0 => format!("{} msgs", self.rows.len()),
                1 => format!("{}", replies),
                2 => format!(
                    "{} turns",
                    self.rows.iter().filter(|v| v["kind"] == "user").count()
                ),
                3 => format!(
                    "{:.1} s",
                    latencies.last().copied().unwrap_or(0) as f32 / 1000.
                ),
                4 => files.to_string(),
                5 => self
                    .dir
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                6 => errors.to_string(),
                _ => format!("{mem:.1} MiB"),
            };
            text(
                dc,
                rect(x + 10, y + 31, bw - 20, 34),
                &value,
                if bw < 150 { 19 } else { 23 },
                WHITE,
                false,
            );
            let label = match k {
                0 => "Chars / msg",
                1 => "By agent",
                2 => "Recent messages",
                3 => "Reply gap",
                4 => "Sent files",
                5 => "Active folder",
                6 => "Failed / stopped",
                _ => "Private • host",
            };
            mono(dc, rect(x + 10, y + 120, bw - 16, 24), label, MUTED);
            if k == 2 {
                for (index, v) in self.rows.iter().rev().take(50).enumerate() {
                    let col = 9 - (index % 10) as i32;
                    let row = (index / 10) as i32;
                    fill(
                        dc,
                        rect(
                            x + 11 + col * ((bw - 22) / 10),
                            y + 110 - row * 9,
                            (bw - 22) / 10 - 3,
                            6,
                        ),
                        match v["kind"].as_str() {
                            Some("user") => 0xe9ae76,
                            Some("reply") => accent,
                            _ => 0xd7626d,
                        },
                        1,
                    )
                }
            } else if k == 5 {
                mono(
                    dc,
                    rect(x + 10, y + 76, bw - 17, 35),
                    if self.build {
                        "BUILD / WRITE"
                    } else {
                        "DISCUSS"
                    },
                    accent,
                )
            } else if k == 7 {
                let vals = self.memory_samples.iter().copied().collect::<Vec<_>>();
                bars(dc, x, y, bw, &vals, accent)
            } else {
                let mut vals = match k {
                    1 => self
                        .agents
                        .iter()
                        .map(|a| {
                            self.rows
                                .iter()
                                .filter(|v| v["name"] == a.name && v["kind"] == "reply")
                                .count() as u64
                        })
                        .filter(|v| *v > 0)
                        .collect::<Vec<_>>(),
                    3 => latencies,
                    _ => self
                        .rows
                        .iter()
                        .map(|v| match k {
                            4 => v["files"].as_array().map_or(0, |v| v.len() as u64),
                            6 => u64::from(v["kind"] == "error"),
                            _ => v["text"].as_str().map_or(0, |s| s.chars().count() as u64),
                        })
                        .collect::<Vec<_>>(),
                };
                if vals.len() > 26 {
                    vals.drain(..vals.len() - 26);
                }
                bars(dc, x, y, bw, &vals, if k == 6 { 0xf79885 } else { accent });
            }
        }
    }
}
unsafe fn bars(dc: HDC, x: i32, y: i32, w: i32, v: &[u64], c: u32) {
    let top = v.iter().copied().max().unwrap_or(0).max(1);
    let n = v.len().clamp(12, 26) as i32;
    let width = w - 20;
    for j in 0..n {
        let h = (v.get(j as usize).copied().unwrap_or(0) as f32 / top as f32 * 42.) as i32;
        let a = x + 10 + width * j / n;
        let b = x + 10 + width * (j + 1) / n;
        fill(
            dc,
            rect(a, y + 115 - h, (b - a - 2).max(1), h + 2),
            if h == 0 { 0x374449 } else { c },
            1,
        );
    }
}
