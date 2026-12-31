// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The plugin of NMOS (Networked Media Open Specifications) IS-04: /api/is04 (each resource found) and /api/nmos-toolkit (the registry, the controller and
//! the testing tool in Docker).
//!
//! Why it is a separate file: the Tap host knows a module only through its Plugin. lib.rs re-exports plug(), and the
//! host calls it.

use wbs_plugin::reply::loads_object;
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The IS-04 plugin. Why: the Tap host calls its routes, its devices and its start.
struct Is04;

impl Plugin for Is04 {
    wbs_plugin::endpoints!();
    /// Gives the plugin's name. Why: the host lists the plugin by it.
    fn name(&self) -> &'static str {
        "is04"
    }
    /// Gives the NMOS toolkit's containers (the registry, the testing tool). Why: the resources found on the network
    /// belong to other devices; only the toolkit runs on this machine.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::toolkit::devices()
    }
    /// Starts the finders and the toolkit's watcher. Why: the host starts each plugin one time.
    fn start(&self) {
        crate::start();
    }
    /// Answers GET /api/is04 and GET /api/nmos-toolkit. Why: the faces poll them.
    fn get(&self, path: &str, query: &str) -> Option<RouteResult> {
        match path {
            "/api/is04" => Some(Ok(json_reply(&crate::store::status(query)))),
            "/api/nmos-toolkit" => Some(Ok(json_reply(&crate::toolkit::status()))),
            _ => None,
        }
    }
    /// Answers POST /api/is04 and POST /api/nmos-toolkit. Why: the faces add APIs and start toolkit actions.
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        match path {
            "/api/is04" => Some(loads_object(body).and_then(|request| crate::store::control(&request)).map(|reply| json_reply(&reply))),
            "/api/nmos-toolkit" => Some(loads_object(body).and_then(|request| crate::toolkit::control(&request)).map(|reply| json_reply(&reply))),

            _ => None,
        }
    }
}

/// Registers the IS-04 plugin with the host. Why: the host calls it for each module that it builds in.
pub fn plug() {
    wbs_plugin::register(&Is04);
}
