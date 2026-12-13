// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The reply of GET /api/is04: the pages, FIND, the groups and the families of the resources in the store.
//!
//! GET /api/is04 gives these items:
//! - A page of each kind (8 rows; `<kind>=<page>`). When a node is picked (`node=<id>`), only its own resources.
//! - The resource `open=<kind>/<id>`, whole.
//! - FIND: `q=<words>` finds the rows that have each word in the label, the second line or the id (any case).
//! - The groups of each kind: the first word of the label, which is the module (A566, MATRIX, DA.3 → DA). `groups`
//!   gives [name, count], the largest first. `<kind>_g=<name>` shows one group.
//! - The families in a group: the label up to its first number ("A566 BUS 1" → A566 BUS). `subs` gives them, and
//!   `<kind>_s=<name>` shows one family.
//! - For each sender and receiver, its device's IS-05 Connection API (`conn`), so that the IS-05 rack can read its
//!   staged and active state.
//!
//! Why it is a separate file: store.rs finds and reads the resources. This file only makes the reply from the
//! store. store.rs re-exports status(), group_of() and family(); plugin.rs calls status().

use crate::store::{apis_json, store, Res, Store, KINDS, ROWS};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::time::Instant;

/// Gives the last part of an NMOS urn (`urn:x-nmos:format:audio` → audio). Why: the second lines show short words.
fn tail(v: &Value) -> String {
    v.as_str().map(|s| s.rsplit(':').next().unwrap_or(s).to_string()).unwrap_or_default()
}

/// Gives a resource's second line: host, type, format, rate, transport or the sender it takes.
///
/// Why: the row shows the most useful fact of each kind under the label.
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

/// Gives the id of the node that a resource belongs to. Why: a picked node shows only its own resources.
fn node_of(kind: &str, v: &Value, s: &Store) -> String {
    match kind {
        "nodes" => v["id"].as_str().unwrap_or("").into(),
        "devices" => v["node_id"].as_str().unwrap_or("").into(),
        _ => v["device_id"].as_str().and_then(|d| s.res.get("devices")?.get(d)).and_then(|d| d.json["node_id"].as_str().map(str::to_string)).unwrap_or_default(),
    }
}

/// Gives a sender's or receiver's IS-05 Connection API (its device's `urn:x-nmos:control:sr-ctrl/…` control), or "".
///
/// Why: the IS-05 rack reads the staged and active state of each sender and receiver from this API.
fn conn_of(v: &Value, s: &Store) -> String {
    let Some(d) = v["device_id"].as_str().and_then(|d| s.res.get("devices")?.get(d)) else { return String::new() };
    let ctl = d.json["controls"].as_array().into_iter().flatten().filter(|c| c["type"].as_str().is_some_and(|t| t.starts_with("urn:x-nmos:control:sr-ctrl/")));
    // Use the newest version offered.
    ctl.max_by_key(|c| c["type"].as_str().unwrap_or("").to_string()).and_then(|c| c["href"].as_str()).unwrap_or("").to_string()
}

/// Tells if a resource belongs to one of this Tap's own nodes. Why: own resources glow and sort first.
fn mine(v: &Value, kind: &str, s: &Store) -> bool {
    let host = wbs_net::host_v4().to_string();
    let node = node_of(kind, v, s);
    s.res.get("nodes").and_then(|n| n.get(&node)).is_some_and(|n| n.json["href"].as_str().is_some_and(|h| h.contains(&format!("//{host}:")) || h.contains("//127.0.0.1:")))
}

/// Gives the first value of `key` in the query string. Why: a short name for each query read in status().
fn q(query: &str, key: &str) -> Option<String> {
    wbs_plugin::reply::qs_first(query, key)
}

/// Gives one row of a list: id, label, second line, node, mine, from (and the IS-05 fields of senders and receivers).
///
/// Why: the lists and the opened resource use the same row.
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

/// Gives a resource's group: the first word of its label, without a module's instance ("DA.10" → "DA", "POD16.2" → "POD16").
///
/// Why: a list of hundreds of resources steps by module with ‹ ›.
pub fn group_of(label: &str) -> String {
    let w = label.split_whitespace().next().unwrap_or(label);
    match w.rsplit_once('.') {
        Some((a, n)) if !a.is_empty() && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => a.to_string(),
        _ => w.to_string(),
    }
}

/// Counts each name, the largest count first (then by name, any case). Why: the steppers show the groups in this order.
fn tally(it: impl Iterator<Item = String>) -> Vec<(String, usize)> {
    let mut m: HashMap<String, usize> = HashMap::new();
    for k in it { *m.entry(k).or_default() += 1; }
    let mut v: Vec<(String, usize)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    v
}

/// Gives a resource's family: its label before " · ", up to the first word with a number in it.
///
/// Examples: "A566 BUS 1" → "A566 BUS", "Bit Spitter 4 ch (gst) 6" → "Bit Spitter", "CLD 120 MIN" → "CLD",
/// "MATRIX LINE1 → AUX1" → "MATRIX LINE". A label that starts with a number is its own family.
///
/// Why: a picked group (A566) can step through its families (A566 BUS, A566 GUEST…) with a second ‹ ›.
pub fn family(label: &str) -> String {
    let head = label.split(" · ").next().unwrap_or(label);
    // Keep the first word whole (the module, A566). After it, keep the words up to the first word with a number in
    // it, and keep the letters of that word ("MATRIX LINE1 → AUX1" → "MATRIX LINE", "COMS INPUT PNL8" → "COMS INPUT PNL").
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

/// Tells if each word of `q` (any case) is in the label, the second line or the id. Why: FIND uses it.
fn finds(q: &[String], id: &str, label: &str, sub: &str) -> bool {
    q.iter().all(|w| label.to_lowercase().contains(w) || sub.to_lowercase().contains(w) || id.to_lowercase().contains(w))
}

/// GET /api/is04: the APIs, a page of each kind (with groups and families), the opened resource and the read state.
///
/// Why: the IS-04 face shows it, and the IS-05 rack asks `kind=senders` / `kind=receivers`. Each call marks the
/// store as asked, so that the reader continues.
pub fn status(query: &str) -> Value {
    let mut s = store();
    s.asked = Some(Instant::now());
    let rows = q(query, "rows").and_then(|r| r.parse::<usize>().ok()).unwrap_or(ROWS).clamp(1, 200);
    let node = q(query, "node").filter(|n| !n.is_empty());
    // `kind=senders` alone gives only that kind (the IS-05 rack).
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
        // The groups of the rows found, the largest first. A picked group shows only its own rows, and its families.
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
    let apis = apis_json(&s);
    json!({ "apis": apis, "kinds": kinds, "open": open, "reading": s.reading || s.last.is_none(), "node": node })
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
