impl Room {
    unsafe fn contacts(&mut self, dc: HDC) {
        let (s, h) = (self.side(), self.h);
        let accent = self.accent();
        text(dc, rect(22, 80, 245, 37), "Contacts", 26, WHITE, false);
        text(
            dc,
            rect(22, 119, s - 40, 24),
            "Choose up to six seats. Click a pet to change its icon or assign a role below.",
            13,
            MUTED,
            false,
        );
        self.button(
            dc,
            1020,
            rect(s - 134, 83, 112, 33),
            if self.scanning {
                "Scanning…"
            } else {
                "Rescan"
            },
            false,
        );
        self.button(dc, 13, rect(s - 265, 83, 123, 33), "Clear seats", false);
        let order = self.order();
        let cap = self.page_size();
        let count = order.len().div_ceil(cap).max(1);
        self.contact_page = self.contact_page.min(count - 1);
        let cols = if s >= 785 { 3 } else { 2 };
        let cw = (s - 30) / cols;
        let ch = ((h - 212) / (cap as i32 / cols)).min(204);
        for (idx, &i) in order
            .iter()
            .skip(self.contact_page * cap)
            .take(cap)
            .enumerate()
        {
            let a = self.agents[i].clone();
            let seated = self.selected.contains(&a.name);
            let star = self.prefs["stars"][&a.name] == true;
            let x = 20 + idx as i32 % cols * cw;
            let y = 152 + idx as i32 / cols * ch;
            let width = cw - 10;
            let bh = ch - 10;
            fill(
                dc,
                rect(x, y, width, bh),
                if seated { 0x30343e } else { 0x272630 },
                22,
            );
            let c = if seated { accent } else { MUTED };
            let bg = if seated { 0x202933 } else { 0x1d1d28 };
            let r = rect(x + 11, y + 11, 59, 55);
            fill(dc, r, bg, 16);
            let mut raw = self.sprite(&a.name).to_vec();
            for px in raw.chunks_exact_mut(4) {
                let alpha = px[3] as u32;
                for k in 0..3 {
                    px[k] = ((px[k] as u32 * alpha + ((bg >> (8 * k)) & 255) * (255 - alpha)) / 255)
                        as u8
                }
            }
            dib(dc, rect(x + 12, y + 14, 57, 48), 64, 54, &raw);
            self.hits.push((3500 + i, r));
            text(
                dc,
                rect(x + 79, y + 10, width - 115, 26),
                &a.name,
                16,
                WHITE,
                false,
            );
            text(
                dc,
                rect(x + 79, y + 35, width - 91, 23),
                &a.info,
                13,
                MUTED,
                false,
            );
            let mark = rect(x + width - 36, y + 6, 32, 32);
            text(
                dc,
                mark,
                if star { "★" } else { "☆" },
                21,
                if star { GOLD } else { MUTED },
                true,
            );
            self.hits.push((2500 + i, mark));
            let role = rect(x + 11, y + 69, width - 22, 25);
            text(
                dc,
                role,
                &format!(
                    "{}  ▾     ·     {}",
                    self.role(&a.name),
                    if a.builder() { "Builder" } else { "Advisor" }
                ),
                13,
                c,
                false,
            );
            self.hits.push((4000 + i, role));
            let bw = (width - 30) / 2;
            self.button(
                dc,
                2000 + i,
                rect(x + 11, y + bh - 43, bw, 32),
                if seated { "✓ Seated" } else { "+ Seat" },
                seated,
            );
            self.button(
                dc,
                3000 + i,
                rect(x + 19 + bw, y + bh - 43, bw, 32),
                "Message",
                false,
            );
        }
        if order.is_empty() {
            text(
                dc,
                rect(30, h / 2, s - 60, 36),
                if self.scanning {
                    "Finding installed agents…"
                } else {
                    "Install or sign in to a supported agent and rescan."
                },
                16,
                WHITE,
                true,
            )
        }
        self.button(dc, 1010, rect(21, h - 55, 70, 33), "←", false);
        self.button(dc, 1011, rect(s - 91, h - 55, 70, 33), "→", false);
        mono(
            dc,
            rect(112, h - 55, s - 210, 32),
            &format!(
                "PAGE {:02} / {:02}     {} DETECTED    •    {} SEATED",
                self.contact_page + 1,
                count,
                order.len(),
                self.seats().len()
            ),
            MUTED,
        )
    }
    unsafe fn style(&mut self, dc: HDC) {
        let s = self.side();
        let h = self.h;
        text(
            dc,
            rect(22, 80, s - 260, 36),
            "Personalize",
            26,
            WHITE,
            false,
        );
        text(
            dc,
            rect(22, 118, s - 42, 25),
            "Saved on this PC. Choose individual pets and upload icons in Contacts.",
            13,
            MUTED,
            false,
        );
        self.button(dc, 1022, rect(s - 130, 81, 108, 34), "Reset style", false);
        self.button(dc, 1023, rect(s - 252, 81, 112, 34), "Low power", false);
        let cw = (s - 33) / 2;
        let ch = ((h - 174) / 6).min(104);
        for i in 0..12 {
            let x = 21 + cw * (i % 2) as i32;
            let y = 155 + ch * (i / 2) as i32;
            let r = rect(x, y, cw - 10, ch - 9);
            fill(dc, r, 0x282833, 18);
            let title = if i == 11 { "Wallpaper" } else { OPTIONS[i].0 };
            let chosen = if i == 11 {
                "Choose picture…"
            } else {
                OPTIONS[i].1[self.option(i)]
            };
            mono(
                dc,
                rect(x + 16, y + 6, cw - 50, 21),
                &title.to_uppercase(),
                MUTED,
            );
            text(
                dc,
                rect(x + 16, y + 23, cw - 74, ch - 35),
                chosen,
                17,
                WHITE,
                false,
            );
            text(
                dc,
                rect(x + cw - 53, y + 6, 31, ch - 21),
                "⌄",
                20,
                self.accent(),
                true,
            );
            if i == 1 {
                for j in 0..8 {
                    let u = x + cw - 174 + j * 15;
                    fill(dc, rect(u, y + ch - 35, 10, 10), ACCENTS[j as usize], 10)
                }
            }
            self.hits.push((if i == 11 { 1021 } else { 1100 + i }, r))
        }
    }
}
impl Room {
    unsafe fn mini(&mut self, dc: HDC) {
        self.hits.clear();
        let (w, h) = (self.w, self.h);
        if w < 310 || h < 140 {
            return;
        }
        let accent = self.accent();
        fill(dc, rect(0, 0, w, h), BG, 0);
        mono(
            dc,
            rect(15, 9, w - 220, 31),
            if self.busy {
                "NOOK  /  RUNNING"
            } else {
                "NOOK  /  STANDBY"
            },
            accent,
        );
        if self.busy {
            self.button(dc, 11, rect(w - 179, 9, 65, 31), "Stop", false)
        }
        self.button(dc, 1060, rect(w - 106, 9, 93, 31), "Expand ↗", true);
        let team = self.team();
        let step = ((w - 28) / team.len().max(1) as i32).min(92);
        if team.is_empty() {
            text(
                dc,
                rect(17, 51, w - 32, 52),
                "Expand to choose a team",
                16,
                MUTED,
                false,
            )
        }
        for (j, a) in team.iter().enumerate() {
            let x = 14 + (w - 28 - team.len() as i32 * step) / 2 + step * j as i32;
            let active = self.busy && self.status.starts_with(&a.name);
            let mut raw = self.sprite(&a.name).to_vec();
            for pixel in raw.chunks_exact_mut(4) {
                let alpha = pixel[3] as u32;
                for k in 0..3 {
                    pixel[k] = ((pixel[k] as u32 * alpha + ((BG >> (8 * k)) & 255) * (255 - alpha))
                        / 255) as u8
                }
            }
            let dy = if active {
                (4. * (self.start.elapsed().as_secs_f32() * 8.).sin()) as i32
            } else {
                0
            };
            dib(dc, rect(x + step / 2 - 27, 45 + dy, 54, 46), 64, 54, &raw);
            text(
                dc,
                rect(x, 91, step - 2, 22),
                short_name(&a.name),
                13,
                if active { accent } else { WHITE },
                true,
            );
        }
        fill(dc, rect(10, 119, w - 20, h - 129), PANEL, 14);
        let message = self.rows.iter().rev().find(|v| v["kind"] != "user");
        let status = if self.busy {
            format!(
                "{}   /   {}s",
                self.status,
                self.turn_started.elapsed().as_secs()
            )
        } else {
            format!(
                "{}   ·   {}",
                self.dir.file_name().unwrap_or_default().to_string_lossy(),
                self.status
            )
        };
        text(dc, rect(22, 122, w - 45, 25), &status, 14, accent, false);
        if let Some(msg) = message {
            let snippet = format!(
                "{}   {}",
                msg["name"].as_str().unwrap_or(""),
                bubble(msg["text"].as_str().unwrap_or(""), 120)
            );
            text(dc, rect(22, 146, w - 43, 26), &snippet, 13, WHITE, false)
        }
    }
}
