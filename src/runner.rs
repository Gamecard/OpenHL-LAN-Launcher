use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::{AppConfig, validate_player_name};

const MAX_LOG_LINES: usize = 800;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerState {
    Stopped,
    Starting,
    Ready,
    Stopping,
    Failed(String),
}

pub struct ServerShared {
    pub state: ServerState,
    pub players_online: Option<u32>,
    pub listening_addr: Option<String>,
    pub logs: VecDeque<String>,
}

impl Default for ServerShared {
    fn default() -> Self {
        Self {
            state: ServerState::Stopped,
            players_online: None,
            listening_addr: None,
            logs: VecDeque::with_capacity(MAX_LOG_LINES),
        }
    }
}

pub struct ManagedServer {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    pub shared: Arc<Mutex<ServerShared>>,
}

impl ManagedServer {
    pub fn new() -> Self {
        Self {
            child: None,
            stdin: None,
            shared: Arc::new(Mutex::new(ServerShared::default())),
        }
    }

    pub fn is_running(&mut self) -> bool {
        self.poll_exit();
        self.child.is_some()
    }

    pub fn poll_exit(&mut self) {
        if let Some(child) = self.child.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                self.child = None;
                self.stdin = None;
                if let Ok(mut s) = self.shared.lock() {
                    let msg = format!("--- Server beendet (Exit-Code: {status}) ---");
                    push_log(&mut s.logs, msg);
                    if status.success() || matches!(s.state, ServerState::Stopping) {
                        s.state = ServerState::Stopped;
                    } else {
                        s.state = ServerState::Failed(format!("Beendet mit {status}"));
                    }
                    s.players_online = None;
                    s.listening_addr = None;
                }
            }
        }
    }

    pub fn start(&mut self, cfg: &AppConfig) -> Result<(), String> {
        self.poll_exit();
        if self.child.is_some() {
            return Err("Der Server laeuft bereits.".into());
        }
        let exe = Path::new(cfg.server_exe.trim());
        if !exe.is_file() {
            return Err(format!("openhl-server wurde nicht gefunden: {}", cfg.server_exe));
        }
        let bind_ip = cfg.server_bind_ip.trim();
        if bind_ip.is_empty() {
            return Err("Bitte eine gültige Bind-IP (z. B. 192.168.1.10) angeben.".into());
        }

        let mut cmd = Command::new(exe);
        cmd.args([
            "--bind",
            bind_ip,
            "--port",
            &cfg.server_port.to_string(),
            "--auth",
            "dev",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

        apply_common_env(&mut cmd, cfg, Some(&cfg.server_name));
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        hide_console_window(&mut cmd);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Server konnte nicht gestartet werden: {e}"))?;

        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut s = self.shared.lock().unwrap();
            s.logs.clear();
            s.state = ServerState::Starting;
            s.players_online = Some(0);
            s.listening_addr = Some(format!("{bind_ip}:{}", cfg.server_port));
            push_log(
                &mut s.logs,
                format!("=== Starte OpenHL LAN-Server auf {bind_ip}:{} (--auth dev, ohne openhl.app) ===", cfg.server_port),
            );
        }

        if let Some(out) = stdout {
            spawn_server_reader(out, Arc::clone(&self.shared));
        }
        if let Some(err) = stderr {
            spawn_server_reader(err, Arc::clone(&self.shared));
        }

        self.stdin = stdin;
        self.child = Some(child);
        Ok(())
    }

    pub fn send_command(&mut self, command: &str) -> Result<(), String> {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| "Server laeuft nicht.".to_owned())?;
        writeln!(stdin, "{trimmed}").map_err(|e| format!("Befehl senden fehlgeschlagen: {e}"))?;
        let _ = stdin.flush();
        if let Ok(mut s) = self.shared.lock() {
            push_log(&mut s.logs, format!("> {trimmed}"));
        }
        Ok(())
    }

    pub fn stop_graceful(&mut self) {
        self.poll_exit();
        if self.child.is_none() {
            return;
        }
        if let Ok(mut s) = self.shared.lock() {
            s.state = ServerState::Stopping;
            push_log(&mut s.logs, ">>> Sende /quit zum sauberen Speichern & Beenden...".into());
        }
        let _ = self.send_command("/quit now");
    }

    pub fn stop_and_wait_on_exit(&mut self) {
        self.stop_graceful();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(6) {
            self.poll_exit();
            if self.child.is_none() {
                return;
            }
            thread::sleep(Duration::from_millis(120));
        }
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.stdin = None;
    }
}

fn spawn_server_reader<R: std::io::Read + Send + 'static>(reader: R, shared: Arc<Mutex<ServerShared>>) {
    thread::spawn(move || {
        let buf = BufReader::new(reader);
        for line in buf.lines().map_while(Result::ok) {
            let clean = strip_ansi(&line);
            if let Ok(mut s) = shared.lock() {
                if clean.contains("listening on udp") || clean.contains("/v1/health is ready") {
                    if !matches!(s.state, ServerState::Stopping) {
                        s.state = ServerState::Ready;
                    }
                }
                if let Some(idx) = clean.find("stats: ") {
                    let rest = &clean[idx + 7..];
                    if let Some(num_str) = rest.split_whitespace().next() {
                        if let Ok(n) = num_str.parse::<u32>() {
                            s.players_online = Some(n);
                        }
                    }
                }
                push_log(&mut s.logs, clean);
            }
        }
    });
}

pub struct ClientShared {
    pub running_label: Option<String>,
    pub logs: VecDeque<String>,
}

impl Default for ClientShared {
    fn default() -> Self {
        Self {
            running_label: None,
            logs: VecDeque::with_capacity(MAX_LOG_LINES),
        }
    }
}

pub struct ManagedClient {
    child: Option<Child>,
    pub shared: Arc<Mutex<ClientShared>>,
}

impl ManagedClient {
    pub fn new() -> Self {
        Self {
            child: None,
            shared: Arc::new(Mutex::new(ClientShared::default())),
        }
    }

    pub fn poll_exit(&mut self) {
        if let Some(child) = self.child.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                self.child = None;
                if let Ok(mut s) = self.shared.lock() {
                    let label = s.running_label.take().unwrap_or_else(|| "Prozess".into());
                    push_log(&mut s.logs, format!("--- {label} beendet ({status}) ---"));
                }
            }
        }
    }

    pub fn is_running(&mut self) -> bool {
        self.poll_exit();
        self.child.is_some()
    }

    pub fn launch_play(&mut self, cfg: &AppConfig) -> Result<(), String> {
        let name = validate_player_name(&cfg.player_name)?;
        let addr = cfg.server_addr.trim();
        if addr.is_empty() {
            return Err("Bitte eine Server-Adresse angeben (z. B. 192.168.1.10:5000).".into());
        }
        let args = vec![
            "play".to_owned(),
            "--world".to_owned(),
            "--connect".to_owned(),
            addr.to_owned(),
            "--name".to_owned(),
            name.clone(),
            "--quality".to_owned(),
            cfg.quality.cli_value().to_owned(),
            "--voice-mode".to_owned(),
            cfg.voice_mode.cli_value().to_owned(),
        ];
        self.spawn_client(cfg, &args, &format!("OpenHL Spiel ({name} -> {addr})"), false)
    }

    pub fn launch_creator(&mut self, cfg: &AppConfig) -> Result<(), String> {
        self.spawn_client(cfg, &["create".to_owned()], "Charakter-Editor", false)
    }

    pub fn launch_prepare(&mut self, cfg: &AppConfig) -> Result<(), String> {
        let mut args = vec!["prepare".to_owned()];
        if !cfg.game_dir.trim().is_empty() {
            args.push("--game-dir".to_owned());
            args.push(cfg.game_dir.trim().to_owned());
        }
        self.spawn_client(cfg, &args, "Cache-Vorbereitung (prepare)", true)
    }

    pub fn launch_doctor(&mut self, cfg: &AppConfig) -> Result<(), String> {
        self.spawn_client(cfg, &["doctor".to_owned()], "System-Check (doctor)", true)
    }

    fn spawn_client(
        &mut self,
        cfg: &AppConfig,
        args: &[String],
        label: &str,
        no_window: bool,
    ) -> Result<(), String> {
        self.poll_exit();
        if self.child.is_some() {
            return Err("Es laeuft bereits eine OpenHL-Client-Aktion.".into());
        }
        let exe = Path::new(cfg.client_exe.trim());
        if !exe.is_file() {
            return Err(format!("openhl-Binary wurde nicht gefunden: {}", cfg.client_exe));
        }

        let mut cmd = Command::new(exe);
        cmd.args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        apply_common_env(&mut cmd, cfg, None);
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        if no_window {
            hide_console_window(&mut cmd);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("{label} konnte nicht gestartet werden: {e}"))?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut s = self.shared.lock().unwrap();
            s.running_label = Some(label.to_owned());
            push_log(&mut s.logs, format!("=== Starte {label} ==="));
        }

        if let Some(out) = stdout {
            spawn_client_reader(out, Arc::clone(&self.shared));
        }
        if let Some(err) = stderr {
            spawn_client_reader(err, Arc::clone(&self.shared));
        }

        self.child = Some(child);
        Ok(())
    }
}

fn spawn_client_reader<R: std::io::Read + Send + 'static>(reader: R, shared: Arc<Mutex<ClientShared>>) {
    thread::spawn(move || {
        let buf = BufReader::new(reader);
        for line in buf.lines().map_while(Result::ok) {
            let clean = strip_ansi(&line);
            if let Ok(mut s) = shared.lock() {
                push_log(&mut s.logs, clean);
            }
        }
    });
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProbeStatus {
    Unknown,
    Checking,
    Online(u32),
    Offline,
}

pub struct ServerProbe {
    pub status: Arc<Mutex<ProbeStatus>>,
    last_check: Instant,
    last_addr: String,
}

impl ServerProbe {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(ProbeStatus::Unknown)),
            last_check: Instant::now() - Duration::from_secs(60),
            last_addr: String::new(),
        }
    }

    pub fn maybe_refresh(&mut self, addr: &str, force: bool) {
        let trimmed = addr.trim();
        if trimmed.is_empty() {
            if let Ok(mut s) = self.status.lock() {
                *s = ProbeStatus::Offline;
            }
            return;
        }
        let changed = trimmed != self.last_addr;
        if !force && !changed && self.last_check.elapsed() < Duration::from_secs(4) {
            return;
        }
        self.last_check = Instant::now();
        self.last_addr = trimmed.to_owned();
        if let Ok(mut s) = self.status.lock() {
            if force || changed {
                *s = ProbeStatus::Checking;
            }
        }
        let target = if trimmed.contains(':') {
            trimmed.to_owned()
        } else {
            format!("{trimmed}:5000")
        };
        let status_arc = Arc::clone(&self.status);
        thread::spawn(move || {
            let t0 = Instant::now();
            let resolved: Option<SocketAddr> = target.to_socket_addrs().ok().and_then(|mut it| it.next());
            let next = match resolved {
                Some(sock) => match TcpStream::connect_timeout(&sock, Duration::from_millis(600)) {
                    Ok(_) => ProbeStatus::Online(t0.elapsed().as_millis().max(1) as u32),
                    Err(_) => ProbeStatus::Offline,
                },
                None => ProbeStatus::Offline,
            };
            if let Ok(mut s) = status_arc.lock() {
                *s = next;
            }
        });
    }

    pub fn current(&self) -> ProbeStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(ProbeStatus::Unknown)
    }
}

fn apply_common_env(cmd: &mut Command, cfg: &AppConfig, server_name: Option<&str>) {
    if !cfg.openhl_home.trim().is_empty() {
        cmd.env("OPENHL_HOME", cfg.openhl_home.trim());
    }
    if !cfg.game_dir.trim().is_empty() {
        cmd.env("OPENHL_GAME_DIR", cfg.game_dir.trim());
    }
    if let Some(name) = server_name {
        if !name.trim().is_empty() {
            cmd.env("OPENHL_SERVER_NAME", name.trim());
        }
    }
}

#[cfg(windows)]
fn hide_console_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}

#[cfg(not(windows))]
fn hide_console_window(_cmd: &mut Command) {}

fn push_log(buf: &mut VecDeque<String>, line: String) {
    if buf.len() >= MAX_LOG_LINES {
        buf.pop_front();
    }
    buf.push_back(line);
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

pub fn open_folder_in_file_manager(path: &str) {
    let p = Path::new(path.trim());
    let dir = if p.is_file() {
        p.parent().unwrap_or(p)
    } else {
        p
    };
    if !dir.exists() {
        return;
    }
    #[cfg(windows)]
    {
        let _ = Command::new("explorer").arg(dir).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(dir).spawn();
    }
}
