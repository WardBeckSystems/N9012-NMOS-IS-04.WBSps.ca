// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The NMOS (Networked Media Open Specifications) toolkit in Docker: two containers that the Tap installs, starts, stops and watches.
//!
//! Why: the user asked for it (user, 2026-12-09: "i would like to be able to install and launch docker to install the
//! NMOS toolkit … a button on an IS-12 and IS-07 module"). It is a separate file because the toolkit is a job apart
//! from the IS-04 lists (store.rs, list.rs). plugin.rs calls status(), control() and devices(); lib.rs calls start().
//!
//! The containers:
//! - wbs-nmos-registry: rhastie/nmos-cpp (Sony nmos-cpp). It has the IS-04 Registration + Query API (Application Programming Interface) on :8010 (the
//!   query WebSocket on :8011), the nmos-js controller at http://<host>:8010/admin/ (with its IS-12 client), and an
//!   MQTT (Message Queuing Telemetry Transport) broker on :1883 (IS-07 over MQTT; it announces itself as `_nmos-mqtt._tcp`).
//! - wbs-nmos-testing: amwa/nmos-testing, the AMWA (Advanced Media Workflow Association) test suite at http://<host>:5000/.
//!
//! Both run with --network host and --restart unless-stopped: they start again with the machine until the user
//! stops them here. The own Bonjour of nmos-cpp cannot announce the registry beside the host's avahi. Thus the Tap
//! announces it (`_nmos-register._tcp` and `_nmos-query._tcp` at :8010, priority 10) while the container runs. The Tap's
//! own nodes (Discovery, IS-07, IS-12) then register there.
//!
//! The steps that only the user can do (install Docker, start its daemon, join the docker group) come back as `fix`.
//! The page shows them in its runtime prompt (first for this session, then for always). GET never starts an action.
//! A watcher reads Docker's state each 5 seconds while a client asks, else each minute, so that the announcement stays
//! true.
//!
//! The lab profile (gate `docker_extras`, Tap #11) supervises the toolkit: after the first check with Docker ok, the
//! watcher launches it; then it launches a container that does not run again, at most one time each minute. A STOP
//! from the user holds the supervision until the user presses LAUNCH; the hold is the file `nmos-toolkit.stopped`
//! beside tap.json, so that it stays after a restart. GET gives `supervised`, `stopped_by_user` and `restarts`.
//!
//! The lab also runs NVIDIA's NMOS controller against the registry (nvidia.rs, Tap #12): the watcher calls its `tick`,
//! STOP stops it too, and GET gives it as `nvidia`.

use serde_json::{json, Map, Value};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use wbs_common::run_command_full;

/// The image of the registry (Sony nmos-cpp). Why: install and launch pull and run it.
const REGISTRY_IMAGE: &str = "rhastie/nmos-cpp:latest";
/// The image of the AMWA testing tool. Why: install and launch pull and run it.
const TEST_IMAGE: &str = "amwa/nmos-testing:latest";
/// The container name of the registry. Why: check, launch and stop find the container by this name.
const REGISTRY: &str = "wbs-nmos-registry";
/// The container name of the testing tool. Why: check, launch and stop find the container by this name.
const TEST: &str = "wbs-nmos-testing";
/// The port of the registry and its controller. Why: the links, the announcement and the port check use it.
const REGISTRY_PORT: u16 = 8010;
/// The port of the testing tool. Why: the links and the port check use it.
const TEST_PORT: u16 = 5000;

/// The toolkit's state as the watcher last saw it, and the action that runs.
///
/// Why: GET /api/nmos-toolkit and the devices list read this state; they never call Docker.
#[derive(Default, Clone)]
struct ToolkitState {
    /// "missing" (no docker command) | "stopped" (no daemon) | "denied" (not in the docker group) | "ok"
    docker: String,
    version: Option<String>,
    /// [registry, testing]: the image is installed.
    images: [bool; 2],
    /// [registry, testing]: the container runs.
    running: [bool; 2],
    /// The action that runs now (pulling, starting, stopping).
    busy: Option<String>,
    error: Option<String>,
    /// True after the first check.
    checked: bool,
}

/// Locks the toolkit's state. Why: the watcher, the actions and the API share it.
fn toolkit_state() -> MutexGuard<'static, ToolkitState> {
    static STATE: OnceLock<Mutex<ToolkitState>> = OnceLock::new();
    STATE.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The time of the last GET. Why: the watcher checks each 5 seconds while a client asks, else each minute.
fn asked() -> &'static Mutex<Option<Instant>> {
    static ASKED: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    ASKED.get_or_init(|| Mutex::new(None))
}

/// The shortest time between two launches of the supervision. Why: a container that fails must not loop.
const RETRY: Duration = Duration::from_secs(60);

/// The supervision of the lab profile: the time of the last launch and the number of launches after the first.
/// Why: GET shows `restarts`, and the watcher waits RETRY between two launches.
#[derive(Default)]
struct Supervision {
    last: Option<Instant>,
    launches: u32,
}

/// Locks the supervision state. Why: the watcher writes it and GET reads it.
fn supervision() -> MutexGuard<'static, Supervision> {
    static SUPERVISION: OnceLock<Mutex<Supervision>> = OnceLock::new();
    SUPERVISION.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Gives the file that holds the user's STOP (beside tap.json). Why: the hold must stay after a restart of the Tap.
fn stopped_file() -> std::path::PathBuf {
    wbs_common::profile::configuration_path().with_file_name("nmos-toolkit.stopped")
}

/// Tells if the user stopped the toolkit (and did not launch it again). Why: the supervision must not fight a STOP.
fn stopped_by_user() -> bool {
    stopped_file().is_file()
}

/// Keeps or clears the user's STOP. Why: STOP sets it, LAUNCH clears it.
fn set_stopped_by_user(on: bool) {
    let file = stopped_file();
    let result = if on { file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&file, "")) } else { std::fs::remove_file(&file).or(Ok(())) };
    if let Err(error) = result {
        wbs_log::warn("IS-04", &format!("{}: {error}", file.display()));
    }
}

/// Tells if the supervision launches the toolkit now: the lab gate is open, Docker is ok, a container does not run,
/// the user did not press STOP, no action runs, and the last launch is RETRY or more ago (or there was none).
///
/// Why: one rule, which the watcher uses and the tests check.
fn should_launch(gate: bool, state: &ToolkitState, user_stopped: bool, since_last: Option<Duration>) -> bool {
    gate && state.docker == "ok" && !state.running.iter().all(|running| *running) && !user_stopped && state.busy.is_none() && since_last.is_none_or(|elapsed| elapsed >= RETRY)
}

/// Launches the toolkit when should_launch() says so, and counts the launches after the first.
/// Why: the watcher calls it after each check in the lab profile.
fn supervise() {
    let state = toolkit_state().clone();
    let since = supervision().last.map(|launched| launched.elapsed());
    if !should_launch(wbs_common::profile::gates().docker_extras, &state, stopped_by_user(), since) {
        return;
    }
    {
        let mut supervision = supervision();
        if supervision.last.is_some() {
            supervision.launches += 1;
        }
        supervision.last = Some(Instant::now());
    }
    wbs_log::information("IS-04", if since.is_some() { "NMOS toolkit: a container stopped; the lab profile launches it again" } else { "NMOS toolkit: the lab profile launches it" });
    let _ = run("launch".into(), launch);
}

/// Runs `docker <arguments>` with a time limit, and gives its output and exit code (None when it did not start).
///
/// Why: each check and each action calls the docker command.
fn docker(arguments: &[&str], seconds: u64) -> Option<(String, i32)> {
    let mut command = vec!["docker"];
    command.extend_from_slice(arguments);
    run_command_full(&command, Duration::from_secs(seconds))
}

/// Gives the reason why the daemon does not answer: "stopped" (not running) or "denied" (this user may not use it).
///
/// Why: each reason needs a different fix from the user.
fn daemon_why() -> &'static str {
    #[cfg(unix)]
    {
        match std::os::unix::net::UnixStream::connect("/var/run/docker.sock") {
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => "denied",
            _ => "stopped",
        }
    }
    #[cfg(not(unix))]
    {
        "stopped"
    }
}

/// Reads Docker's state (version, images, containers), keeps it, and announces or withdraws the registry.
///
/// Why: the watcher and each finished action call it, so that GET shows the true state.
fn check() {
    let (busy, error) = { let state = toolkit_state(); (state.busy.clone(), state.error.clone()) };
    let mut fresh = ToolkitState { busy, error, checked: true, ..Default::default() };
    match docker(&["version", "--format", "{{.Server.Version}}"], 6) {
        None => fresh.docker = "missing".into(),
        Some((output, 0)) => {
            fresh.docker = "ok".into();
            fresh.version = Some(output.trim().to_string());
            for (position, image) in [REGISTRY_IMAGE, TEST_IMAGE].iter().enumerate() {
                fresh.images[position] = docker(&["image", "inspect", "-f", "{{.Id}}", image], 6).is_some_and(|(_, exit_code)| exit_code == 0);
            }
            for (position, name) in [REGISTRY, TEST].iter().enumerate() {
                fresh.running[position] = docker(&["inspect", "-f", "{{.State.Running}}", name], 6).is_some_and(|(output, exit_code)| exit_code == 0 && output.trim() == "true");
            }
        }
        Some(_) => fresh.docker = daemon_why().into(),
    }
    let registry_runs = fresh.running[0];
    *toolkit_state() = fresh;
    // Announce only while the install profile announces (listen, local and a dry run do not). Else withdraw.
    announce(registry_runs && wbs_common::profile::announce());
}

/// Announces the registry on Bonjour, or withdraws it.
///
/// Why: the container cannot announce itself past the host's avahi. The Tap announces it while the container runs
/// and the Tap may announce.
fn announce(on: bool) {
    static FULL: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut announced = FULL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // Nothing to announce and nothing to withdraw: no Bonjour daemon (it joins 224.0.0.251; Tap #9 local only).
    if !on && announced.is_empty() {
        return;
    }
    let Some(daemon) = crate::mdns() else { return };
    if on && announced.is_empty() {
        let host = wbs_net::host_ip_version_4();
        let name = format!("Ward-Beck NMOS registry {}", wbs_sdp::host_name());
        let properties = [("api_proto", "http"), ("api_ver", "v1.0,v1.1,v1.2,v1.3"), ("api_auth", "false"), ("pri", "10")];
        for service_type in ["_nmos-register._tcp.local.", "_nmos-query._tcp.local."] {
            if let Ok(service) = mdns_sd::ServiceInfo::new(service_type, &name, &wbs_sdp::mdns_host(), host.to_string(), REGISTRY_PORT, &properties[..]) {
                let full = service.get_fullname().to_string();
                if daemon.register(service).is_ok() {
                    announced.push(full);
                }
            }
        }
        wbs_log::information("IS-04", &format!("NMOS toolkit registry announced at http://{host}:{REGISTRY_PORT}"));
    } else if !on && !announced.is_empty() {
        for full in announced.drain(..) {
            let _ = daemon.unregister(&full);
        }
        wbs_log::information("IS-04", "NMOS toolkit registry withdrawn");
    }
}

/// Starts the watcher thread. At shutdown, the thread withdraws the announcement.
///
/// Why: lib.rs start() calls it once. The watcher keeps the state and the announcement true.
pub fn start() {
    std::thread::Builder::new()
        .name("is04-toolkit".into())
        .spawn(|| {
            let mut last: Option<Instant> = None;
            while !wbs_common::is_shutting_down() {
                std::thread::sleep(Duration::from_millis(500));
                let watched = asked().lock().unwrap().is_some_and(|asked_at| asked_at.elapsed() < Duration::from_secs(30));
                let every = if watched || toolkit_state().busy.is_some() { 5 } else { 60 };
                if last.is_none_or(|checked_at| checked_at.elapsed() >= Duration::from_secs(every)) {
                    last = Some(Instant::now());
                    check();
                    supervise();
                    let state = toolkit_state().clone();
                    crate::nvidia::tick(docker, state.docker == "ok", state.running[0], stopped_by_user(), REGISTRY_PORT);
                }
            }
            announce(false);
        })
        .ok();
}

/// Tells if something else holds a port (the container was removed before). Why: launch gives a clear error then.
fn taken(port: u16) -> bool {
    std::net::TcpListener::bind(("0.0.0.0", port)).is_err()
}

/// Gives the runtime prompt for Docker's state (title, reason, commands), or null when Docker is ok.
///
/// Why: only the user can install or start Docker, or join the docker group, with sudo.
fn fix(state: &ToolkitState) -> Value {
    let linux = cfg!(target_os = "linux");
    match state.docker.as_str() {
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

/// GET /api/nmos-toolkit: the state, the fix and the links. It also marks the toolkit as asked.
///
/// Why: the TOOLKIT key on the IS-04, IS-07 and IS-12 modules polls it.
pub fn status() -> Value {
    *asked().lock().unwrap() = Some(Instant::now());
    let state = toolkit_state().clone();
    let host = wbs_net::host_ip_version_4();
    let installed = state.images.iter().all(|installed| *installed);
    let running = state.running.iter().all(|running| *running);
    let user_stopped = stopped_by_user();
    json!({
        "supervised": wbs_common::profile::gates().docker_extras && !user_stopped, "stopped_by_user": user_stopped,
        "restarts": supervision().launches,
        "checked": state.checked, "docker": state.docker, "version": state.version, "installed": installed, "running": running,
        "registry": state.running[0], "testing": state.running[1], "busy": state.busy, "error": state.error, "fix": fix(&state),
        "links": { "registry": format!("http://{host}:{REGISTRY_PORT}/admin/"), "testing": format!("http://{host}:{TEST_PORT}/"),
                   "query": format!("http://{host}:{REGISTRY_PORT}/x-nmos/query/") },
        "nvidia": crate::nvidia::status(host),
    })
}

/// Gives the toolkit's two containers as devices (GET /api/plugins): the nmos-cpp registry (:8010, announced by the
/// Tap while it runs) and the AMWA testing tool (:5000).
///
/// Why: the devices list shows what this plugin runs. The call is fast: it reads the watcher's last state, with no
/// docker call.
pub fn devices() -> Vec<wbs_plugin::Device> {
    devices_of(&toolkit_state())
}

/// Gives the two devices from a state. Why: devices() and the test use it.
fn devices_of(state: &ToolkitState) -> Vec<wbs_plugin::Device> {
    [(0, "registry", "NMOS REGISTRY", "nmos-registry", REGISTRY, REGISTRY_IMAGE, REGISTRY_PORT), (1, "testing", "NMOS TESTING", "nmos-testing", TEST, TEST_IMAGE, TEST_PORT)]
        .into_iter()
        .map(|(position, id, label, kind, container, image, port)| wbs_plugin::Device {
            id: id.into(),
            label: label.into(),
            kind: kind.into(),
            on: state.running[position],
            writes: Vec::new(),
            reads: Vec::new(),
            endpoints: vec![format!("/api/nmos-toolkit#{id}")],
            extra: json!({"container": container, "image": image, "installed": state.images[position], "port": port, "docker": state.docker, "busy": state.busy}),
        })
        .collect()
}

/// Sets the action that runs (None: no action) and its error. Why: GET shows what the toolkit does now.
fn set_busy(busy: Option<&str>, error: Option<String>) {
    let mut state = toolkit_state();
    state.busy = busy.map(str::to_string);
    if busy.is_some() || error.is_some() {
        state.error = error;
    }
}

/// Pulls one image (at most 30 minutes). Why: install() calls it for each image that is not there.
fn pull(image: &str) -> Result<(), String> {
    set_busy(Some(&format!("pulling {image}")), None);
    match docker(&["pull", "-q", image], 1800) {
        Some((_, 0)) => Ok(()),
        Some((_, exit_code)) => Err(format!("docker pull {image} failed ({exit_code})")),
        None => Err("docker did not start".into()),
    }
}

/// Pulls each image that is not installed. Why: the INSTALL key; launch() also calls it first.
fn install() -> Result<(), String> {
    for image in [REGISTRY_IMAGE, TEST_IMAGE] {
        if docker(&["image", "inspect", "-f", "{{.Id}}", image], 6).is_none_or(|(_, exit_code)| exit_code != 0) {
            pull(image)?;
        }
    }
    Ok(())
}

/// Installs the images if necessary, then starts the two containers again from new.
///
/// Why: the LAUNCH key. An old container is removed first; a port that something else holds stops the launch.
fn launch() -> Result<(), String> {
    install()?;
    for (name, image, port) in [(REGISTRY, REGISTRY_IMAGE, REGISTRY_PORT), (TEST, TEST_IMAGE, TEST_PORT)] {
        set_busy(Some(&format!("starting {name}")), None);
        let _ = docker(&["rm", "-f", name], 30);
        if taken(port) {
            return Err(format!("port {port} is taken by something else"));
        }
        match docker(&["run", "-d", "--name", name, "--network", "host", "--restart", "unless-stopped", image], 120) {
            Some((_, 0)) => wbs_log::information("IS-04", &format!("NMOS toolkit: {name} started ({image})")),
            Some((_, exit_code)) => return Err(format!("docker run {name} failed ({exit_code})")),
            None => return Err("docker did not start".into()),
        }
    }
    Ok(())
}

/// Removes the two containers, and holds the supervision until LAUNCH. Why: the TOOLKIT key, pressed while the
/// toolkit runs.
fn stop() -> Result<(), String> {
    set_stopped_by_user(true);
    set_busy(Some("stopping"), None);
    for name in [REGISTRY, TEST] {
        let _ = docker(&["rm", "-f", name], 60);
    }
    crate::nvidia::stop(docker);
    wbs_log::information("IS-04", "NMOS toolkit stopped");
    Ok(())
}

/// POST /api/nmos-toolkit {do: "install" | "launch" | "stop"}: starts the action in the background.
///
/// Why: an action can take minutes. GET shows how it goes. The call refuses an action while Docker is not ok or
/// while another action runs.
pub fn control(request: &Map<String, Value>) -> Result<Value, String> {
    let what = request.get("do").and_then(Value::as_str).unwrap_or("").to_string();
    let action: fn() -> Result<(), String> = match what.as_str() {
        "install" => install,
        "launch" => launch,
        "stop" => stop,
        _ => return Err("do: install | launch | stop".into()),
    };
    run(what.clone(), action)?;
    if what == "launch" {
        set_stopped_by_user(false);
    }
    Ok(json!({ "ok": true, "doing": request.get("do") }))
}

/// Starts `action` in the background, unless Docker is not ok or another action runs.
///
/// Why: control() (the keys) and supervise() (the lab profile) start the actions in the same way.
fn run(what: String, action: fn() -> Result<(), String>) -> Result<(), String> {
    {
        let state = toolkit_state();
        if state.docker != "ok" {
            return Err(format!("docker: {}", if state.docker.is_empty() { "not checked yet" } else { &state.docker }));
        }
        if let Some(busy) = &state.busy {
            return Err(format!("busy: {busy}"));
        }
    }
    set_busy(Some(&what), None);
    std::thread::Builder::new()
        .name("is04-toolkit-do".into())
        .spawn(move || {
            let result = action();
            if let Err(error) = &result {
                wbs_log::warn("IS-04", &format!("NMOS toolkit {what}: {error}"));
            }
            set_busy(None, result.err());
            check();
        })
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{should_launch, ToolkitState, RETRY};
    use std::time::Duration;

    #[test]
    fn supervision_rule() {
        let ok = ToolkitState { docker: "ok".into(), running: [true, false], ..Default::default() };
        assert!(should_launch(true, &ok, false, None), "the first launch: no wait");
        assert!(!should_launch(false, &ok, false, None), "not the lab profile");
        assert!(!should_launch(true, &ok, true, None), "the user pressed STOP");
        assert!(!should_launch(true, &ok, false, Some(Duration::from_secs(20))), "at most one launch each minute");
        assert!(should_launch(true, &ok, false, Some(RETRY)));
        assert!(!should_launch(true, &ToolkitState { running: [true, true], ..ok.clone() }, false, None), "both run");
        assert!(!should_launch(true, &ToolkitState { docker: "denied".into(), ..ok.clone() }, false, None), "docker not ok");
        assert!(!should_launch(true, &ToolkitState { busy: Some("pulling".into()), ..ok }, false, None), "an action runs");
    }

    #[test]
    fn devices_registry_and_testing() {
        let state = super::ToolkitState { running: [true, false], images: [true, true], ..Default::default() };
        let devices = super::devices_of(&state);
        assert_eq!(devices.iter().map(|device| device.id.as_str()).collect::<Vec<_>>(), ["registry", "testing"]);
        assert!(devices[0].on && !devices[1].on);
        assert_eq!((devices[0].extra["port"].as_u64(), devices[1].extra["port"].as_u64()), (Some(8010), Some(5000)));
        assert_eq!(devices[0].endpoints, ["/api/nmos-toolkit#registry"]);
    }
}
