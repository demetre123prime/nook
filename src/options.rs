pub const ROLES: [&str; 9] = [
    "Generalist",
    "Architect",
    "Developer",
    "Debugger",
    "Designer",
    "QA engineer",
    "Researcher",
    "Producer",
    "Critic",
];
pub const WIDGETS: [&str; 8] = [
    "Traffic", "Replies", "Activity", "Timing", "Files", "Project", "Errors", "Memory",
];
pub const FIELDS: [&str; 5] = ["Orbit", "Synapses", "Vortex", "Ribbon", "Constellation"];
pub const THEMES: [&str; 8] = [
    "Mint", "Solar", "Orchid", "Glacier", "Rose", "Lime", "Peach", "Silver",
];
pub const ACCENTS: [u32; 8] = [
    0x7eedc1, 0xffd188, 0xc29aff, 0x7bd4ff, 0xff90b2, 0xc4ee77, 0xffaa78, 0xe4e8f3,
];
pub const PET_NAMES: [&str; 12] = [
    "Mochi", "Pip", "Bean", "Miso", "Peach", "Sunny", "Cloud", "Maple", "Lilac", "Sprout", "Berry",
    "Butter",
];
pub const OPTIONS: [(&str, &[&str]); 11] = [
    ("Lab scene", &FIELDS),
    ("Accent", &THEMES),
    (
        "Room light",
        &[
            "Sunset",
            "Moonlight",
            "Spring",
            "Sepia",
            "Lavender",
            "Custom image",
        ],
    ),
    ("Pet size", &["Classic", "Pocket", "Large"]),
    ("Motion", &["Calm", "Fluid", "Still"]),
    ("Detail", &["Balanced", "Light", "Rich"]),
    ("Chat width", &["Standard", "Compact", "Wide"]),
    ("Pet bubbles", &["Show", "Hide", "Active only"]),
    ("Lab labels", &["Agents", "Off", "Numbers"]),
    ("Speech length", &["Normal", "Short"]),
    ("Startup", &["Last view", "Room", "AI Lab", "Contacts"]),
];
impl Room {
    pub fn option(&self, i: usize) -> usize {
        (self.prefs["options"][OPTIONS[i].0].as_u64().unwrap_or(0) as usize) % OPTIONS[i].1.len()
    }
    pub fn set_option(&mut self, i: usize, value: usize) {
        self.prefs["options"][OPTIONS[i].0] = json!(value)
    }
    pub fn accent(&self) -> u32 {
        ACCENTS[self.option(1)]
    }
    pub fn role(&self, name: &str) -> &'static str {
        ROLES[self.prefs["roles"][name].as_u64().unwrap_or(0) as usize % ROLES.len()]
    }
    pub fn pet(&self, name: &str) -> usize {
        self.prefs["pets"][name]
            .as_u64()
            .map(|v| v as usize % 12)
            .unwrap_or_else(|| self.agents.iter().position(|a| a.name == name).unwrap_or(0) % 12)
    }
    pub fn widget(&self, i: usize) -> usize {
        self.prefs["widgets"][i.to_string()]
            .as_u64()
            .unwrap_or([0, 1, 2, 7][i]) as usize
            % WIDGETS.len()
    }
    pub fn key(&self) -> String {
        let mut key = self.dir.display().to_string();
        if let Some(name) = &self.direct {
            key.push_str("|direct|");
            key.push_str(name)
        }
        key
    }
    pub fn seats(&self) -> Vec<Agent> {
        self.agents
            .iter()
            .filter(|a| self.selected.contains(&a.name))
            .take(6)
            .cloned()
            .collect()
    }
    pub fn page_size(&self) -> usize {
        (if self.side() >= 785 { 3 } else { 2 }) * ((self.h - 222) / 152).clamp(2, 5) as usize
    }
    pub fn order(&self) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.agents.len()).collect();
        order.sort_by_key(|&i| self.prefs["stars"][self.agents[i].name.as_str()] != true);
        order
    }
    pub fn reload_art(&mut self) {
        let art = include_bytes!("../room.bgra");
        self.art = art.to_vec();
        match self.option(2) {
            5 => {
                if let Some(p) = self.prefs["wallpaper"].as_str() {
                    if let Some(bg) = decode_image(p, 400, 300) {
                        self.art[..480000].copy_from_slice(&bg)
                    }
                }
            }
            0 => {}
            v => {
                for px in self.art[..480000].chunks_exact_mut(4) {
                    let (b, g, r) = (px[0] as u16, px[1] as u16, px[2] as u16);
                    let l = (b + g + r) / 3;
                    let c = match v {
                        1 => [r * 3 / 4 + 47, g * 3 / 4 + 8, b * 2 / 3],
                        2 => [b * 3 / 4 + 15, r * 4 / 5 + 21, g * 4 / 5 + 18],
                        3 => [l * 3 / 4, l, l + 25],
                        _ => [r + 15, g * 4 / 5 + 12, b + 32],
                    };
                    for i in 0..3 {
                        px[i] = c[i].min(255) as u8
                    }
                }
            }
        }
        self.icons.clear();
        if let Some(paths) = self.prefs["icons"].as_object() {
            for (name, p) in paths.iter().take(100) {
                if let Some(data) = p.as_str().and_then(|v| decode_image(v, 64, 54)) {
                    self.icons.insert(name.clone(), data);
                }
            }
        }
    }
    pub fn sprite(&self, name: &str) -> &[u8] {
        if let Some(v) = self.icons.get(name) {
            v
        } else {
            let k = 480000 + self.pet(name) * 13824;
            &self.art[k..k + 13824]
        }
    }
    unsafe fn park(&mut self) {
        let key = self.key();
        let draft = read_text(self.input);
        let files = std::mem::take(&mut self.files);
        if !draft.is_empty() || !files.is_empty() {
            self.drafts.insert(key, (draft, files));
        }
    }
    unsafe fn restore(&mut self) {
        let (s, files) = self.drafts.remove(&self.key()).unwrap_or_default();
        self.files = files;
        SetWindowTextW(self.input, wide(&s).as_ptr());
        SendMessageW(
            self.input,
            177,
            s.encode_utf16().count(),
            s.encode_utf16().count() as isize,
        );
    }
    unsafe fn change_thread(&mut self, who: Option<String>) {
        self.park();
        self.save();
        self.direct = who;
        self.build = false;
        self.restore();
        self.load();
        self.status = if self.direct.is_some() {
            "Direct chat • one agent only".into()
        } else {
            "Shared room".into()
        };
    }
    unsafe fn import_art(&self, who: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Picture", &["png", "jpg", "jpeg", "bmp", "webp", "ico"])
                .pick_file()
            {
                let _ = tx.send(Event::Picture(who, path));
            }
        });
    }
    pub unsafe fn extras(&mut self, id: usize) {
        if self.busy && matches!(id,1050|2000..=2499|3000..=3499|4000..=4499|8000..=8099) {
            self.status = "Wait for this turn to finish".into();
            return;
        }
        match id {
            1000..=1003 => {
                self.page = id - 1000;
                self.prefs["page"] = json!(self.page)
            }
            1010 => self.contact_page = self.contact_page.saturating_sub(1),
            1011 => {
                if (self.contact_page + 1) * self.page_size() < self.agents.len() {
                    self.contact_page += 1
                }
            }
            1020 => self.action(12),
            1021 => {
                self.import_art(String::new());
                return;
            }
            1022 => {
                self.prefs["options"] = json!({});
                self.prefs["widgets"] = json!({});
                self.offset = [(0, 0); 6];
                self.reload_art();
                self.resize()
            }
            1023 => {
                self.prefs["options"]["Motion"] = json!(2);
                self.set_option(5, 1);
                self.status = "Still mode • low power".into()
            }
            1050 => self.change_thread(None),
            1060 => {
                PostMessageW(self.hwnd, WM_APP + 9, 0, 0);
                return;
            }
            1051 => {
                self.page = 2;
                self.prefs["page"] = json!(2)
            }
            1100..=1110 => {
                let i = id - 1100;
                self.menu(
                    OPTIONS[i]
                        .1
                        .iter()
                        .enumerate()
                        .map(|(k, s)| (1200 + 20 * i + k, s.to_string(), k == self.option(i)))
                        .collect(),
                );
                return;
            }
            1200..=1419 => {
                let i = (id - 1200) / 20;
                let v = (id - 1200) % 20;
                if i == 2 && v == 5 {
                    self.import_art(String::new());
                    return;
                }
                self.set_option(i, v);
                if i == 2 {
                    self.reload_art()
                }
                if i == 6 {
                    self.resize()
                }
            }
            1500..=1503 => {
                let i = id - 1500;
                self.menu(
                    WIDGETS
                        .iter()
                        .enumerate()
                        .map(|(k, s)| (1510 + i * 10 + k, s.to_string(), self.widget(i) == k))
                        .collect(),
                );
                return;
            }
            1510..=1549 => self.prefs["widgets"][((id - 1510) / 10).to_string()] = json!(id % 10),
            1600..=1604 => self.set_option(0, id - 1600),
            2000..=6499 => {
                let index = id % 500;
                let Some(a) = self.agents.get(index) else {
                    return;
                };
                let name = a.name.clone();
                match id / 500 {
                    4 => {
                        self.action(100 + index);
                        return;
                    }
                    5 => {
                        let star = self.prefs["stars"][&name] != true;
                        self.prefs["stars"][&name] = json!(star)
                    }
                    6 => {
                        self.change_thread(Some(name));
                        SetFocus(self.input);
                    }
                    7 => {
                        self.editing = name;
                        let mut items: Vec<_> = PET_NAMES
                            .iter()
                            .enumerate()
                            .map(|(k, s)| {
                                (
                                    7000 + k,
                                    s.to_string(),
                                    self.pet(&self.editing) == k
                                        && !self.icons.contains_key(&self.editing),
                                )
                            })
                            .collect();
                        items.push((7099, "Import custom icon…".into(), false));
                        self.menu(items);
                        return;
                    }
                    8 => {
                        self.editing = name;
                        self.menu(
                            ROLES
                                .iter()
                                .enumerate()
                                .map(|(k, s)| {
                                    (8000 + k, s.to_string(), self.role(&self.editing) == *s)
                                })
                                .collect(),
                        );
                        return;
                    }
                    9 => {
                        self.menu(vec![
                            (3000 + index, format!("Message {name}"), false),
                            (3500 + index, "Change pet or icon".into(), false),
                            (4000 + index, "Change role".into(), false),
                            (
                                2000 + index,
                                "Toggle seat".into(),
                                self.selected.contains(&name),
                            ),
                        ]);
                        return;
                    }
                    _ => {}
                }
            }
            7000..=7011 => {
                self.prefs["pets"][&self.editing] = json!(id - 7000);
                self.prefs["icons"][&self.editing] = Value::Null;
                self.icons.remove(&self.editing);
            }
            7099 => {
                self.import_art(self.editing.clone());
                return;
            }
            8000..=8008 => self.prefs["roles"][&self.editing] = json!(id - 8000),
            _ => return,
        }
        self.save();
        InvalidateRect(self.hwnd, null(), 0);
    }
}
fn decode_image(p: &str, w: u32, h: u32) -> Option<Vec<u8>> {
    let path = std::path::Path::new(p);
    if !path.is_absolute() || p.starts_with(r"\\") || path.metadata().ok()?.len() > 32 * 1024 * 1024
    {
        return None;
    }
    let mut reader = image::ImageReader::open(path).ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let src = reader.decode().ok()?;
    let mut data = src
        .resize_to_fill(w, h, image::imageops::FilterType::Triangle)
        .into_rgba8()
        .into_raw();
    for px in data.chunks_exact_mut(4) {
        px.swap(0, 2)
    }
    Some(data)
}
