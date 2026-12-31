// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The store of each IS-04 resource on the network, and the threads that fill it.
//!
//! The store reads these kinds of API (Application Programming Interface):
//! - The Node APIs that Bonjour finds (`_nmos-node._tcp`).
//! - The Query APIs of the registries that Bonjour finds (`_nmos-query._tcp`).
//! - The APIs that the user adds by hand (kept in is04.json).
//! - This Tap's own NMOS (Networked Media Open Specifications) nodes, on 127.0.0.1.
//!
//! The reader reads each API each 20 seconds, but only while a client asks GET /api/is04. Thus nothing is read while the
//! tab is off screen. The store merges resources by id: a node that is registered and also heard shows both
//! sources. A resource that the store does not see for 1 minute goes out of the store.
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
const MAXIMUM_PAGES: usize = 200;
/// The most APIs that Bonjour adds. Why: any host on the network can announce one, and the reader asks each of them.
const MAXIMUM_APIS: usize = 512;
/// The most text, and the longest time, that one read of an API can take.
///
/// Why: a Query API gives page after page. The reader keeps them all until the read ends, and the other APIs wait for it.
const MAXIMUM_BYTES: usize = 64 * 1024 * 1024;
const MAXIMUM_TIME: Duration = Duration::from_secs(60);

/// What is left for one read of an API. Why: the pages and the kinds of one API share it.
struct Budget {
    bytes: usize,
    until: Instant,
}

impl Budget {
    fn new() -> Budget {
        Budget { bytes: MAXIMUM_BYTES, until: Instant::now() + MAXIMUM_TIME }
    }

    /// Takes the length of one reply. Errors: the read took too much, or too long.
    fn take(&mut self, length: usize) -> Result<(), String> {
        self.bytes = self.bytes.checked_sub(length).ok_or("the API gives more than one read can take")?;
        if Instant::now() > self.until { Err("the API takes too long to read".into()) } else { Ok(()) }
    }
}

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
    version: Option<String>,
    count: usize,
    error: Option<String>,
}

/// One resource found: its JSON (JavaScript Object Notation), the APIs that gave it, and when the reader last saw it.
///
/// Why: the same resource can come from a node and from a registry. The store keeps one copy and the names of both.
pub(crate) struct Resource {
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
    pub(crate) resources: HashMap<&'static str, HashMap<String, Resource>>,
    /// The time of the last GET /api/is04.
    pub(crate) asked: Option<Instant>,
    /// True while the reader reads.
    pub(crate) reading: bool,
    /// The end of the last read.
    pub(crate) last: Option<Instant>,
}

/// Locks the one store. Why: all threads and the API use the same store; a poisoned lock is used as it is.
pub(crate) fn store() -> MutexGuard<'static, Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Gives the file that keeps the APIs added by hand (beside the log, or `WBS_IS04_FILE`).
///
/// Why: the APIs added by hand must stay after the Tap starts again.
fn file() -> std::path::PathBuf {
    std::env::var("WBS_IS04_FILE").map(Into::into).unwrap_or_else(|_| wbs_log::log_path().with_file_name("is04.json"))
}

/// Writes the APIs added by hand into the file. Why: control() calls it after each add or remove.
fn save_manual(state: &Store) {
    let list: Vec<Value> = state.apis.values().filter(|api| api.manual).map(|api| json!({ "base": api.base, "kind": api.kind })).collect();
    let _ = std::fs::write(file(), json!({ "manual": list }).to_string());
}

/// Adds an API to the store, when it is not there yet. Why: start() and control() add the APIs given by hand.
fn add_api(state: &mut Store, kind: &'static str, base: &str, name: &str, manual: bool) {
    let base = base.trim_end_matches('/').to_string();
    state.apis.entry(format!("{kind} {base}")).or_insert(Api { kind, base, name: name.into(), manual, version: None, count: 0, error: None });
}

/// Loads the APIs added by hand, and starts the two Bonjour finders and the reader.
///
/// Why: lib.rs start() calls it once when the Tap starts.
pub fn start() {
    if let Ok(text) = std::fs::read_to_string(file()) {
        if let Ok(saved) = serde_json::from_str::<Value>(&text) {
            let mut state = store();
            for manual in saved["manual"].as_array().into_iter().flatten() {
                let Some(base) = manual["base"].as_str() else { continue };
                add_api(&mut state, if manual["kind"] == "query" { "query" } else { "node" }, base, base, true);
            }
        }
    }
    for (service_type, kind) in [("_nmos-node._tcp.local.", "node"), ("_nmos-query._tcp.local.", "query")] {
        std::thread::Builder::new().name(format!("is04-{kind}")).spawn(move || browse(service_type, kind)).ok();
    }
    std::thread::Builder::new().name("is04-read".into()).spawn(reader).ok();
}

/// Browses one Bonjour service type, and adds or removes its APIs in the store.
///
/// Why: NMOS nodes and registries announce their APIs on Bonjour. The thread runs while the Tap runs.
fn browse(service_type: &'static str, kind: &'static str) {
    // Local only (Tap #9): no Bonjour browse.
    if !wbs_common::profile::receive() {
        return;
    }
    let Some(daemon) = crate::mdns() else { return };
    let Ok(receiver) = daemon.browse(service_type) else { return };
    while let Ok(event) = receiver.recv() {
        match event {
            mdns_sd::ServiceEvent::ServiceResolved(info) => {
                let addresses = info.get_addresses_v4();
                let Some(ip) = addresses.iter().find(|address| !address.is_loopback()).or(addresses.iter().next()) else { continue };
                let full = info.get_fullname().to_string();
                let name = full.split("._").next().unwrap_or(&full).replace("\\032", " ");
                let mut state = store();
                if !state.apis.contains_key(&full) && state.apis.len() >= MAXIMUM_APIS {
                    continue;
                }
                state.apis.insert(full, Api { kind, base: format!("http://{ip}:{}", info.get_port()), name, manual: false, version: None, count: 0, error: None });
            }
            mdns_sd::ServiceEvent::ServiceRemoved(_, full) => {
                store().apis.remove(&full);
            }
            _ => {}
        }
    }
}

/// Makes the HTTP (HyperText Transfer Protocol) agent of the reader (3 seconds to connect, 20 seconds for a reply). Why: a dead API must not stop the reader.
fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(3)).timeout(Duration::from_secs(20)).build()
}

/// Gets one URL (Uniform Resource Locator) as JSON, with the next page from its `Link` header. Why: each read of an
/// API uses it.
fn get(agent: &ureq::Agent, url: &str, budget: &mut Budget) -> Result<(Value, Option<String>), String> {
    let response = agent.get(url).call().map_err(|error| error.to_string())?;
    let next = response.header("Link").and_then(next_link);
    let text = response.into_string().map_err(|error| error.to_string())?;
    budget.take(text.len())?;
    Ok((serde_json::from_str(&text).map_err(|error| error.to_string())?, next))
}

/// Gives the URL in a Query API's `Link: <…>; rel="next"`. Why: a registry gives its resources in pages.
fn next_link(header: &str) -> Option<String> {
    header.split(',').find(|part| part.contains("rel=\"next\"")).and_then(|part| Some(part.split('<').nth(1)?.split('>').next()?.to_string()))
}

/// Gives the address of the next page: the path and the query of `next`, at the API `base` itself.
///
/// Why: the link comes from the registry. It must not send the reader to another host.
fn next_page(base: &str, next: &str) -> Option<String> {
    let path = match next.split_once("://") {
        Some((_, rest)) => &rest[rest.find('/')?..],
        None => next,
    };
    path.starts_with('/').then(|| format!("{base}{path}"))
}

/// Gives the newest v1.x that an API offers (`…/x-nmos/node/` lists them). Why: the reader uses the newest version.
fn newest(agent: &ureq::Agent, url: &str, budget: &mut Budget) -> Result<String, String> {
    let (listing, _) = get(agent, url, budget)?;
    let mut versions: Vec<String> = listing.as_array().ok_or("not a version list")?.iter().filter_map(|entry| entry.as_str()).map(|entry| entry.trim_end_matches('/').to_string()).filter(|version| version.starts_with("v1.")).collect();
    versions.sort_by_key(|version| version[3..].parse::<u32>().unwrap_or(0));
    versions.pop().ok_or_else(|| "no v1.x".into())
}

/// The result of one read of an API: its version, and each resource with its kind.
type Read = (String, Vec<(&'static str, Value)>);

/// Reads one API whole: a Node API (self and each kind) or a Query API (each kind, page by page).
///
/// Why: the reader calls it for each API in each cycle.
fn read(agent: &ureq::Agent, api: &Api, mut budget: Budget) -> Result<Read, String> {
    let budget = &mut budget;
    let mut found = Vec::new();
    match api.kind {
        "node" => {
            let version = newest(agent, &format!("{}/x-nmos/node/", api.base), budget)?;
            let root = format!("{}/x-nmos/node/{version}", api.base);
            found.push(("nodes", get(agent, &format!("{root}/self"), budget)?.0));
            for kind in &KINDS[1..] {
                if let Ok((Value::Array(resources), _)) = get(agent, &format!("{root}/{kind}/"), budget) {
                    found.extend(resources.into_iter().map(|resource| (*kind, resource)));
                }
            }
            Ok((version, found))
        }
        _ => {
            let version = newest(agent, &format!("{}/x-nmos/query/", api.base), budget)?;
            for kind in KINDS {
                let mut url = Some(format!("{}/x-nmos/query/{version}/{kind}?paging.limit=1000", api.base));
                let mut pages = 0;
                while let Some(page_url) = url.take() {
                    let (page, next) = get(agent, &page_url, budget)?;
                    let resources = page.as_array().cloned().unwrap_or_default();
                    let more = !resources.is_empty();
                    found.extend(resources.into_iter().map(|resource| (kind, resource)));
                    pages += 1;
                    // Follow the next page only when this page had items. The last page of a registry also has a
                    // link, to an empty page.
                    if more && pages < MAXIMUM_PAGES {
                        url = next.and_then(|next_url| next_page(&api.base, &next_url));
                    }
                }
            }
            Ok((version, found))
        }
    }
}

/// Gives this Tap's NMOS nodes: Discovery (WBS_NMOS_PORT, 9012), IS-07 (WBS_IS07_PORT, 9013), IS-12 (WBS_IS12_PORT, 9014).
///
/// Why: the lists must always show this Tap's own resources. A port of 0 or 1 turns a node off.
fn own_nodes() -> Vec<(u16, String)> {
    let port = |variable: &str, default: u16| std::env::var(variable).ok().and_then(|text| text.parse().ok()).unwrap_or(default);
    [("WBS_NMOS_PORT", 9012, "this TAP · Discovery"), ("WBS_IS07_PORT", 9013, "this TAP · IS-07"), ("WBS_IS12_PORT", 9014, "this TAP · IS-12")]
        .into_iter()
        .map(|(variable, default, name)| (port(variable, default), name.to_string()))
        .filter(|(port, _)| *port > 1)
        .collect()
}

/// Tells if a client asked GET /api/is04 in the last 30 seconds. Why: the reader reads only while the tab shows.
fn asked() -> bool {
    store().asked.map(|asked_at| asked_at.elapsed() < ASKED_FOR).unwrap_or(false)
}

/// The reader thread: each 20 seconds (while asked), it reads each API, merges the resources and drops old ones.
///
/// Why: the lists of GET /api/is04 come from the store, not from the network, so that the reply is fast.
fn reader() {
    let agent = agent();
    while !wbs_common::is_shutting_down() {
        std::thread::sleep(Duration::from_millis(500));
        let due = { let state = store(); state.last.map(|read_at| read_at.elapsed() >= EVERY).unwrap_or(true) };
        if !asked() || !due {
            continue;
        }
        let apis: Vec<(String, Api)> = {
            let mut state = store();
            state.reading = true;
            // Read this Tap's own nodes on 127.0.0.1. On one host, Bonjour does not always carry them between processes.
            for (port, name) in own_nodes() {
                state.apis.entry(format!("own {port}")).or_insert(Api { kind: "node", base: format!("http://127.0.0.1:{port}"), name, manual: false, version: None, count: 0, error: None });
            }
            state.apis.iter().map(|(key, api)| (key.clone(), api.clone())).collect()
        };
        for (key, api) in apis {
            let result = read(&agent, &api, Budget::new());
            let now = Instant::now();
            let mut state = store();
            match result {
                Ok((version, list)) => {
                    let count = list.len();
                    for (kind, resource_json) in list {
                        let Some(id) = resource_json["id"].as_str().map(str::to_string) else { continue };
                        let entry = state.resources.entry(kind).or_default().entry(id).or_insert(Resource { json: Value::Null, from: vec![], seen: now });
                        entry.json = resource_json;
                        entry.seen = now;
                        if !entry.from.contains(&api.name) {
                            entry.from.push(api.name.clone());
                        }
                    }
                    if let Some(stored) = state.apis.get_mut(&key) {
                        stored.version = Some(version);
                        stored.count = count;
                        stored.error = None;
                    }
                }
                Err(error) => {
                    if let Some(stored) = state.apis.get_mut(&key) {
                        stored.error = Some(error);
                    }
                }
            }
        }
        let mut state = store();
        for by_id in state.resources.values_mut() {
            by_id.retain(|_, resource| resource.seen.elapsed() < FORGET);
        }
        state.reading = false;
        state.last = Some(Instant::now());
    }
}

/// Gives the APIs for the reply: kind, base, name, manual, version, count and error, sorted by kind and name.
///
/// Why: list.rs status() puts them in the reply for the APIS module. The fields of Api stay private to this file.
pub(crate) fn apis_json(state: &Store) -> Vec<Value> {
    let mut apis: Vec<Value> = state.apis.values().map(|api| json!({ "kind": api.kind, "base": api.base, "name": api.name, "manual": api.manual, "ver": api.version, "count": api.count, "error": api.error })).collect();
    apis.sort_by_key(|api| (api["kind"].as_str().unwrap_or("").to_string(), api["name"].as_str().unwrap_or("").to_string()));
    apis
}

/// POST /api/is04 {add | remove: "http://host:port"}: adds a Node API by hand ({add, query: true}: a Query API).
///
/// Why: Bonjour does not cross every network. The user adds a node or a registry by its address.
pub fn control(request: &Map<String, Value>) -> Result<Value, String> {
    let mut state = store();
    if let Some(base) = request.get("add").and_then(Value::as_str) {
        let base = base.trim();
        if !base.starts_with("http://") {
            return Err("an http:// Node or Query API (http://host:port)".into());
        }
        let kind = if request.get("query").and_then(Value::as_bool) == Some(true) { "query" } else { "node" };
        add_api(&mut state, kind, base, base, true);
        state.last = None;
    }
    if let Some(base) = request.get("remove").and_then(Value::as_str) {
        let base = base.trim().trim_end_matches('/');
        state.apis.retain(|_, api| !(api.manual && api.base == base));
    }
    save_manual(&state);
    Ok(json!({ "ok": true }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};

    /// A registry on a free port of this computer, whose every page has one node and a link to a next page at `next`
    /// (the port of the registry goes in the place of PORT). It counts the pages that it gave.
    fn registry(next: &'static str) -> (Api, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let pages = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = pages.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut head = [0u8; 2048];
                let length = stream.read(&mut head).unwrap_or(0);
                let first = String::from_utf8_lossy(&head[..length]).into_owned();
                let (link, body) = if first.starts_with("GET /x-nmos/query/ ") {
                    (String::new(), r#"["v1.3/"]"#.to_string())
                } else {
                    let number = counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    // the second page of each kind is the last one
                    let body = if first.contains("paging.since=end") { "[]".into() } else { json!([{"id": number.to_string(), "filler": "x".repeat(1000)}]).to_string() };
                    (format!("Link: <{}>; rel=\"next\"\r\n", next.replace("PORT", &port.to_string())), body)
                };
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nConnection: close\r\n{link}Content-Length: {}\r\n\r\n{body}", body.len());
            }
        });
        (Api { kind: "query", base: format!("http://127.0.0.1:{port}"), name: "R".into(), manual: true, version: None, count: 0, error: None }, pages)
    }

    /// The link to the next page is followed at the registry itself, whatever host it names.
    #[test]
    fn the_next_page_is_read_from_the_same_api() {
        for next in ["http://192.0.2.1:9/x-nmos/query/v1.3/any?paging.since=end", "http://127.0.0.1:PORT/x-nmos/query/v1.3/any?paging.since=end", "/x-nmos/query/v1.3/any?paging.since=end"] {
            let (api, pages) = registry(next);
            let (version, found) = read(&agent(), &api, Budget::new()).unwrap();
            assert_eq!((version.as_str(), found.len()), ("v1.3", KINDS.len()), "{next}");
            assert_eq!(pages.load(std::sync::atomic::Ordering::SeqCst), 2 * KINDS.len());
        }
        assert_eq!(next_page("http://registry", "ftp://other"), None);
    }

    /// A registry whose pages do not end is given up after the bytes, or the time, of one read.
    #[test]
    fn a_registry_without_end_is_given_up() {
        let (api, pages) = registry("/x-nmos/query/v1.3/nodes?paging.since=more");
        assert!(read(&agent(), &api, Budget { bytes: 10_000, until: Instant::now() + MAXIMUM_TIME }).is_err());
        assert!(pages.load(std::sync::atomic::Ordering::SeqCst) < 12);
        assert!(read(&agent(), &api, Budget { bytes: MAXIMUM_BYTES, until: Instant::now() }).is_err());
    }
}
