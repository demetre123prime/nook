pub fn scan(tx: Sender<Event>) {
    thread::spawn(move || {
        let mut list = vec![];
        let home = folder("USERPROFILE");
        let stop = Stop::default();
        for [name, id, args] in [
            ["Codex", "codex", ""],
            ["OpenCode", "opencode", ""],
            ["Claude", "claude", ""],
            ["DeepSeek Harness", "dsh", "headless -"],
            ["Copilot", "copilot", "-s --no-ask-user -p"],
            ["Qwen", "qwen", "-p"],
            ["Gemini", "gemini", "-p"],
            ["Venice", "venice", "chat --no-stream"],
            ["Goose", "goose", "run -t"],
            ["Pi", "pi", "--no-tools -p"],
            ["Aider", "aider", "--dry-run --no-auto-commits --message"],
            ["Mistral Vibe", "vibe", "-p"],
            ["Cursor", "cursor-agent", "-p"],
            ["Kiro", "kiro-cli", "chat --no-interactive"],
            ["Cline", "cline", "-o"],
        ] {
            let mut found = locate(id);
            if id == "codex" && found.is_none() {
                let ps =
                    folder("SystemRoot").join("System32/WindowsPowerShell/v1.0/powershell.exe");
                if let Ok(s) = exec(
                    &[ps.display().to_string()],
                    &[
                        "-NoProfile".into(),
                        "-Command".into(),
                        "(Get-AppxPackage OpenAI.Codex).InstallLocation".into(),
                    ],
                    String::new(),
                    &home,
                    &stop,
                    7,
                ) {
                    let exe = PathBuf::from(s).join("app/resources/codex.exe");
                    if exe.is_absolute() && exe.is_file() {
                        found = Some(vec![exe.display().to_string()])
                    }
                }
            }
            if let Some(cmd) = found {
                list.push(Agent {
                    role: String::new(),
                    name: name.into(),
                    cmd,
                    kind: id.into(),
                    model: args.into(),
                    info: "Installed CLI".into(),
                })
            }
        }
        let _ = tx.send(Event::Agents(list.clone(), false));
        if let Some(cmd) = locate("opencode") {
            if let Ok(s) = exec(
                &cmd,
                &strings("models opencode"),
                String::new(),
                &home,
                &stop,
                12,
            ) {
                for m in s
                    .split_whitespace()
                    .filter(|s| s.starts_with("opencode/") && s.ends_with("-free"))
                {
                    if m.contains("deepseek") {
                        if let Some(a) = list.iter_mut().find(|a| a.name == "OpenCode") {
                            a.model = m.into();
                            a.info = m.into()
                        }
                        continue;
                    }
                    list.push(Agent {
                        role: String::new(),
                        name: m[9..].trim_end_matches("-free").into(),
                        cmd: cmd.clone(),
                        kind: "oc".into(),
                        info: m.into(),
                        model: m.into(),
                    })
                }
            }
        }
        for [name, key, url, model] in [
            [
                "DeepSeek",
                "DEEPSEEK",
                "https://api.deepseek.com",
                "deepseek-chat",
            ],
            [
                "OpenAI",
                "OPENAI",
                "https://api.openai.com/v1",
                "gpt-4.1-mini",
            ],
            [
                "Mistral",
                "MISTRAL",
                "https://api.mistral.ai/v1",
                "mistral-small-latest",
            ],
            [
                "Groq",
                "GROQ",
                "https://api.groq.com/openai/v1",
                "llama-3.3-70b-versatile",
            ],
            [
                "NVIDIA",
                "NVIDIA",
                "https://integrate.api.nvidia.com/v1",
                "meta/llama-3.3-70b-instruct",
            ],
            [
                "OpenRouter",
                "OPENROUTER",
                "https://openrouter.ai/api/v1",
                "openrouter/free",
            ],
        ] {
            if env::var_os(format!("{key}_API_KEY")).is_some() {
                list.push(Agent {
                    role: String::new(),
                    name: name.into(),
                    kind: "api".into(),
                    model: env::var(format!("{key}_MODEL")).unwrap_or(model.into()),
                    cmd: vec![url.into(), key.into()],
                    info: "API key detected".into(),
                })
            }
        }
        for (name, port) in [("Ollama", 11434), ("LM Studio", 1234), ("llama.cpp", 8080)] {
            let url = format!("http://127.0.0.1:{port}/v1");
            if let Ok(r) = ureq::AgentBuilder::new()
                .redirects(0)
                .timeout(Duration::from_millis(500))
                .build()
                .get(&format!("{url}/models"))
                .call()
            {
                if let Ok(data) = r.into_json::<Value>() {
                    for m in data["data"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|v| v["id"].as_str())
                        .take(50)
                    {
                        list.push(Agent {
                            role: String::new(),
                            name: format!("{name} / {m}"),
                            kind: "api".into(),
                            cmd: vec![url.clone()],
                            model: m.into(),
                            info: "Local server".into(),
                        })
                    }
                }
            }
        }
        let _ = tx.send(Event::Agents(list, true));
    });
}
fn invoke(
    a: &Agent,
    mut q: String,
    write: bool,
    dir: &Path,
    stop: &Stop,
    images: &[String],
) -> Result<String, String> {
    let mut args = vec![];
    match a.kind.as_str() {
        "api" => {
            let a = a.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            thread::spawn(move || {
                let mut req = ureq::AgentBuilder::new()
                    .timeout(Duration::from_secs(180))
                    .redirects(0)
                    .build()
                    .post(&format!("{}/chat/completions", a.cmd[0]));
                if a.cmd.len() > 1 {
                    req = req.set(
                        "Authorization",
                        &format!(
                            "Bearer {}",
                            env::var(format!("{}_API_KEY", a.cmd[1])).unwrap_or_default()
                        ),
                    )
                }
                let reply = req
                    .send_json(json!({"model":a.model,"messages":[{"role":"user","content":q}]}))
                    .ok()
                    .and_then(|r| r.into_json::<Value>().ok())
                    .and_then(|v| {
                        v["choices"][0]["message"]["content"]
                            .as_str()
                            .map(str::to_owned)
                    });
                let _ = tx.send(reply);
            });
            while !stop.load(Ordering::Relaxed) {
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(Some(s)) => return Ok(s),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                    _ => break,
                }
            }
            return Err("Provider failed. Check credentials and model.".into());
        }
        "codex" => {
            args.push("exec".into());
            for img in images {
                args.extend(["--image".into(), img.clone()])
            }
            args.extend(strings("--ephemeral --skip-git-repo-check -s"));
            args.push(
                if write {
                    "workspace-write"
                } else {
                    "read-only"
                }
                .into(),
            );
            args.push("-".into())
        }
        "opencode" | "oc" => {
            args = strings("run --format json --agent");
            args.push(if write { "build" } else { "plan" }.into());
            if !a.model.is_empty() {
                args.extend(["-m".into(), a.model.clone()])
            }
            if a.model.contains("-vl-") {
                for img in images {
                    args.extend(["--file".into(), img.clone()])
                }
            }
        }
        "claude" => {
            args = strings("-p --permission-mode");
            args.push(if write { "acceptEdits" } else { "plan" }.into())
        }
        "dsh" => args = strings(&a.model),
        "qwen" | "gemini" => args = vec!["-p".into(), "Answer the request above.".into()],
        _ => {
            args = strings(&a.model);
            args.push(std::mem::take(&mut q))
        }
    }
    let mut s = exec(&a.cmd, &args, q, dir, stop, 900)?;
    if matches!(a.kind.as_str(), "opencode" | "oc") {
        s = s
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v["type"] == "text")
            .filter_map(|v| v["part"]["text"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
            .join("\n")
    }
    if s.is_empty() {
        Err("Empty response. Check provider settings.".into())
    } else {
        Ok(s)
    }
}
