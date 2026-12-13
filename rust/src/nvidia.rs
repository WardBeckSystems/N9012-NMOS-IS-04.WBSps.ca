// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The NVIDIA NMOS controller in Docker (Tap #12, docs/INSTALL-PROFILES.md item 13): the lab profile runs NVIDIA's
//! Holoscan for Media "controller-ui" against the toolkit's registry, so that the lab can commission the Tap from it.
//!
//! Why a separate file: the NVIDIA controller is one job, apart from the AMWA toolkit (toolkit.rs). toolkit.rs calls
//! `tick` from its watcher, `stop` from its STOP and `status` from its GET.
//!
//! The rules:
//! - The Tap never pulls the image. NVIDIA's terms (the NVIDIA AI Product Agreement on NGC) are accepted by the person
//!   who signs in to NGC and pulls: `install.sh --profile lab` asks for the NGC API key, runs `docker login nvcr.io`
//!   and pulls. The Tap stores no key. With no image, GET gives the commands in `fix`.
//! - No NVIDIA registry: the controller reads any IS-04 registry, so it reads the toolkit's nmos-cpp on :8010.
//! - The container: `wbs-nv-controller`, `-p <port>:80` (WBS_NV_CONTROLLER_PORT, default 3000), and its
//!   `config.json` ({"NMOSRegistryBaseUrl": "http://<host>:8010"}) written beside tap.json and mounted read only.
//! - Launched in the lab profile when Docker is ok, the image is there, the registry runs and the user did not press
//!   STOP; again at most once a minute when it stops. No GPU is needed (a web page on nginx).

use serde_json::{json, Value};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// The image of the NVIDIA controller, pinned (NGC catalog, holoscan-for-media/controller-ui, latest tag 0.8.0 on
/// 2026-12-12). Why: a moving tag could change the controller under the lab.
pub(crate) const NV_IMAGE: &str = "nvcr.io/nvidia/holoscan-for-media/controller-ui:0.8.0";
/// The container name. Why: check, launch and stop find the container by it.
pub(crate) const NV: &str = "wbs-nv-controller";
/// Where the image reads its config. Why: the bind mount of config.json.
const NV_CONFIG_IN: &str = "/usr/share/nginx/html/config/config.json";
/// The shortest time between two launches. Why: a container that fails must not loop.
const RETRY: Duration = Duration::from_secs(60);

/// The controller's state as the watcher last saw it. Why: GET reads it with no docker call.
#[derive(Default, Clone)]
pub(crate) struct Nv {
    pub(crate) installed: bool,
    pub(crate) running: bool,
    pub(crate) error: Option<String>,
    last: Option<Instant>,
}

/// Locks the controller's state. Why: the watcher writes it and GET reads it.
fn nv() -> MutexGuard<'static, Nv> {
    static S: OnceLock<Mutex<Nv>> = OnceLock::new();
    S.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// Gives the port of the controller's page: WBS_NV_CONTROLLER_PORT, default 3000. Why: the run and the link use it.
pub(crate) fn port() -> u16 {
    std::env::var("WBS_NV_CONTROLLER_PORT").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(3000)
}

/// Gives the controller's config: the toolkit's registry on this host. Why: the controller lists what it finds there.
pub(crate) fn config(host: std::net::Ipv4Addr, reg_port: u16) -> Value {
    json!({"NMOSRegistryBaseUrl": format!("http://{host}:{reg_port}")})
}

/// Gives the file of the controller's config (beside tap.json). Why: it is mounted into the container.
fn config_file() -> std::path::PathBuf {
    wbs_common::profile::config_path().with_file_name("nv-controller-config.json")
}

/// Tells if the watcher launches the controller now: the lab gate, Docker ok, the image there, the registry running,
/// the controller not running, no STOP from the user, and the last launch RETRY or more ago (or none).
///
/// Why: one rule, which `tick` uses and the test checks.
pub(crate) fn should_launch(gate: bool, docker_ok: bool, registry: bool, s: &Nv, user_stopped: bool, since_last: Option<Duration>) -> bool {
    gate && docker_ok && registry && s.installed && !s.running && !user_stopped && since_last.is_none_or(|d| d >= RETRY)
}

/// Reads the controller's image and container, then launches it when `should_launch` says so.
///
/// Why: the toolkit's watcher calls it after each check; `docker` is the toolkit's docker runner.
pub(crate) fn tick(docker: fn(&[&str], u64) -> Option<(String, i32)>, docker_ok: bool, registry: bool, user_stopped: bool, reg_port: u16) {
    let gate = wbs_common::profile::gates().docker_extras;
    if docker_ok {
        let installed = docker(&["image", "inspect", "-f", "{{.Id}}", NV_IMAGE], 6).is_some_and(|(_, c)| c == 0);
        let running = docker(&["inspect", "-f", "{{.State.Running}}", NV], 6).is_some_and(|(o, c)| c == 0 && o.trim() == "true");
        let mut s = nv();
        (s.installed, s.running) = (installed, running);
    }
    let s = nv().clone();
    if !should_launch(gate, docker_ok, registry, &s, user_stopped, s.last.map(|t| t.elapsed())) {
        return;
    }
    nv().last = Some(Instant::now());
    let r = launch(docker, reg_port);
    if let Err(e) = &r {
        wbs_log::warn("IS-04", &format!("NVIDIA controller: {e}"));
    }
    nv().error = r.err();
}

/// Writes the config and starts the controller from new. Why: `tick` in the lab profile.
fn launch(docker: fn(&[&str], u64) -> Option<(String, i32)>, reg_port: u16) -> Result<(), String> {
    let f = config_file();
    let cfg = config(wbs_net::host_v4(), reg_port).to_string();
    f.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&f, cfg)).map_err(|e| format!("{}: {e}", f.display()))?;
    let _ = docker(&["rm", "-f", NV], 30);
    let publish = format!("{}:80", port());
    let mount = format!("{}:{NV_CONFIG_IN}:ro", f.display());
    match docker(&["run", "-d", "--name", NV, "--restart", "unless-stopped", "-p", &publish, "-v", &mount, NV_IMAGE], 120) {
        Some((_, 0)) => {
            wbs_log::info("IS-04", &format!("NVIDIA controller started on :{} ({NV_IMAGE})", port()));
            Ok(())
        }
        Some((_, c)) => Err(format!("docker run {NV} failed ({c})")),
        None => Err("docker did not start".into()),
    }
}

/// Removes the controller. Why: the toolkit's STOP stops the whole lab toolkit.
pub(crate) fn stop(docker: fn(&[&str], u64) -> Option<(String, i32)>) {
    let _ = docker(&["rm", "-f", NV], 60);
    nv().running = false;
}

/// Gives {image, installed, running, url, error, fix} for GET /api/nmos-toolkit. `fix` gives the commands when the
/// image is not there.
///
/// Why: the TOOLKIT key shows the NVIDIA controller beside the AMWA toolkit, and only the user can pull it.
pub(crate) fn status(host: std::net::Ipv4Addr) -> Value {
    let s = nv().clone();
    let fix = (!s.installed).then(|| json!({
        "title": "Pull the NVIDIA NMOS controller",
        "why": "It is on NVIDIA NGC under the NVIDIA AI Product Agreement. Sign in with your NGC API key (that accepts the terms), then pull it. The TAP keeps no key.",
        "options": [{"label": "Pull it", "note": "user name $oauthtoken, password your NGC API key", "command": format!("docker login nvcr.io -u '$oauthtoken' && docker pull {NV_IMAGE}")}],
    }));
    json!({"image": NV_IMAGE, "installed": s.installed, "running": s.running, "url": format!("http://{host}:{}/", port()), "error": s.error, "fix": fix})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_rule() {
        let s = Nv { installed: true, ..Default::default() };
        assert!(should_launch(true, true, true, &s, false, None));
        assert!(!should_launch(false, true, true, &s, false, None), "not the lab profile");
        assert!(!should_launch(true, true, false, &s, false, None), "no registry to read");
        assert!(!should_launch(true, true, true, &Nv::default(), false, None), "the Tap never pulls the image");
        assert!(!should_launch(true, true, true, &s, true, None), "the user pressed STOP");
        assert!(!should_launch(true, true, true, &s, false, Some(Duration::from_secs(5))), "at most once a minute");
        assert!(!should_launch(true, true, true, &Nv { running: true, ..s.clone() }, false, None), "it runs");
    }

    #[test]
    fn config_points_at_the_registry() {
        assert_eq!(config("10.0.0.5".parse().unwrap(), 8010), json!({"NMOSRegistryBaseUrl": "http://10.0.0.5:8010"}));
    }
}
