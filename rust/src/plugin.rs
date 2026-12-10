// Copyright (c) 2016 Tony Kuzub. All rights reserved. Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). Distribution and reuse, in part or in any form, is strictly frowned upon; usage and permissions: 1@like.audio
//! NMOS IS-04 plugs in /api/is04 (everything found) and /api/nmos-toolkit (the registry, controller and testing in Docker).

use wbs_plugin::reply::loads_obj;
use wbs_plugin::{json_reply, Plugin, RouteResult};

struct Is04;

impl Plugin for Is04 {
    fn name(&self) -> &'static str {
        "is04"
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
