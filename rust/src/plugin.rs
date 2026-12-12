// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! NMOS IS-04 plugs in /api/is04 (everything found) and /api/nmos-toolkit (the registry, controller and testing in Docker).

use wbs_plugin::reply::loads_obj;
use wbs_plugin::{json_reply, Plugin, RouteResult};

struct Is04;

impl Plugin for Is04 {
    wbs_plugin::endpoints!();
    fn name(&self) -> &'static str {
        "is04"
    }
    /// The NMOS toolkit's containers (the registry, the testing tool). What it finds out there is other devices.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::toolkit::devices()
    }
    fn start(&self) {
        crate::start();
    }
    fn get(&self, path: &str, query: &str) -> Option<RouteResult> {
        match path {
            "/api/is04" => Some(Ok(json_reply(&crate::store::status(query)))),
            "/api/nmos-toolkit" => Some(Ok(json_reply(&crate::toolkit::status()))),
            _ => None,
        }
    }
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        match path {
            "/api/is04" => Some(loads_obj(body).and_then(|d| crate::store::control(&d)).map(|v| json_reply(&v))),
            "/api/nmos-toolkit" => Some(loads_obj(body).and_then(|d| crate::toolkit::control(&d)).map(|v| json_reply(&v))),
            _ => None,
        }
    }
}

/// Plug NMOS IS-04 into the host.
pub fn plug() {
    wbs_plugin::register(&Is04);
}
