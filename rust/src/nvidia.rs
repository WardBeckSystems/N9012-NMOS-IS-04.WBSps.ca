// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The NVIDIA NMOS (Networked Media Open Specifications) controller in Docker (Tap #12, docs/INSTALL-PROFILES.md item 13): the lab profile runs NVIDIA's
//! Holoscan for Media "controller-ui" against the toolkit's registry, so that the lab can commission the Tap from it.
//!
//! Why a separate file: the NVIDIA controller is one job, apart from the AMWA (Advanced Media Workflow Association) toolkit (toolkit.rs). toolkit.rs calls
//! `tick` from its watcher, `stop` from its STOP and `status` from its GET.
//!
//! The rules:
//! - The Tap never pulls the image. NVIDIA's terms (the NVIDIA AI Product Agreement on NGC (NVIDIA GPU
//!   Cloud)) are accepted by the person who signs in to NGC and pulls: `install.sh --profile lab` asks for the NGC API
//!   (Application Programming Interface) key, runs `docker login nvcr.io`
//!   and pulls. The Tap stores no key. With no image, GET gives the commands in `fix`.
//! - No NVIDIA registry: the controller reads any IS-04 registry, so it reads the toolkit's nmos-cpp on :8010.
//! - The container: `wbs-nv-controller`, `-p <port>:80` (WBS_NV_CONTROLLER_PORT, default 3000), and its
//!   configuration file `config.json` ({"NMOSRegistryBaseUrl": "http://<host>:8010"}) written beside tap.json and mounted read only.
//! - Launched in the lab profile when Docker is ok, the image is there, the registry runs and the user did not press
//!   STOP; again at most once a minute when it stops. No GPU (Graphics Processing Unit) is needed (a web page on nginx).

use serde_json::{json, Value};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// The image of the NVIDIA controller, pinned (NGC catalog, holoscan-for-media/controller-ui, latest tag 0.8.0 on
/// 2026-12-12). Why: a moving tag could change the controller under the lab.
pub(crate) const NVIDIA_IMAGE: &str = "nvcr.io/nvidia/holoscan-for-media/controller-ui:0.8.0";
/// The container name. Why: check, launch and stop find the container by it.
pub(crate) const NVIDIA_CONTAINER: &str = "wbs-nv-controller";
/// Where the image reads its configuration. Why: the bind mount of config.json.
const NVIDIA_CONFIGURATION_INSIDE: &str = "/usr/share/nginx/html/config/config.json";
/// The shortest time between two launches. Why: a container that fails must not loop.
const RETRY: Duration = Duration::from_secs(60);

/// The controller's state as the watcher last saw it. Why: GET reads it with no docker call.
#[derive(Default, Clone)]
pub(crate) struct NvidiaController {
    pub(crate) installed: bool,
    pub(crate) running: bool,
    pub(crate) error: Option<String>,
    last: Option<Instant>,
}

/// Locks the controller's state. Why: the watcher writes it and GET reads it.
fn nvidia_state() -> MutexGuard<'static, NvidiaController> {
    static STATE: OnceLock<Mutex<NvidiaController>> = OnceLock::new();
    STATE.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Gives the port of the controller's page: WBS_NV_CONTROLLER_PORT, default 3000. Why: the run and the link use it.
pub(crate) fn port() -> u16 {
    std::env::var("WBS_NV_CONTROLLER_PORT").ok().and_then(|text| text.trim().parse().ok()).unwrap_or(3000)
}

/// Gives the controller's configuration: the toolkit's registry on this host. Why: the controller lists what it finds there.
pub(crate) fn configuration(host: std::net::Ipv4Addr, registry_port: u16) -> Value {
    json!({"NMOSRegistryBaseUrl": format!("http://{host}:{registry_port}")})
}

/// Gives the file of the controller's configuration (beside tap.json). Why: it is mounted into the container.
fn configuration_file() -> std::path::PathBuf {
    wbs_common::profile::configuration_path().with_file_name("nv-controller-config.json")
}

/// Tells if the watcher launches the controller now: the lab gate, Docker ok, the image there, the registry running,
/// the controller not running, no STOP from the user, and the last launch RETRY or more ago (or none).
///
/// Why: one rule, which `tick` uses and the test checks.
pub(crate) fn should_launch(gate: bool, docker_ok: bool, registry: bool, state: &NvidiaController, user_stopped: bool, since_last: Option<Duration>) -> bool {
    gate && docker_ok && registry && state.installed && !state.running && !user_stopped && since_last.is_none_or(|elapsed| elapsed >= RETRY)
}

/// Reads the controller's image and container, then launches it when `should_launch` says so.
///
/// Why: the toolkit's watcher calls it after each check; `docker` is the toolkit's docker runner.
pub(crate) fn tick(docker: fn(&[&str], u64) -> Option<(String, i32)>, docker_ok: bool, registry: bool, user_stopped: bool, registry_port: u16) {
    let gate = wbs_common::profile::gates().docker_extras;
    if docker_ok {
        let installed = docker(&["image", "inspect", "-f", "{{.Id}}", NVIDIA_IMAGE], 6).is_some_and(|(_, exit_code)| exit_code == 0);
        let running = docker(&["inspect", "-f", "{{.State.Running}}", NVIDIA_CONTAINER], 6).is_some_and(|(output, exit_code)| exit_code == 0 && output.trim() == "true");
        let mut state = nvidia_state();
        (state.installed, state.running) = (installed, running);
    }
    let state = nvidia_state().clone();
    if !should_launch(gate, docker_ok, registry, &state, user_stopped, state.last.map(|launched| launched.elapsed())) {
        return;
    }
    nvidia_state().last = Some(Instant::now());
    let launched = launch(docker, registry_port);
    if let Err(error) = &launched {
        wbs_log::warn("IS-04", &format!("NVIDIA controller: {error}"));
    }
    nvidia_state().error = launched.err();
}

/// Writes the configuration and starts the controller from new. Why: `tick` in the lab profile.
fn launch(docker: fn(&[&str], u64) -> Option<(String, i32)>, registry_port: u16) -> Result<(), String> {
    let file = configuration_file();
    let configuration_text = configuration(wbs_net::host_ip_version_4(), registry_port).to_string();
    file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&file, configuration_text)).map_err(|error| format!("{}: {error}", file.display()))?;
    let _ = docker(&["rm", "-f", NVIDIA_CONTAINER], 30);
    let publish = format!("{}:80", port());
    let mount = format!("{}:{NVIDIA_CONFIGURATION_INSIDE}:ro", file.display());
    match docker(&["run", "-d", "--name", NVIDIA_CONTAINER, "--restart", "unless-stopped", "-p", &publish, "-v", &mount, NVIDIA_IMAGE], 120) {
        Some((_, 0)) => {
            wbs_log::information("IS-04", &format!("NVIDIA controller started on :{} ({NVIDIA_IMAGE})", port()));
            Ok(())
        }
        Some((_, exit_code)) => Err(format!("docker run {NVIDIA_CONTAINER} failed ({exit_code})")),
        None => Err("docker did not start".into()),
    }
}

/// Removes the controller. Why: the toolkit's STOP stops the whole lab toolkit.
pub(crate) fn stop(docker: fn(&[&str], u64) -> Option<(String, i32)>) {
    let _ = docker(&["rm", "-f", NVIDIA_CONTAINER], 60);
    nvidia_state().running = false;
}

/// Gives {image, installed, running, url, error, fix} for GET /api/nmos-toolkit. `fix` gives the commands when the
/// image is not there.
///
/// Why: the TOOLKIT key shows the NVIDIA controller beside the AMWA toolkit, and only the user can pull it.
pub(crate) fn status(host: std::net::Ipv4Addr) -> Value {
    let state = nvidia_state().clone();
    let fix = (!state.installed).then(|| json!({
        "title": "Pull the NVIDIA NMOS controller",
        "why": "It is on NVIDIA NGC under the NVIDIA AI Product Agreement. Sign in with your NGC API key (that accepts the terms), then pull it. The TAP keeps no key.",
        "options": [{"label": "Pull it", "note": "user name $oauthtoken, password your NGC API key", "command": format!("docker login nvcr.io -u '$oauthtoken' && docker pull {NVIDIA_IMAGE}")}],
    }));
    json!({"image": NVIDIA_IMAGE, "installed": state.installed, "running": state.running, "url": format!("http://{host}:{}/", port()), "error": state.error, "fix": fix})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_rule() {
        let state = NvidiaController { installed: true, ..Default::default() };
        assert!(should_launch(true, true, true, &state, false, None));
        assert!(!should_launch(false, true, true, &state, false, None), "not the lab profile");
        assert!(!should_launch(true, true, false, &state, false, None), "no registry to read");
        assert!(!should_launch(true, true, true, &NvidiaController::default(), false, None), "the Tap never pulls the image");
        assert!(!should_launch(true, true, true, &state, true, None), "the user pressed STOP");
        assert!(!should_launch(true, true, true, &state, false, Some(Duration::from_secs(5))), "at most once a minute");
        assert!(!should_launch(true, true, true, &NvidiaController { running: true, ..state.clone() }, false, None), "it runs");

    }

    #[test]
    fn configuration_points_at_the_registry() {
        assert_eq!(configuration("10.0.0.5".parse().unwrap(), 8010), json!({"NMOSRegistryBaseUrl": "http://10.0.0.5:8010"}));
    }
}
