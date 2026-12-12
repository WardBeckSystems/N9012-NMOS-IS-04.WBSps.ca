// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Everything IS-04 out there: the Node APIs found on Bonjour (`_nmos-node._tcp`) and the Query APIs of the registries
//! (`_nmos-query._tcp`), plus any added by hand, read every 20 s while /api/is04 is asked (nothing is looked at while the
//! tab is off screen). Resources are merged by id (a node registered and heard says both); one unseen for a minute goes.
//!
//! GET /api/is04 answers a page of each kind (8 rows; `<kind>=<page>`), only `node=<id>`'s when one is picked, and the
//! resource `open=<kind>/<id>` whole. `q=<words>` finds (every word in the label, second line or id, any case); each
//! kind is grouped by its first word (the module: A566, MATRIX, DA.3 → DA) and answers its groups (`groups`: [name,
//! count], most first), `<kind>_g=<name>` showing one; within a group, its sub groups by family (the label up to its
//! first number: "A566 BUS 1" → A566 BUS) as `subs`, `<kind>_s=<name>` showing one. Senders and receivers carry their device's IS-05 Connection API (`conn`), so the
//! IS-05 rack can read their staged / active state.

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// The six IS-04 resource kinds, in their order on the rack.
pub const KINDS: [&str; 6] = ["nodes", "devices", "sources", "flows", "senders", "receivers"];
/// Rows a page.
const ROWS: usize = 8;
/// Read every API this often (while asked).
const EVERY: Duration = Duration::from_secs(20);
/// Asked within this long: keep reading.
const ASKED_FOR: Duration = Duration::from_secs(30);
/// Unseen this long: gone.
const FORGET: Duration = Duration::from_secs(60);
/// A registry's pages followed at most.
const MAX_PAGES: usize = 200;

/// An API to read: a node's Node API or a registry's Query API.
#[derive(Clone)]
struct Api {
    /// "node" | "query"
    kind: &'static str,
    /// http://host:port
    base: String,
    name: String,
    manual: bool,
    /// the last read: its version, how many resources, what went wrong
    ver: Option<String>,
    count: usize,
    error: Option<String>,
}

struct Res {
    json: Value,
    /// the APIs it was read from (their names)
    from: Vec<String>,
    seen: Instant,
}

#[derive(Default)]
struct Store {
    apis: HashMap<String, Api>,
    /// kind → id → resource
    res: HashMap<&'static str, HashMap<String, Res>>,
    asked: Option<Instant>,
    reading: bool,
    last: Option<Instant>,
}

fn store() -> MutexGuard<'static, Store> {
    static S: OnceLock<Mutex<Store>> = OnceLock::new();
    S.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// The file the APIs added by hand are kept in (beside the log).
fn file() -> std::path::PathBuf {
    std::env::var("WBS_IS04_FILE").map(Into::into).unwrap_or_else(|_| wbs_log::log_path().with_file_name("is04.json"))
}

fn save_manual(s: &Store) {
    let list: Vec<Value> = s.apis.values().filter(|a| a.manual).map(|a| json!({ "base": a.base, "kind": a.kind })).collect();
    let _ = std::fs::write(file(), json!({ "manual": list }).to_string());
}

fn add_api(s: &mut Store, kind: &'static str, base: &str, name: &str, manual: bool) {
    let base = base.trim_end_matches('/').to_string();
    s.apis.entry(format!("{kind} {base}")).or_insert(Api { kind, base, name: name.into(), manual, ver: None, count: 0, error: None });
}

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

fn browse(ty: &'static str, kind: &'static str) {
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

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(3)).timeout(Duration::from_secs(20)).build()
}

fn get(a: &ureq::Agent, url: &str) -> Result<(Value, Option<String>), String> {
    let r = a.get(url).call().map_err(|e| e.to_string())?;
    let next = r.header("Link").and_then(next_link);
    let t = r.into_string().map_err(|e| e.to_string())?;
    Ok((serde_json::from_str(&t).map_err(|e| e.to_string())?, next))
}

/// A Query API's `Link: <…>; rel="next"`.
fn next_link(h: &str) -> Option<String> {
    h.split(',').find(|p| p.contains("rel=\"next\"")).and_then(|p| Some(p.split('<').nth(1)?.split('>').next()?.to_string()))
}

/// The newest v1.x an API offers (`…/x-nmos/node/` lists them).
fn newest(a: &ureq::Agent, url: &str) -> Result<String, String> {
    let (v, _) = get(a, url)?;
    let mut vs: Vec<String> = v.as_array().ok_or("not a version list")?.iter().filter_map(|x| x.as_str()).map(|s| s.trim_end_matches('/').to_string()).filter(|s| s.starts_with("v1.")).collect();
    vs.sort_by_key(|s| s[3..].parse::<u32>().unwrap_or(0));
    vs.pop().ok_or_else(|| "no v1.x".into())
}

/// One API read whole: kind → resources.
/// An API's version and what it lists, each with its kind.
type Read = (String, Vec<(&'static str, Value)>);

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
                    // the next page, as long as this one had something (a registry's last page links on, empty)
                    if more && pages < MAX_PAGES {
                        url = next.map(|n| if n.starts_with("http") { n } else { format!("{}{n}", api.base) });
                    }
                }
            }
            Ok((ver, out))
        }
    }
}

/// This TAP's NMOS nodes: Discovery (WBS_NMOS_PORT, 9012), IS-07 (WBS_IS07_PORT, 9013), IS-12 (WBS_IS12_PORT, 9014).
fn own_nodes() -> Vec<(u16, String)> {
    let port = |var: &str, def: u16| std::env::var(var).ok().and_then(|p| p.parse().ok()).unwrap_or(def);
    [("WBS_NMOS_PORT", 9012, "this TAP · Discovery"), ("WBS_IS07_PORT", 9013, "this TAP · IS-07"), ("WBS_IS12_PORT", 9014, "this TAP · IS-12")]
        .into_iter()
        .map(|(v, d, n)| (port(v, d), n.to_string()))
        .filter(|(p, _)| *p > 1)
        .collect()
}

fn asked() -> bool {
    store().asked.map(|t| t.elapsed() < ASKED_FOR).unwrap_or(false)
}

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
            // this TAP's own nodes, read on 127.0.0.1: Bonjour on one host does not always carry them between processes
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

/// The last part of an NMOS urn (`urn:x-nmos:format:audio` → audio).
fn tail(v: &Value) -> String {
    v.as_str().map(|s| s.rsplit(':').next().unwrap_or(s).to_string()).unwrap_or_default()
}

/// A resource's second line.
fn sub(kind: &str, v: &Value, s: &Store) -> String {
    match kind {
        "nodes" => {
            let host = v["href"].as_str().unwrap_or("").trim_start_matches("http://").trim_end_matches('/').to_string();
            format!("{} · {}", v["hostname"].as_str().unwrap_or(""), host)
        }
        "devices" => format!("{} · {} senders · {} receivers", tail(&v["type"]), v["senders"].as_array().map_or(0, Vec::len), v["receivers"].as_array().map_or(0, Vec::len)),
        "sources" => {
            let ch = v["channels"].as_array().map(|c| format!(" · {} ch", c.len())).unwrap_or_default();
            format!("{}{ch}", tail(&v["format"]))
        }
        "flows" => {
            let rate = v["sample_rate"]["numerator"].as_u64().map(|r| format!(" · {} kHz", r as f64 / 1000.0)).unwrap_or_default();
            let bits = v["bit_depth"].as_u64().map(|b| format!(" · {b} bit")).unwrap_or_default();
            format!("{}{rate}{bits}", v["media_type"].as_str().unwrap_or(&tail(&v["format"])))
        }
        "senders" => format!("{} · {}", tail(&v["transport"]), if v["subscription"]["active"].as_bool() == Some(true) { "active" } else { "off" }),
        "receivers" => {
            let from = v["subscription"]["sender_id"].as_str().and_then(|id| s.res.get("senders")?.get(id)).and_then(|r| r.json["label"].as_str().map(str::to_string));
            match (v["subscription"]["active"].as_bool() == Some(true), from) {
                (true, Some(l)) => format!("← {l}"),
                (true, None) => "active".into(),
                _ => format!("{} · off", tail(&v["format"])),
            }
        }
        _ => String::new(),
    }
}

/// The node a resource belongs to.
fn node_of(kind: &str, v: &Value, s: &Store) -> String {
    match kind {
        "nodes" => v["id"].as_str().unwrap_or("").into(),
        "devices" => v["node_id"].as_str().unwrap_or("").into(),
        _ => v["device_id"].as_str().and_then(|d| s.res.get("devices")?.get(d)).and_then(|d| d.json["node_id"].as_str().map(str::to_string)).unwrap_or_default(),
    }
}

/// A sender's or receiver's IS-05 Connection API (its device's `urn:x-nmos:control:sr-ctrl/…` control), or "".
fn conn_of(v: &Value, s: &Store) -> String {
    let Some(d) = v["device_id"].as_str().and_then(|d| s.res.get("devices")?.get(d)) else { return String::new() };
    let ctl = d.json["controls"].as_array().into_iter().flatten().filter(|c| c["type"].as_str().is_some_and(|t| t.starts_with("urn:x-nmos:control:sr-ctrl/")));
    // the newest version offered
    ctl.max_by_key(|c| c["type"].as_str().unwrap_or("").to_string()).and_then(|c| c["href"].as_str()).unwrap_or("").to_string()
}

/// Is this ours (this TAP's own nodes)?
fn mine(v: &Value, kind: &str, s: &Store) -> bool {
    let host = wbs_net::host_v4().to_string();
    let node = node_of(kind, v, s);
    s.res.get("nodes").and_then(|n| n.get(&node)).is_some_and(|n| n.json["href"].as_str().is_some_and(|h| h.contains(&format!("//{host}:")) || h.contains("//127.0.0.1:")))
}

fn q(query: &str, key: &str) -> Option<String> {
    wbs_plugin::reply::qs_first(query, key)
}

fn row(kind: &str, id: &str, r: &Res, s: &Store) -> Value {
    let v = &r.json;
    let mut o = json!({
        "id": id, "label": v["label"].as_str().filter(|l| !l.is_empty()).unwrap_or(id), "sub": sub(kind, v, s),
        "node": node_of(kind, v, s), "mine": mine(v, kind, s), "from": r.from,
    });
    if kind == "senders" || kind == "receivers" {
        o["conn"] = json!(conn_of(v, s));
        o["device"] = v["device_id"].clone();
        o["transport"] = json!(tail(&v["transport"]));
        o["active"] = v["subscription"]["active"].clone();
        o["sender_id"] = v["subscription"]["sender_id"].clone();
    }
    o
}

/// A resource's group: its label's first word, a module's instance dropped ("DA.10" → "DA", "POD16.2" → "POD16").
pub fn group_of(label: &str) -> String {
    let w = label.split_whitespace().next().unwrap_or(label);
    match w.rsplit_once('.') {
        Some((a, n)) if !a.is_empty() && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => a.to_string(),
        _ => w.to_string(),
    }
}

/// Count by `key` of each, most first.
fn tally(it: impl Iterator<Item = String>) -> Vec<(String, usize)> {
    let mut m: HashMap<String, usize> = HashMap::new();
    for k in it { *m.entry(k).or_default() += 1; }
    let mut v: Vec<(String, usize)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    v
}

/// A resource's family: its label before " · " up to the first word with a number in it ("A566 BUS 1" → "A566 BUS",
/// "Bit Spitter 4 ch (gst) 6" → "Bit Spitter", "CLD 120 MIN" → "CLD", "MATRIX LINE1 → AUX1" → "MATRIX LINE"); a label
/// starting with a number: itself.
pub fn family(label: &str) -> String {
    let head = label.split(" · ").next().unwrap_or(label);
    // the first word whole (the module, A566); after it, up to the first word with a number in it, keeping its letters
    // ("MATRIX LINE1 → AUX1" → "MATRIX LINE", "COMS INPUT PNL8" → "COMS INPUT PNL")
    let mut it = head.split_whitespace();
    let Some(first) = it.next() else { return head.trim().to_string() };
    if first.starts_with(|c: char| c.is_ascii_digit()) { return head.trim().to_string() }
    let mut words = vec![first.to_string()];
    for w in it {
        if w.starts_with(['(', '#', '→']) { break }
        if let Some(i) = w.find(|c: char| c.is_ascii_digit()) {
            if i > 0 { words.push(w[..i].to_string()) }
            break;
        }
        words.push(w.to_string());
    }
    words.join(" ")
}

/// Does `q` (every word, any case) find this row?
fn finds(q: &[String], id: &str, label: &str, sub: &str) -> bool {
    q.iter().all(|w| label.to_lowercase().contains(w) || sub.to_lowercase().contains(w) || id.to_lowercase().contains(w))
}

/// GET /api/is04
pub fn status(query: &str) -> Value {
    let mut s = store();
    s.asked = Some(Instant::now());
    let rows = q(query, "rows").and_then(|r| r.parse::<usize>().ok()).unwrap_or(ROWS).clamp(1, 200);
    let node = q(query, "node").filter(|n| !n.is_empty());
    // `kind=senders` alone: only that kind (the IS-05 rack)
    let only = q(query, "kind");
    let words: Vec<String> = q(query, "q").unwrap_or_default().to_lowercase().split_whitespace().map(str::to_string).collect();
    let mut kinds = Map::new();
    for k in KINDS {
        if only.as_deref().is_some_and(|o| o != k) {
            continue;
        }
        let Some(m) = s.res.get(k) else {
            kinds.insert(k.into(), json!({ "total": 0, "page": 0, "pages": 1, "rows": [] }));
            continue;
        };
        let label = |id: &String, r: &Res| r.json["label"].as_str().filter(|l| !l.is_empty()).unwrap_or(id).to_string();
        let mut list: Vec<(&String, &Res)> = m.iter()
            .filter(|(_, r)| node.as_deref().is_none_or(|n| k == "nodes" || node_of(k, &r.json, &s) == n))
            .filter(|(id, r)| words.is_empty() || finds(&words, id, &label(id, r), &sub(k, &r.json, &s)))
            .collect();
        // the groups of what is found, most first; one picked shows only its own, and its sub groups
        let groups = tally(list.iter().map(|(id, r)| group_of(&label(id, r))));
        let group = q(query, &format!("{k}_g")).filter(|g| groups.iter().any(|(n, _)| n == g));
        let mut subs = Vec::new();
        let mut sub_g = None;
        if let Some(g) = &group {
            list.retain(|(id, r)| &group_of(&label(id, r)) == g);
            subs = tally(list.iter().map(|(id, r)| family(&label(id, r))));
            sub_g = q(query, &format!("{k}_s")).filter(|f| subs.iter().any(|(n, _)| n == f));
            if let Some(f) = &sub_g { list.retain(|(id, r)| &family(&label(id, r)) == f); }
        }
        list.sort_by_cached_key(|(id, r)| (!mine(&r.json, k, &s), r.json["label"].as_str().unwrap_or("").to_lowercase(), (*id).clone()));
        let pages = list.len().div_ceil(rows).max(1);
        let page = q(query, k).and_then(|p| p.parse::<usize>().ok()).unwrap_or(0).min(pages - 1);
        let shown: Vec<Value> = list.iter().skip(page * rows).take(rows).map(|(id, r)| row(k, id, r, &s)).collect();
        kinds.insert(k.into(), json!({ "total": list.len(), "page": page, "pages": pages, "rows": shown, "groups": groups, "group": group, "subs": subs, "sub": sub_g }));
    }
    let open = q(query, "open").and_then(|o| {
        let (k, id) = o.split_once('/')?;
        let r = s.res.get(k)?.get(id)?;
        let mut v = row(k, id, r, &s);
        v["kind"] = json!(k);
        v["json"] = r.json.clone();
        Some(v)
    });
    let mut apis: Vec<Value> = s.apis.values().map(|a| json!({ "kind": a.kind, "base": a.base, "name": a.name, "manual": a.manual, "ver": a.ver, "count": a.count, "error": a.error })).collect();
    apis.sort_by_key(|a| (a["kind"].as_str().unwrap_or("").to_string(), a["name"].as_str().unwrap_or("").to_string()));
    json!({ "apis": apis, "kinds": kinds, "open": open, "reading": s.reading || s.last.is_none(), "node": node })
}

/// POST /api/is04 {add | remove: "http://host:port"} (a Node API by hand; a Query API: {add, query: true})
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

#[cfg(test)]
mod tests {
    use super::family;

    #[test]
    fn families() {
        assert_eq!(family("A566 BUS 1"), "A566 BUS");
        assert_eq!(family("A566 BUS 1 · OUTPUT"), "A566 BUS");
        assert_eq!(family("Bit Spitter 4 ch (gst) 6"), "Bit Spitter");
        assert_eq!(family("CLD 120 MIN"), "CLD");
        assert_eq!(family("CLD · ENABLE"), "CLD");
        assert_eq!(family("INS CH 16"), "INS CH");
        assert_eq!(family("AES67 · APK-Shop"), "AES67");
        assert_eq!(family("42"), "42");
        assert_eq!(family("MATRIX LINE1 → AUX1 · LEVEL"), "MATRIX LINE");
        assert_eq!(family("COMS INPUT PNL8"), "COMS INPUT PNL");
    }

    #[test]
    fn groups() {
        use super::group_of;
        assert_eq!(group_of("DA.10 OUT 3"), "DA");
        assert_eq!(group_of("POD16.2"), "POD16");
        assert_eq!(group_of("M457.2 CH 1"), "M457");
        assert_eq!(group_of("A566 BUS 1"), "A566");
        assert_eq!(group_of("Ward-Beck POD-33"), "Ward-Beck");
    }
}
