// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The NMOS toolkit in Docker (user, 2026-12-09: "i would like to be able to install and launch docker to install the
//! NMOS toolkit … a button on an IS-12 and IS-07 module"):
//!
//!   wbs-nmos-registry   rhastie/nmos-cpp (Sony nmos-cpp): IS-04 Registration + Query API on :8010 (query WebSocket
//!                       :8011), the nmos-js controller at http://<host>:8010/admin/ (its IS-12 client too), an MQTT
//!                       broker on :1883 (IS-07 over MQTT; it announces itself as `_nmos-mqtt._tcp`)
//!   wbs-nmos-testing    amwa/nmos-testing: the AMWA test suite at http://<host>:5000/
//!
//! Both run with --network host and --restart unless-stopped (they come back with the machine until stopped here).
//! nmos-cpp's own Bonjour cannot announce the registry beside the host's avahi, so the TAP announces it
//! (`_nmos-register._tcp` and `_nmos-query._tcp` at :8010, pri 10) while the container runs; the TAP's own nodes
//! (Discovery, IS-07, IS-12) then register there.
//!
//! What only the user can do (install Docker, start its daemon, join the docker group) comes back as `fix`, the
//! page's runtime prompt (session-only first, then permanent). GET never acts: a watcher reads Docker's state every
//! 5 s while asked (else every minute, to keep the announcement true).

use serde_json::{json, Map, Value};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use wbs_common::run_cmd_full;

const REG_IMAGE: &str = "rhastie/nmos-cpp:latest";
const TEST_IMAGE: &str = "amwa/nmos-testing:latest";
const REG: &str = "wbs-nmos-registry";
const TEST: &str = "wbs-nmos-testing";
const REG_PORT: u16 = 8010;
const TEST_PORT: u16 = 5000;

#[derive(Default, Clone)]
struct St {
    /// "missing" (no docker command) | "stopped" (no daemon) | "denied" (not in the docker group) | "ok"
    docker: String,
    version: Option<String>,
    images: [bool; 2],
    running: [bool; 2],
    /// what it is doing now (pulling, starting, stopping)
    busy: Option<String>,
    error: Option<String>,
    checked: bool,
}

fn st() -> MutexGuard<'static, St> {
    static S: OnceLock<Mutex<St>> = OnceLock::new();
    S.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn asked() -> &'static Mutex<Option<Instant>> {
    static A: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    A.get_or_init(|| Mutex::new(None))
}

fn docker(args: &[&str], secs: u64) -> Option<(String, i32)> {
    let mut a = vec!["docker"];
    a.extend_from_slice(args);
    run_cmd_full(&a, Duration::from_secs(secs))
}

/// Why the daemon does not answer: not running, or not ours to talk to.
fn daemon_why() -> &'static str {
    #[cfg(unix)]
    {
        match std::os::unix::net::UnixStream::connect("/var/run/docker.sock") {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => "denied",
            _ => "stopped",
        }
    }
    #[cfg(not(unix))]
    {
        "stopped"
    }
}

fn check() {
    let (busy, error) = { let s = st(); (s.busy.clone(), s.error.clone()) };
    let mut n = St { busy, error, checked: true, ..Default::default() };
    match docker(&["version", "--format", "{{.Server.Version}}"], 6) {
        None => n.docker = "missing".into(),
        Some((out, 0)) => {
            n.docker = "ok".into();
            n.version = Some(out.trim().to_string());
            for (i, img) in [REG_IMAGE, TEST_IMAGE].iter().enumerate() {
                n.images[i] = docker(&["image", "inspect", "-f", "{{.Id}}", img], 6).is_some_and(|(_, c)| c == 0);
            }
            for (i, name) in [REG, TEST].iter().enumerate() {
                n.running[i] = docker(&["inspect", "-f", "{{.State.Running}}", name], 6).is_some_and(|(o, c)| c == 0 && o.trim() == "true");
            }
        }
        Some(_) => n.docker = daemon_why().into(),
    }
    let reg = n.running[0];
    *st() = n;
    // only while the install profile announces (listen and local do not; a dry run neither): withdrawn otherwise
    announce(reg && wbs_common::profile::announce());
}

/// The registry on Bonjour while its container runs and the Tap may announce.
fn announce(on: bool) {
    static FULL: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let Some(d) = crate::mdns() else { return };
    let mut m = FULL.lock().unwrap_or_else(|e| e.into_inner());
    if on && m.is_empty() {
        let host = wbs_net::host_v4();
        let name = format!("Ward-Beck NMOS registry {}", wbs_sdp::host_name());
        let props = [("api_proto", "http"), ("api_ver", "v1.0,v1.1,v1.2,v1.3"), ("api_auth", "false"), ("pri", "10")];
        for ty in ["_nmos-register._tcp.local.", "_nmos-query._tcp.local."] {
            if let Ok(info) = mdns_sd::ServiceInfo::new(ty, &name, &wbs_sdp::mdns_host(), host.to_string(), REG_PORT, &props[..]) {
                let full = info.get_fullname().to_string();
                if d.register(info).is_ok() {
                    m.push(full);
                }
            }
        }
        wbs_log::info("IS-04", &format!("NMOS toolkit registry announced at http://{host}:{REG_PORT}"));
    } else if !on && !m.is_empty() {
        for full in m.drain(..) {
            let _ = d.unregister(&full);
        }
        wbs_log::info("IS-04", "NMOS toolkit registry withdrawn");
    }
}

pub fn start() {
    std::thread::Builder::new()
        .name("is04-toolkit".into())
        .spawn(|| {
            let mut last: Option<Instant> = None;
            while !wbs_common::is_shutting_down() {
                std::thread::sleep(Duration::from_millis(500));
                let watched = asked().lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(30));
                let every = if watched || st().busy.is_some() { 5 } else { 60 };
                if last.is_none_or(|t| t.elapsed() >= Duration::from_secs(every)) {
                    last = Some(Instant::now());
                    check();
                }
            }
            announce(false);
        })
        .ok();
}

/// A port something else holds (not our container).
fn taken(port: u16) -> bool {
    std::net::TcpListener::bind(("0.0.0.0", port)).is_err()
}

fn fix(s: &St) -> Value {
    let linux = cfg!(target_os = "linux");
    match s.docker.as_str() {
        "missing" if linux => {
            let apt = std::path::Path::new("/usr/bin/apt-get").exists();
            let install = if apt { "sudo apt-get install -y docker.io && sudo usermod -aG docker $USER" } else { "sudo dnf install -y docker && sudo systemctl enable --now docker && sudo usermod -aG docker $USER" };
            json!({ "title": "Install Docker", "why": "The NMOS toolkit (Sony's nmos-cpp registry and controller, the AMWA testing tool) runs in Docker, and Docker is not installed.",
                "options": [{ "label": "Install it", "note": "then log out and in once (the docker group)", "command": install }] })
        }
        "missing" => json!({ "title": "Install Docker Desktop", "why": "The NMOS toolkit runs in Docker, and Docker is not installed.",
            "options": [{ "label": "Install it", "note": "then start Docker Desktop", "command": if cfg!(target_os = "macos") { "brew install --cask docker" } else { "winget install Docker.DockerDesktop" } }] }),
        "stopped" if linux => json!({ "title": "Start Docker", "why": "Docker is installed but its daemon is not running.",
            "options": [{ "label": "For now", "note": "until the machine restarts", "command": "sudo systemctl start docker" },
                        { "label": "Always", "note": "starts with the machine", "command": "sudo systemctl enable --now docker" }] }),
        "stopped" => json!({ "title": "Start Docker Desktop", "why": "Docker is installed but not running.", "options": [{ "label": "Start it", "note": "", "command": if cfg!(target_os = "macos") { "open -a Docker" } else { "start \"\" \"Docker Desktop\"" } }] }),
        "denied" => json!({ "title": "Let the TAP use Docker", "why": "Docker runs, but this user may not talk to it (not in the docker group).",
            "options": [{ "label": "For now", "note": "until Docker restarts", "command": "sudo setfacl -m u:$USER:rw /var/run/docker.sock" },
                        { "label": "Always", "note": "then log out and in once", "command": "sudo usermod -aG docker $USER" }] }),
        _ => Value::Null,
    }
}

/// GET /api/nmos-toolkit
pub fn status() -> Value {
    *asked().lock().unwrap() = Some(Instant::now());
    let s = st().clone();
    let host = wbs_net::host_v4();
    let installed = s.images.iter().all(|x| *x);
    let running = s.running.iter().all(|x| *x);
    json!({
        "checked": s.checked, "docker": s.docker, "version": s.version, "installed": installed, "running": running,
        "registry": s.running[0], "testing": s.running[1], "busy": s.busy, "error": s.error, "fix": fix(&s),
        "links": { "registry": format!("http://{host}:{REG_PORT}/admin/"), "testing": format!("http://{host}:{TEST_PORT}/"),
                   "query": format!("http://{host}:{REG_PORT}/x-nmos/query/") },
    })
}

/// The toolkit's two containers as devices (GET /api/plugins): the nmos-cpp registry (:8010, announced by the Tap while
/// it runs) and the AMWA testing tool (:5000). Cheap: what the watcher last saw (no docker call).
pub fn devices() -> Vec<wbs_plugin::Device> {
    devices_of(&st())
}

fn devices_of(s: &St) -> Vec<wbs_plugin::Device> {
    [(0, "registry", "NMOS REGISTRY", "nmos-registry", REG, REG_IMAGE, REG_PORT), (1, "testing", "NMOS TESTING", "nmos-testing", TEST, TEST_IMAGE, TEST_PORT)]
        .into_iter()
        .map(|(i, id, label, kind, container, image, port)| wbs_plugin::Device {
            id: id.into(),
            label: label.into(),
            kind: kind.into(),
            on: s.running[i],
            writes: Vec::new(),
            reads: Vec::new(),
            endpoints: vec![format!("/api/nmos-toolkit#{id}")],
            extra: json!({"container": container, "image": image, "installed": s.images[i], "port": port, "docker": s.docker, "busy": s.busy}),
        })
        .collect()
}

fn set_busy(b: Option<&str>, e: Option<String>) {
    let mut s = st();
    s.busy = b.map(str::to_string);
    if b.is_some() || e.is_some() {
        s.error = e;
    }
}

fn pull(img: &str) -> Result<(), String> {
    set_busy(Some(&format!("pulling {img}")), None);
    match docker(&["pull", "-q", img], 1800) {
        Some((_, 0)) => Ok(()),
        Some((_, c)) => Err(format!("docker pull {img} failed ({c})")),
        None => Err("docker did not start".into()),
    }
}

fn install() -> Result<(), String> {
    for img in [REG_IMAGE, TEST_IMAGE] {
        if docker(&["image", "inspect", "-f", "{{.Id}}", img], 6).is_none_or(|(_, c)| c != 0) {
            pull(img)?;
        }
    }
    Ok(())
}

fn launch() -> Result<(), String> {
    install()?;
    for (name, img, port) in [(REG, REG_IMAGE, REG_PORT), (TEST, TEST_IMAGE, TEST_PORT)] {
        set_busy(Some(&format!("starting {name}")), None);
        let _ = docker(&["rm", "-f", name], 30);
        if taken(port) {
            return Err(format!("port {port} is taken by something else"));
        }
        match docker(&["run", "-d", "--name", name, "--network", "host", "--restart", "unless-stopped", img], 120) {
            Some((_, 0)) => wbs_log::info("IS-04", &format!("NMOS toolkit: {name} started ({img})")),
            Some((_, c)) => return Err(format!("docker run {name} failed ({c})")),
            None => return Err("docker did not start".into()),
        }
    }
    Ok(())
}

fn stop() -> Result<(), String> {
    set_busy(Some("stopping"), None);
    for name in [REG, TEST] {
        let _ = docker(&["rm", "-f", name], 60);
    }
    wbs_log::info("IS-04", "NMOS toolkit stopped");
    Ok(())
}

/// POST /api/nmos-toolkit {do: "install" | "launch" | "stop"}: done in the background, GET says how it goes.
pub fn control(d: &Map<String, Value>) -> Result<Value, String> {
    let what = d.get("do").and_then(Value::as_str).unwrap_or("").to_string();
    let f: fn() -> Result<(), String> = match what.as_str() {
        "install" => install,
        "launch" => launch,
        "stop" => stop,
        _ => return Err("do: install | launch | stop".into()),
    };
    {
        let s = st();
        if s.docker != "ok" {
            return Err(format!("docker: {}", if s.docker.is_empty() { "not checked yet" } else { &s.docker }));
        }
        if let Some(b) = &s.busy {
            return Err(format!("busy: {b}"));
        }
    }
    set_busy(Some(&what), None);
    std::thread::Builder::new()
        .name("is04-toolkit-do".into())
        .spawn(move || {
            let r = f();
            if let Err(e) = &r {
                wbs_log::warn("IS-04", &format!("NMOS toolkit {what}: {e}"));
            }
            set_busy(None, r.err());
            check();
        })
        .map_err(|e| e.to_string())?;
    Ok(json!({ "ok": true, "doing": d.get("do") }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn devices_registry_and_testing() {
        let s = super::St { running: [true, false], images: [true, true], ..Default::default() };
        let d = super::devices_of(&s);
        assert_eq!(d.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["registry", "testing"]);
        assert!(d[0].on && !d[1].on);
        assert_eq!((d[0].extra["port"].as_u64(), d[1].extra["port"].as_u64()), (Some(8010), Some(5000)));
        assert_eq!(d[0].endpoints, ["/api/nmos-toolkit#registry"]);
    }
}
