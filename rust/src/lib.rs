// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! NMOS (Networked Media Open Specifications) IS-04: a rack of the Discovery bay, and the NMOS toolkit in Docker.
//!
//! Why: the user asked for both (user, 2026-12-09: "there should also be an NMOS-04 and 05 rack... each needs a
//! listing of all things found discovered", and "i would like to be able to install and launch docker to install
//! the NMOS toolkit").
//!
//! Files:
//! - store.rs: the store of each IS-04 resource on the network. It reads the nodes (Bonjour `_nmos-node._tcp`, their
//!   Node API (Application Programming Interface)) and the registries (`_nmos-query._tcp`, their Query API), and
//!   merges the resources by id. It reads only while a client asks /api/is04 (the tab shows), each 20 seconds. A resource not seen for 1 minute goes.
//!   POST /api/is04 {add: "http://host:port"} | {remove: "http://host:port"} adds or removes a Node or Query API by hand.
//! - list.rs: the reply of GET /api/is04?node=<id>&nodes=<page>&devices=<page>…&open=<kind>/<id>&rows=8.
//! - toolkit.rs: the NMOS toolkit in Docker. It has Sony's nmos-cpp registry (Registration + Query API :8010, the
//!   nmos-js controller at /admin) and the AMWA (Advanced Media Workflow Association) NMOS testing tool (:5000), both with --network host. The Tap
//!   announces the registry on Bonjour, because the container's own announcement does not get past the host's avahi.
//!   GET /api/nmos-toolkit gives {docker, images, running, busy, error, fix, links}.
//!   POST /api/nmos-toolkit {do: "install" | "launch" | "stop"} starts an action.
//! - nvidia.rs: NVIDIA's NMOS controller (Holoscan for Media controller-ui) against that registry, in the lab profile
//!   only, when the user has pulled its image (GET /api/nmos-toolkit `nvidia`).
//! - plugin.rs: the plugin that connects the crate to the Tap host.
//!
//! Example: the JSON (JavaScript Object Notation) of GET /api/is04 in Rust. Call `start()` first to find what is on the network.
//!
//! ```
//! use wbs_is04::store::{family, group_of, status};
//!
//! // The same query as GET /api/is04?kind=senders&rows=8: one page of the senders found.
//! let reply = status("kind=senders&rows=8");
//! let senders = &reply["kinds"]["senders"];
//! println!("{} senders on {} pages", senders["total"], senders["pages"]);
//! assert_eq!(senders["total"], 0); // nothing is found before start()
//!
//! // The two steps of a list's ‹ › keys.
//! assert_eq!(group_of("A566 BUS 1"), "A566");
//! assert_eq!(family("A566 BUS 1"), "A566 BUS");
//! ```

mod list;
mod nvidia;
pub mod plugin;
pub mod store;
pub mod toolkit;

pub use plugin::plug;

use std::sync::OnceLock;

/// Gives this module's own Bonjour daemon, or None when Bonjour does not start.
///
/// Why: store.rs browses nodes and registries with it, and toolkit.rs announces the toolkit's registry with it.
pub(crate) fn mdns() -> Option<&'static mdns_sd::ServiceDaemon> {
    static DAEMON: OnceLock<Option<mdns_sd::ServiceDaemon>> = OnceLock::new();
    DAEMON.get_or_init(|| match mdns_sd::ServiceDaemon::new() {
        Ok(daemon) => Some(daemon),
        Err(error) => {
            wbs_log::warn("IS-04", &format!("Bonjour off: {error}"));

            None
        }
    })
    .as_ref()
}

/// Starts the finders and the toolkit's watcher. Why: plugin.rs calls it when the Tap starts the plugin.
pub fn start() {
    store::start();
    toolkit::start();
}
