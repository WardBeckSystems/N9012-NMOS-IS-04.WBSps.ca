// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! NMOS IS-04, a rack of the Discovery bay (user, 2026-12-09: "there should also be an NMOS-04 and 05 rack... each
//! needs a listing of all things found discovered"), and the NMOS toolkit ("i would like to be able to install and
//! launch docker to install the NMOS toolkit").
//!
//! store.rs    every IS-04 resource out there: nodes (Bonjour `_nmos-node._tcp`, their Node API) and registries
//!             (`_nmos-query._tcp`, their Query API), merged by id. Looked at only while /api/is04 is asked (the
//!             tab shows), every 20 s; a resource unseen for a minute goes.
//!             GET  /api/is04?node=<id>&nodes=<page>&devices=<page>…&open=<kind>/<id>&rows=8
//!             POST /api/is04 {add: "http://host:port"} | {remove: "http://host:port"}   (a Node or Query API by hand)
//! toolkit.rs  the NMOS toolkit in Docker: Sony's nmos-cpp registry (Registration + Query API :8010, the nmos-js
//!             controller at /admin) and the AMWA NMOS testing tool (:5000), both --network host. The TAP announces
//!             the registry on Bonjour (the container's own announcement does not get past the host's avahi).
//!             GET  /api/nmos-toolkit   {docker, images, running, busy, error, fix, links}
//!             POST /api/nmos-toolkit {do: "install" | "launch" | "stop"}

pub mod plugin;
pub mod store;
pub mod toolkit;

pub use plugin::plug;

use std::sync::OnceLock;

/// This module's own Bonjour daemon (browsing nodes and registries, announcing the toolkit's registry).
pub(crate) fn mdns() -> Option<&'static mdns_sd::ServiceDaemon> {
    static D: OnceLock<Option<mdns_sd::ServiceDaemon>> = OnceLock::new();
    D.get_or_init(|| match mdns_sd::ServiceDaemon::new() {
        Ok(d) => Some(d),
        Err(e) => {
            wbs_log::warn("IS-04", &format!("Bonjour off: {e}"));
            None
        }
    })
    .as_ref()
}

/// Start the finders and the toolkit's watcher.
pub fn start() {
    store::start();
    toolkit::start();
}
