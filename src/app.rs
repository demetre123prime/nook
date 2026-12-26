use super::*;
pub struct Room {
    pub hwnd: HWND,
    pub input: HWND,
    pub log: HWND,
    pub w: i32,
    pub h: i32,
    pub start: Instant,
    pub agents: Vec<Agent>,
    pub selected: Vec<String>,
    pub status: String,
    pub busy: bool,
    pub build: bool,
    pub scanning: bool,
    pub offset: [(i32, i32); 6],
    pub wobble: (usize, Instant),
    pub drag: Option<(usize, i32, i32)>,
    pub hits: Vec<(usize, RECT)>,
    pub dir: PathBuf,
    pub files: Vec<PathBuf>,
    pub rows: Vec<Value>,
    pub tx: Sender<Event>,
    pub rx: Receiver<Event>,
    pub stop: Stop,
    pub memory_samples: std::collections::VecDeque<u64>,
    pub sample_time: Instant,
    drafts: std::collections::HashMap<String, (String, Vec<PathBuf>)>,
    pub widget_mode: bool,
    pub page: usize,
    pub direct: Option<String>,
    pub contact_page: usize,
    pub art: Vec<u8>,
    pub icons: std::collections::HashMap<String, Vec<u8>>,
    pub editing: String,
    pub turn_started: Instant,
    pub last_paint: Instant,
    pub prefs: Value,
    store: PathBuf,
}
impl Room {
    pub unsafe fn new(hwnd: HWND, input: HWND, log: HWND) -> Self {
        #[cfg(test)]
        let data = tempfile::tempdir().unwrap().keep();
        #[cfg(not(test))]
        let data = folder("APPDATA");
        let store = data.join("NookNative/rooms.json");
        let _ = fs::create_dir_all(store.parent().unwrap());
        let path = if store.exists() {
            store.clone()
        } else {
            data.join("nook/rooms.json")
        };
        let prefs = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or(json!({"rooms":{}}));
        let dir = prefs["dir"]
            .as_str()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .unwrap_or_else(|| folder("USERPROFILE").join("Documents/Nook Projects/Workshop"));
        let _ = fs::create_dir_all(&dir);
        let selected = serde_json::from_value(prefs["team"].clone())
            .unwrap_or_else(|_| vec!["Codex".into(), "OpenCode".into()]);
        let (tx, rx) = std::sync::mpsc::channel();
        let mut a = Self {
            widget_mode: false,
            drafts: Default::default(),
            memory_samples: Default::default(),
            sample_time: Instant::now(),
            page: 1,
            direct: None,
            contact_page: 0,
            art: vec![],
            icons: Default::default(),
            editing: String::new(),
            turn_started: Instant::now(),
            last_paint: Instant::now(),
            hwnd,
            input,
            log,
            w: 0,
            h: 0,
            start: Instant::now(),
            agents: vec![],
            selected,
            status: "Finding agents…".into(),
            busy: false,
            build: false,
            scanning: true,
            offset: [(0, 0); 6],
            wobble: (7, Instant::now()),
            drag: None,
            hits: vec![],
            dir,
            files: vec![],
            rows: vec![],
            tx,
            rx,
            stop: Stop::default(),
            prefs,
            store,
        };
        a.page = match a.option(10) {
            0 => a.prefs["page"].as_u64().unwrap_or(1).min(3) as usize,
            k => k - 1,
        };
        a.offset = serde_json::from_value(a.prefs["bubbles"].clone()).unwrap_or_default();
        a.reload_art();
        a.resize();
        a.load();
        a
    }
    pub fn side(&self) -> i32 {
        self.w - (self.w / [3, 4, 2][self.option(6)]).clamp(361, 620.min((self.w - 580).max(361)))
    }
    pub fn team(&self) -> Vec<Agent> {
        self.agents
            .iter()
            .filter(|a| {
                self.direct
                    .as_ref()
                    .map_or_else(|| self.selected.contains(&a.name), |v| v == &a.name)
            })
            .take(6)
            .map(|v| {
                let mut a = v.clone();
                a.role = self.role(&a.name).into();
                a
            })
            .collect()
    }
    pub unsafe fn resize(&mut self) {
        let mut r = RECT::default();
        GetClientRect(self.hwnd, &mut r);
        self.w = r.right;
        self.h = r.bottom;
        if self.widget_mode || self.w < 500 {
            return;
        }
        let s = self.side();
        MoveWindow(
            self.log,
            s + 20,
            120,
            self.w - s - 40,
            (self.h - 369).max(1),
            1,
        );
        MoveWindow(self.input, s + 22, self.h - 157, self.w - s - 44, 66, 1);
        InvalidateRect(self.hwnd, null(), 0);
    }
    pub fn save(&mut self) {
        self.prefs["bubbles"] = json!(self.offset);
        self.prefs["dir"] = json!(self.dir);
        self.prefs["team"] = json!(self.selected);
        let key = self.key();
        self.prefs["rooms"][key] = json!(self.rows);
        let tmp = self.store.with_extension("tmp");
        if fs::write(&tmp, self.prefs.to_string())
            .and_then(|_| fs::rename(&tmp, &self.store))
            .is_err()
        {
            self.status = "Cannot save history".into()
        }
    }
    unsafe fn load(&mut self) {
        self.rows =
            serde_json::from_value(self.prefs["rooms"][self.key()].clone()).unwrap_or_default();
        self.refresh();
    }
    pub unsafe fn refresh(&self) {
        let mut content = String::new();
        for r in &self.rows {
            let s = r["text"].as_str().unwrap_or_default();
            let name = r["name"].as_str().unwrap_or("Room");
            content.push_str(&format!("{}\r\n", name));
            if let Some(files) = r["files"].as_array() {
                for f in files {
                    content.push_str(&format!("▧  {}\r\n", f["name"].as_str().unwrap_or("File")))
                }
            }
            let part = s
                .chars()
                .take(if r["kind"] == "user" { 6000 } else { 100000 })
                .collect::<String>();
            content.push_str(&part.replace("\r\n", "\n").replace('\n', "\r\n"));
            if part.len() < s.len() {
                content.push_str("…  [preview]")
            }
            content.push_str("\r\n\r\n");
        }
        SetWindowTextW(self.log, wide(&content).as_ptr());
        let n = GetWindowTextLengthW(self.log);
        SendMessageW(self.log, 177, n as usize, n as isize);
        SendMessageW(self.log, 183, 0, 0);
        ShowWindow(
            self.log,
            if self.rows.is_empty() || self.widget_mode {
                SW_HIDE
            } else {
                SW_SHOWNA
            },
        );
        SendMessageW(self.log, WM_VSCROLL, 7, 0);
    }
    unsafe fn push(&mut self, r: Value) {
        self.rows.push(r);
        if self.rows.len() > 250 {
            self.rows.remove(0);
        }
        self.refresh();
        self.save()
    }
    pub unsafe fn events(&mut self) {
        while let Ok(e) = self.rx.try_recv() {
            InvalidateRect(self.hwnd, null(), 0);
            match e {
                Event::Picture(name, path) => {
                    let p = path.to_string_lossy().to_string();
                    let bg = name.is_empty();
                    let (w, h) = if bg { (400, 300) } else { (64, 54) };
                    if decode_image(&p, w, h).is_some() {
                        if bg {
                            self.prefs["wallpaper"] = json!(p);
                            self.set_option(2, 5)
                        } else {
                            self.prefs["icons"][name] = json!(p)
                        }
                        self.reload_art();
                        self.save()
                    } else {
                        self.status = "Use a local image under 32 MB and 8192 px".into()
                    }
                }
                Event::Agents(v, done) => {
                    self.agents = v;
                    self.scanning = !done;
                    if !self.busy {
                        self.status = if done {
                            format!(
                                "{} seated   ·   {} detected",
                                self.team().len(),
                                self.agents.len()
                            )
                        } else {
                            "Checking models…".into()
                        }
                    }
                }
                Event::Row(r) => self.push(r),
                Event::Status(s) => self.status = s,
                Event::Done => {
                    self.busy = false;
                    self.status = format!("Finished in {} s", self.turn_started.elapsed().as_secs())
                }
                Event::Files(files) => {
                    for f in files {
                        if f.is_file() && !self.files.contains(&f) {
                            self.files.push(f)
                        }
                    }
                    self.status = format!(
                        "{} attached • text and visuals may be shared",
                        self.files.len()
                    )
                }
                Event::Text(text) => {
                    SendMessageW(self.input, 194, 1, wide(&text).as_ptr() as isize);
                    SetFocus(self.input);
                }
                Event::Folder(p) => {
                    if !self.busy {
                        self.park();
                        self.dir = p;
                        self.restore();
                        self.load();
                        self.save()
                    }
                }
            }
        }
    }
    unsafe fn send(&mut self) {
        if self.busy {
            self.stop.store(true, Ordering::Relaxed);
            self.status = "Stopping…".into();
            return;
        }
        let team = self.team();
        if team.is_empty() || self.build && !team.iter().any(Agent::builder) {
            self.status = "Choose agents and a compatible builder".into();
            return;
        }
        if self.scanning && team.iter().any(|a| a.name == "OpenCode") {
            self.status = "Checking OpenCode model. Send when ready.".into();
            return;
        }
        let mut prompt = redact(&read_text(self.input));
        if prompt.trim().is_empty() {
            if self.files.is_empty() {
                return;
            }
            prompt = "Describe the attachments you can access.".into()
        }
        if self.files.iter().any(|p| !p.is_file()) {
            self.status = "Missing attachment. Check files.".into();
            return;
        }
        let mut past = String::new();
        for v in self.rows.iter().rev().filter(|v| v["kind"] != "error") {
            let tail = v["text"]
                .as_str()
                .unwrap_or("")
                .chars()
                .rev()
                .take(5500)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<String>();
            past = format!("{}: {}\n{}", v["name"], tail, past);
            if past.len() > 5500 {
                break;
            }
        }
        let files = std::mem::take(&mut self.files);
        let mut msg = row("You", &prompt, "user");
        msg["files"] = json!(
            files
                .iter()
                .map(
                    |f| json!({"name":f.file_name().unwrap_or_default().to_string_lossy(),"path":f})
                )
                .collect::<Vec<_>>()
        );
        self.push(msg);
        SetWindowTextW(self.input, wide("").as_ptr());
        self.busy = true;
        self.stop = Stop::default();
        self.status = "Starting…".into();
        self.turn_started = Instant::now();
        let job = Job {
            team,
            dir: self.dir.clone(),
            prompt,
            past: redact(&past),
            files,
            build: self.build,
            stop: self.stop.clone(),
            tx: self.tx.clone(),
        };
        let alerts = self.tx.clone();
        thread::spawn(move || {
            if std::panic::catch_unwind(move || job.run()).is_err() {
                let _ = alerts.send(Event::Row(row("Room", "Agent interrupted.", "error")));
                let _ = alerts.send(Event::Done);
            }
        });
    }
    pub unsafe fn action(&mut self, id: usize) {
        if id >= 1000 {
            self.extras(id);
            return;
        }
        if self.busy && !matches!(id, 2 | 4 | 6 | 7 | 8 | 11 | 500..=999) {
            return;
        }
        let tx = self.tx.clone();
        match id {
            1 | 6 | 7 => {
                thread::spawn(move || {
                    let fd = rfd::FileDialog::new();
                    match id {
                        1 => {
                            if let Some(dir) = fd.pick_folder() {
                                let _ = tx.send(Event::Folder(dir));
                            }
                        }
                        6 => {
                            if let Some(files) = fd.pick_files() {
                                let _ = tx.send(Event::Files(files));
                            }
                        }
                        _ => {
                            if let Some(path) = fd.pick_file() {
                                let e = match fs::read_to_string(path) {
                                    Ok(s) => Event::Text(s),
                                    Err(_) => Event::Status("Choose a UTF-8 text file.".into()),
                                };
                                let _ = tx.send(e);
                            }
                        }
                    }
                });
            }
            2 => {
                ShellExecuteW(
                    self.hwnd,
                    wide("open").as_ptr(),
                    wide(&self.dir.to_string_lossy()).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
            }
            3 => {
                let mut items: Vec<_> = self
                    .agents
                    .iter()
                    .enumerate()
                    .map(|(i, a)| {
                        (
                            100 + i,
                            format!("{}     {}", a.name, a.info),
                            self.selected.contains(&a.name),
                        )
                    })
                    .collect();
                items.push((12, "Scan again".into(), false));
                items.push((13, "Deselect everyone".into(), false));
                self.menu(items)
            }
            4 => {
                self.offset = [(0, 0); 6];
                self.save()
            }
            5 => {
                if MessageBoxW(
                    self.hwnd,
                    wide("Clear this project's native chat history?").as_ptr(),
                    wide("Nook").as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
                {
                    self.rows.clear();
                    self.refresh();
                    self.save();
                }
            }
            8 => self.menu(
                self.files
                    .iter()
                    .enumerate()
                    .take(500)
                    .map(|(i, f)| {
                        (
                            500 + i,
                            format!(
                                "Remove  {}",
                                f.file_name().unwrap_or_default().to_string_lossy()
                            ),
                            false,
                        )
                    })
                    .collect(),
            ),
            9 => self.menu(vec![
                (14, "Discuss".into(), !self.build),
                (15, "Build — edit project".into(), self.build),
            ]),
            10 => self.menu(vec![
                (20, "Build a Roblox game".into(), false),
                (21, "Brainstorm together".into(), false),
                (22, "Find and fix bugs".into(), false),
                (23, "Reuse last prompt".into(), false),
                (24, "Save editor as a preset".into(), false),
                (25, "Insert saved preset".into(), false),
                (26, "Review architecture".into(), false),
                (27, "Design a test plan".into(), false),
                (28, "Optimize performance".into(), false),
                (29, "Explain this project".into(), false),
            ]),
            11 => self.send(),
            12 => {
                if !self.scanning {
                    self.scanning = true;
                    self.status = "Scanning…".into();
                    scan(tx)
                }
            }
            13 => {
                self.selected.clear();
                self.save()
            }
            14 | 15 => self.build = id == 15,
            24 => {
                let p = read_text(self.input);
                if p.trim().is_empty() {
                    self.status = "Write a prompt first".into()
                } else {
                    self.prefs["preset"] = json!(redact(&p));
                    self.save();
                    self.status = "Preset saved on this PC".into()
                }
            }
            25..=29 => {
                let s = match id {
                    25 => self.prefs["preset"].as_str().unwrap_or(""),
                    26 => {
                        "Review this architecture. Identify the biggest tradeoffs and propose a simpler approach."
                    }
                    27 => "Design a practical test plan including edge cases and failure recovery.",
                    28 => {
                        "Measure performance, prioritize bottlenecks and make small verifiable improvements."
                    }
                    _ => "Explain the purpose, structure, and main workflows of this project.",
                };
                if s.is_empty() {
                    self.status = "Save an editor preset first".into()
                } else {
                    SendMessageW(self.input, 194, 1, wide(s).as_ptr() as isize);
                    SetFocus(self.input);
                }
            }
            20..=23 => {
                let text = match id {
                    20 => {
                        "Create a playable Roblox obstacle course with checkpoints, coins and a timer. Build the Luau project and explain how to run it."
                    }
                    21 => {
                        "Pitch three unusual game ideas, challenge each other and pick the strongest."
                    }
                    22 => "Review the project, reproduce bugs, fix them and run tests.",
                    _ => self
                        .rows
                        .iter()
                        .rev()
                        .find(|r| r["kind"] == "user")
                        .and_then(|r| r["text"].as_str())
                        .unwrap_or(""),
                };
                if id != 23 {
                    self.build = id != 21
                }
                SendMessageW(self.input, 194, 1, wide(text).as_ptr() as isize);
                SetFocus(self.input);
            }
            100..=499 => {
                if let Some(a) = self.agents.get(id - 100) {
                    if self.selected.contains(&a.name) {
                        self.selected.retain(|n| n != &a.name)
                    } else if self.seats().len() < 6 {
                        self.selected.push(a.name.clone())
                    } else {
                        self.status = "Six seats full. Deselect someone first.".into();
                        return;
                    }
                    self.status = format!(
                        "{} seated • selected agents receive recent chat",
                        self.team().len()
                    );
                    self.save();
                }
            }
            500..=999 => {
                if id - 500 < self.files.len() {
                    self.files.remove(id - 500);
                    self.status = format!("{} attached", self.files.len())
                }
            }
            _ => {}
        }
        InvalidateRect(self.hwnd, null(), 0);
    }
    unsafe fn menu(&mut self, items: Vec<(usize, String, bool)>) {
        let m = CreatePopupMenu();
        for (i, s, on) in items {
            AppendMenuW(
                m,
                if on { MF_CHECKED } else { MF_STRING },
                i,
                wide(&s.replace('&', "&&")).as_ptr(),
            );
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        let cmd = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            self.hwnd,
            null(),
        );
        DestroyMenu(m);
        if cmd > 0 {
            self.action(cmd as usize)
        }
    }
}

include!("options.rs");
