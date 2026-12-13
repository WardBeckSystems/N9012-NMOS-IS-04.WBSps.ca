// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The store of each IS-04 resource on the network, and the threads that fill it.
//!
//! The store reads these APIs:
//! - The Node APIs that Bonjour finds (`_nmos-node._tcp`).
//! - The Query APIs of the registries that Bonjour finds (`_nmos-query._tcp`).
//! - The APIs that the user adds by hand (kept in is04.json).
//! - This Tap's own NMOS nodes, on 127.0.0.1.
//!
//! The reader reads each API each 20 s, but only while a client asks GET /api/is04. Thus nothing is read while the
//! tab is off screen. The store merges resources by id: a node that is registered and also heard shows both
//! sources. A resource that the store does not see for 1 min goes out of the store.
//!
//! Why it is a separate file: this file finds and reads the resources. list.rs makes the reply of GET /api/is04 from
//! the store. lib.rs starts the threads, and plugin.rs calls status() and control().

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

pub use crate::list::{family, group_of, status};

/// The six IS-04 resource kinds, in their order on the rack.
///
/// Why: the reader, the reply and the face all use this order.
pub const KINDS: [&str; 6] = ["nodes", "devices", "sources", "flows", "senders", "receivers"];
/// The number of rows on a page. Why: an M498 module shows 8 rows.
pub(crate) const ROWS: usize = 8;
/// The time between two reads of each API (while a client asks). Why: the lists change slowly.
const EVERY: Duration = Duration::from_secs(20);
/// The reader continues while the last ask is newer than this. Why: no read while the tab is off screen.
const ASKED_FOR: Duration = Duration::from_secs(30);
/// A resource that is not seen for this time goes out of the store. Why: removed devices must leave the lists.
const FORGET: Duration = Duration::from_secs(60);
/// The maximum number of pages that the reader follows on one registry. Why: a bad `Link` header must not loop.
const MAX_PAGES: usize = 200;

/// An API to read: a node's Node API or a registry's Query API.
///
/// Why: the store keeps each API with the result of its last read, for the APIS module.
#[derive(Clone)]
struct Api {
    /// "node" | "query"
    kind: &'static str,
    /// http://host:port
    base: String,
    name: String,
    /// True when the user added the API by hand.
    manual: bool,
    /// The result of the last read: the version, the number of resources, and the error.
    ver: Option<String>,
    count: usize,
    error: Option<String>,
}

/// One resource found: its JSON, the APIs that gave it, and when the reader last saw it.
///
/// Why: the same resource can come from a node and from a registry. The store keeps one copy and the names of both.
pub(crate) struct Res {
    pub(crate) json: Value,
    /// The names of the APIs that the reader read it from.
    pub(crate) from: Vec<String>,
    seen: Instant,
}

/// The state of the store: the APIs, the resources, and the reader's times.
///
/// Why: the Bonjour threads, the reader and the API share this state through one mutex.
#[derive(Default)]
pub(crate) struct Store {
    apis: HashMap<String, Api>,
    /// kind → id → resource
    pub(crate) res: HashMap<&'static str, HashMap<String, Res>>,
    /// The time of the last GET /api/is04.
    pub(crate) asked: Option<Instant>,
    /// True while the reader reads.
    pub(crate) reading: bool,
    /// The end of the last read.
    pub(crate) last: Option<Instant>,
}

/// Locks the one store. Why: all threads and the API use the same store; a poisoned lock is used as it is.
pub(crate) fn store() -> MutexGuard<'static, Store> {
    static S: OnceLock<Mutex<Store>> = OnceLock::new();
    S.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// Gives the file that keeps the APIs added by hand (beside the log, or `WBS_IS04_FILE`).
///
/// Why: the APIs added by hand must stay after the Tap starts again.
fn file() -> std::path::PathBuf {
    std::env::var("WBS_IS04_FILE").map(Into::into).unwrap_or_else(|_| wbs_log::log_path().with_file_name("is04.json"))
}

/// Writes the APIs added by hand into the file. Why: control() calls it after each add or remove.
fn save_manual(s: &Store) {
    let list: Vec<Value> = s.apis.values().filter(|a| a.manual).map(|a| json!({ "base": a.base, "kind": a.kind })).collect();
    let _ = std::fs::write(file(), json!({ "manual": list }).to_string());
}

/// Adds an API to the store, when it is not there yet. Why: start() and control() add the APIs given by hand.
fn add_api(s: &mut Store, kind: &'static str, base: &str, name: &str, manual: bool) {
    let base = base.trim_end_matches('/').to_string();
    s.apis.entry(format!("{kind} {base}")).or_insert(Api { kind, base, name: name.into(), manual, ver: None, count: 0, error: None });
}

/// Loads the APIs added by hand, and starts the two Bonjour finders and the reader.
///
/// Why: lib.rs start() calls it once when the Tap starts.
pub fn start() {
    if let Ok(t) = std::fs::read_to_string(file()) {
        if let Ok(v) = serde_json::from_str::<Value>(&t) {
            let mut s = store();
            for m in v["manual"].as_array().into_iter().flatten() {
                let Some(b) = m["base"].as_str() else { continue };
                add_api(&mut s, if m["kind"] == "query" { "query" } else { "node" }, b, b, true);
            }
        }
    }
    for (ty, kind) in [("_nmos-node._tcp.local.", "node"), ("_nmos-query._tcp.local.", "query")] {
        std::thread::Builder::new().name(format!("is04-{kind}")).spawn(move || browse(ty, kind)).ok();
    }
    std::thread::Builder::new().name("is04-read".into()).spawn(reader).ok();
}

/// Browses one Bonjour service type, and adds or removes its APIs in the store.
///
/// Why: NMOS nodes and registries announce their APIs on Bonjour. The thread runs while the Tap runs.
fn browse(ty: &'static str, kind: &'static str) {
    // Local only (Tap #9): no Bonjour browse.
    if !wbs_common::profile::receive() {
        return;
    }
    let Some(d) = crate::mdns() else { return };
    let Ok(rx) = d.browse(ty) else { return };
    while let Ok(ev) = rx.recv() {
        match ev {
            mdns_sd::ServiceEvent::ServiceResolved(info) => {
                let addrs = info.get_addresses_v4();
                let Some(ip) = addrs.iter().find(|a| !a.is_loopback()).or(addrs.iter().next()) else { continue };
                let full = info.get_fullname().to_string();
                let name = full.split("._").next().unwrap_or(&full).replace("\\032", " ");
                let mut s = store();
                s.apis.insert(full, Api { kind, base: format!("http://{ip}:{}", info.get_port()), name, manual: false, ver: None, count: 0, error: None });
            }
            mdns_sd::ServiceEvent::ServiceRemoved(_, full) => {
                store().apis.remove(&full);
            }
            _ => {}
        }
    }
}

/// Makes the HTTP agent of the reader (3 s to connect, 20 s for a reply). Why: a dead API must not stop the reader.
fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(3)).timeout(Duration::from_secs(20)).build()
}

/// Gets one URL as JSON, with the next page from its `Link` header. Why: each read of an API uses it.
fn get(a: &ureq::Agent, url: &str) -> Result<(Value, Option<String>), String> {
    let r = a.get(url).call().map_err(|e| e.to_string())?;
    let next = r.header("Link").and_then(next_link);
    let t = r.into_string().map_err(|e| e.to_string())?;
    Ok((serde_json::from_str(&t).map_err(|e| e.to_string())?, next))
}

/// Gives the URL in a Query API's `Link: <…>; rel="next"`. Why: a registry gives its resources in pages.
fn next_link(h: &str) -> Option<String> {
    h.split(',').find(|p| p.contains("rel=\"next\"")).and_then(|p| Some(p.split('<').nth(1)?.split('>').next()?.to_string()))
}

/// Gives the newest v1.x that an API offers (`…/x-nmos/node/` lists them). Why: the reader uses the newest version.
fn newest(a: &ureq::Agent, url: &str) -> Result<String, String> {
    let (v, _) = get(a, url)?;
    let mut vs: Vec<String> = v.as_array().ok_or("not a version list")?.iter().filter_map(|x| x.as_str()).map(|s| s.trim_end_matches('/').to_string()).filter(|s| s.starts_with("v1.")).collect();
    vs.sort_by_key(|s| s[3..].parse::<u32>().unwrap_or(0));
    vs.pop().ok_or_else(|| "no v1.x".into())
}

/// The result of one read of an API: its version, and each resource with its kind.
type Read = (String, Vec<(&'static str, Value)>);

/// Reads one API whole: a Node API (self and each kind) or a Query API (each kind, page by page).
///
/// Why: the reader calls it for each API in each cycle.
fn read(a: &ureq::Agent, api: &Api) -> Result<Read, String> {
    let mut out = Vec::new();
    match api.kind {
        "node" => {
            let ver = newest(a, &format!("{}/x-nmos/node/", api.base))?;
            let root = format!("{}/x-nmos/node/{ver}", api.base);
            out.push(("nodes", get(a, &format!("{root}/self"))?.0));
            for k in &KINDS[1..] {
                if let Ok((Value::Array(xs), _)) = get(a, &format!("{root}/{k}/")) {
                    out.extend(xs.into_iter().map(|x| (*k, x)));
                }
            }
            Ok((ver, out))
        }
        _ => {
            let ver = newest(a, &format!("{}/x-nmos/query/", api.base))?;
            for k in KINDS {
                let mut url = Some(format!("{}/x-nmos/query/{ver}/{k}?paging.limit=1000", api.base));
                let mut pages = 0;
                while let Some(u) = url.take() {
                    let (v, next) = get(a, &u)?;
                    let xs = v.as_array().cloned().unwrap_or_default();
                    let more = !xs.is_empty();
                    out.extend(xs.into_iter().map(|x| (k, x)));
                    pages += 1;
                    // Follow the next page only when this page had items. The last page of a registry also has a
                    // link, to an empty page.
                    if more && pages < MAX_PAGES {
                        url = next.map(|n| if n.starts_with("http") { n } else { format!("{}{n}", api.base) });
                    }
                }
            }
            Ok((ver, out))
        }
    }
}

/// Gives this Tap's NMOS nodes: Discovery (WBS_NMOS_PORT, 9012), IS-07 (WBS_IS07_PORT, 9013), IS-12 (WBS_IS12_PORT, 9014).
///
/// Why: the lists must always show this Tap's own resources. A port of 0 or 1 turns a node off.
fn own_nodes() -> Vec<(u16, String)> {
    let port = |var: &str, def: u16| std::env::var(var).ok().and_then(|p| p.parse().ok()).unwrap_or(def);
    [("WBS_NMOS_PORT", 9012, "this TAP · Discovery"), ("WBS_IS07_PORT", 9013, "this TAP · IS-07"), ("WBS_IS12_PORT", 9014, "this TAP · IS-12")]
        .into_iter()
        .map(|(v, d, n)| (port(v, d), n.to_string()))
        .filter(|(p, _)| *p > 1)
        .collect()
}

/// Tells if a client asked GET /api/is04 in the last 30 s. Why: the reader reads only while the tab shows.
fn asked() -> bool {
    store().asked.map(|t| t.elapsed() < ASKED_FOR).unwrap_or(false)
}

/// The reader thread: each 20 s (while asked), it reads each API, merges the resources and drops old ones.
///
/// Why: the lists of GET /api/is04 come from the store, not from the network, so that the reply is fast.
fn reader() {
    let a = agent();
    while !wbs_common::is_shutting_down() {
        std::thread::sleep(Duration::from_millis(500));
        let due = { let s = store(); s.last.map(|t| t.elapsed() >= EVERY).unwrap_or(true) };
        if !asked() || !due {
            continue;
        }
        let apis: Vec<(String, Api)> = {
            let mut s = store();
            s.reading = true;
            // Read this Tap's own nodes on 127.0.0.1. On one host, Bonjour does not always carry them between processes.
            for (port, name) in own_nodes() {
                s.apis.entry(format!("own {port}")).or_insert(Api { kind: "node", base: format!("http://127.0.0.1:{port}"), name, manual: false, ver: None, count: 0, error: None });
            }
            s.apis.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
        };
        for (key, api) in apis {
            let r = read(&a, &api);
            let now = Instant::now();
            let mut s = store();
            match r {
                Ok((ver, list)) => {
                    let count = list.len();
                    for (k, v) in list {
                        let Some(id) = v["id"].as_str().map(str::to_string) else { continue };
                        let e = s.res.entry(k).or_default().entry(id).or_insert(Res { json: Value::Null, from: vec![], seen: now });
                        e.json = v;
                        e.seen = now;
                        if !e.from.contains(&api.name) {
                            e.from.push(api.name.clone());
                        }
                    }
                    if let Some(x) = s.apis.get_mut(&key) {
                        x.ver = Some(ver);
                        x.count = count;
                        x.error = None;
                    }
                }
                Err(e) => {
                    if let Some(x) = s.apis.get_mut(&key) {
                        x.error = Some(e);
                    }
                }
            }
        }
        let mut s = store();
        for m in s.res.values_mut() {
            m.retain(|_, r| r.seen.elapsed() < FORGET);
        }
        s.reading = false;
        s.last = Some(Instant::now());
    }
}

/// Gives the APIs for the reply: kind, base, name, manual, version, count and error, sorted by kind and name.
///
/// Why: list.rs status() puts them in the reply for the APIS module. The fields of Api stay private to this file.
pub(crate) fn apis_json(s: &Store) -> Vec<Value> {
    let mut apis: Vec<Value> = s.apis.values().map(|a| json!({ "kind": a.kind, "base": a.base, "name": a.name, "manual": a.manual, "ver": a.ver, "count": a.count, "error": a.error })).collect();
    apis.sort_by_key(|a| (a["kind"].as_str().unwrap_or("").to_string(), a["name"].as_str().unwrap_or("").to_string()));
    apis
}

/// POST /api/is04 {add | remove: "http://host:port"}: adds a Node API by hand ({add, query: true}: a Query API).
///
/// Why: Bonjour does not cross every network. The user adds a node or a registry by its address.
pub fn control(d: &Map<String, Value>) -> Result<Value, String> {
    let mut s = store();
    if let Some(b) = d.get("add").and_then(Value::as_str) {
        let b = b.trim();
        if !b.starts_with("http://") {
            return Err("an http:// Node or Query API (http://host:port)".into());
        }
        let kind = if d.get("query").and_then(Value::as_bool) == Some(true) { "query" } else { "node" };
        add_api(&mut s, kind, b, b, true);
        s.last = None;
    }
    if let Some(b) = d.get("remove").and_then(Value::as_str) {
        let b = b.trim().trim_end_matches('/');
        s.apis.retain(|_, a| !(a.manual && a.base == b));
    }
    save_manual(&s);
    Ok(json!({ "ok": true }))
}
