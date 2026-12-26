use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread,
    time::{Duration, Instant},
};
pub type Stop = Arc<AtomicBool>;
pub enum Event {
    Picture(String, PathBuf),
    Agents(Vec<Agent>, bool),
    Status(String),
    Row(Value),
    Done,
    Files(Vec<PathBuf>),
    Folder(PathBuf),
    Text(String),
}
#[derive(Clone, Default)]
pub struct Agent {
    pub name: String,
    pub info: String,
    pub role: String,
    cmd: Vec<String>,
    kind: String,
    model: String,
}
impl Agent {
    pub fn builder(&self) -> bool {
        matches!(self.kind.as_str(), "codex" | "opencode" | "claude")
    }
}
pub fn redact(s: &str) -> String {
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?s)-----BEGIN [\w ]*PRIVATE KEY-----.*?-----END [\w ]*PRIVATE KEY-----|\b(?:sk-|nvapi-|ghp_|github_pat_|Bearer\s+)[\w./+=~-]{12,}").unwrap()
    });
    let mut s = RE.replace_all(s, "[redacted]").into_owned();
    for (k, v) in env::vars() {
        if v.len() >= 8
            && [
                "TOKEN",
                "SECRET",
                "API_KEY",
                "PASSWORD",
                "CREDENTIAL",
                "PRIVATE_KEY",
            ]
            .iter()
            .any(|m| k.to_uppercase().contains(m))
        {
            s = s.replace(&v, "[redacted]")
        }
    }
    s
}
pub fn folder(key: &str) -> PathBuf {
    PathBuf::from(env::var_os(key).unwrap_or_default())
}
fn locate(id: &str) -> Option<Vec<String>> {
    let home = folder("USERPROFILE");
    let dirs = [".local/bin", ".cargo/bin", ".bun/bin", ".opencode/bin"].map(|s| home.join(s));
    for d in dirs
        .into_iter()
        .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default()))
    {
        if !d.is_absolute() || d.to_string_lossy().starts_with(r"\\") {
            continue;
        }
        let exe = d.join(format!("{id}.exe"));
        if exe.is_file() {
            return Some(vec![exe.display().to_string()]);
        }
    }
    if id == "node" {
        return None;
    }
    let npm = folder("APPDATA").join("npm");
    let script = fs::read_to_string(npm.join(format!("{id}.cmd"))).ok()?;
    let tail = script
        .split(r"%dp0%\node_modules\")
        .nth(1)?
        .split('"')
        .next()?;
    if tail.contains("..") || tail.contains(':') || tail.starts_with(['\\', '/']) {
        return None;
    }
    let exe = npm.join("node_modules").join(tail);
    if !exe.is_file() {
        return None;
    }
    let mut cmd = if tail.ends_with(".exe") {
        vec![]
    } else {
        locate("node")?
    };
    cmd.push(exe.display().to_string());
    Some(cmd)
}
fn clean(exe: &str) -> Command {
    let mut c = Command::new(exe);
    c.creation_flags(0x08000000)
        .env_clear()
        .env("NO_COLOR", "1");
    for k in "ALLUSERSPROFILE APPDATA COMPUTERNAME COMSPEC HOMEDRIVE HOMEPATH LOCALAPPDATA OS PATH PATHEXT PROCESSOR_ARCHITECTURE PROGRAMDATA PROGRAMFILES PROGRAMFILES(X86) PROGRAMW6432 SYSTEMDRIVE SYSTEMROOT TEMP TMP USERDOMAIN USERNAME USERPROFILE WINDIR HOME LANG LC_ALL".split_whitespace(){if let Some(v)=env::var_os(k){c.env(k,v);}}
    c
}
fn exec(
    cmd: &[String],
    args: &[String],
    input: String,
    dir: &Path,
    stop: &Stop,
    timeout: u64,
) -> Result<String, String> {
    let mut child = clean(&cmd[0])
        .args(&cmd[1..])
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not start agent. Check installation or prompt length.")?;
    let mut stdin = child.stdin.take().unwrap();
    thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });

    let mut stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut buf = [0; 16384];
        while let Ok(n) = stdout.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut out = vec![];
    let start = Instant::now();
    loop {
        for b in rx.try_iter() {
            if out.len() < 16000000 {
                out.extend_from_slice(&b)
            }
        }
        if let Some(status) = child.try_wait().map_err(|_| "Could not monitor process")? {
            if !status.success() {
                return Err("Command failed. Check sign-in, model and permissions.".into());
            }
            break;
        }
        if stop.load(Ordering::Relaxed) || start.elapsed().as_secs() > timeout {
            let _ = clean(
                &folder("SystemRoot")
                    .join("System32/taskkill.exe")
                    .display()
                    .to_string(),
            )
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .status();
            let _ = child.kill();
            let _ = child.wait();
            return Err("Stopped or timed out.".into());
        }
        thread::sleep(Duration::from_millis(55));
    }
    while let Ok(b) = rx.recv_timeout(Duration::from_millis(250)) {
        if out.len() < 16000000 {
            out.extend_from_slice(&b)
        }
    }
    Ok(String::from_utf8_lossy(&out).trim().to_owned())
}
fn strings(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_owned).collect()
}
include!("scan.rs");
include!("job.rs");
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_keys() {
        assert_eq!(redact(&format!("sk-{}", "A".repeat(30))), "[redacted]");
    }
    #[test]
    fn long_prompt() {
        let p = "word ".repeat(220000);
        assert_eq!(redact(&p).len(), 1100000);
    }
    #[test]
    #[ignore = "uses live CLI accounts in a fresh temporary project"]
    fn live_team() {
        let (tx, rx) = std::sync::mpsc::channel();
        scan(tx.clone());
        let team = loop {
            if let Event::Agents(v, true) = rx.recv_timeout(Duration::from_secs(30)).unwrap() {
                let team = v
                    .into_iter()
                    .filter(|a| matches!(a.name.as_str(), "Codex" | "OpenCode"))
                    .collect::<Vec<_>>();
                assert_eq!(team.len(), 2);
                break team;
            }
        };
        let tmp = tempfile::tempdir().unwrap();
        let job=Job{team,dir:tmp.path().into(),prompt:"Integration test. During discussion Codex suggests lemon and OpenCode suggests plum. During implementation write only the fruit suggested by OpenCode to handoff.txt in the current folder. Do not use any other file.".into(),past:String::new(),files:vec![],build:true,stop:Stop::default(),tx};
        job.run();
        println!("job returned");
        let mut count = 0;
        for e in rx.try_iter() {
            if let Event::Row(v) = e {
                println!(
                    "{}: {} {}",
                    v["name"],
                    v["kind"],
                    if v["kind"] == "error" {
                        v["text"].as_str().unwrap_or("")
                    } else {
                        ""
                    }
                );
                if v["kind"] == "reply" {
                    count += 1
                }
            }
        }
        assert_eq!(count, 3);
        assert_eq!(
            fs::read_to_string(tmp.path().join("handoff.txt"))
                .unwrap()
                .trim(),
            "plum"
        );
    }
}

#[cfg(test)]
impl Agent {
    pub fn demo(name: &str) -> Self {
        Self {
            name: name.into(),
            info: "Installed CLI".into(),
            kind: "codex".into(),
            ..Default::default()
        }
    }
}
