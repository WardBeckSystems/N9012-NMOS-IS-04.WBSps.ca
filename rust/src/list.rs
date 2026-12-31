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
//! - For each sender and receiver, its device's IS-05 Connection API (Application Programming Interface, `conn`), so
//!   that the IS-05 rack can read its staged and active state.
//!
//! Why it is a separate file: store.rs finds and reads the resources. This file only makes the reply from the
//! store. store.rs re-exports status(), group_of() and family(); plugin.rs calls status().

use crate::store::{apis_json, store, Resource, Store, KINDS, ROWS};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::time::Instant;

/// Gives the last part of an NMOS (Networked Media Open Specifications) urn (`urn:x-nmos:format:audio` → audio).
/// Why: the second lines show short words.
fn tail(urn: &Value) -> String {
    urn.as_str().map(|text| text.rsplit(':').next().unwrap_or(text).to_string()).unwrap_or_default()
}

/// Gives a resource's second line: host, type, format, rate, transport or the sender it takes.
///
/// Why: the row shows the most useful fact of each kind under the label.
fn sub(kind: &str, resource: &Value, state: &Store) -> String {
    match kind {
        "nodes" => {
            let host = resource["href"].as_str().unwrap_or("").trim_start_matches("http://").trim_end_matches('/').to_string();
            format!("{} · {}", resource["hostname"].as_str().unwrap_or(""), host)
        }
        "devices" => format!("{} · {} senders · {} receivers", tail(&resource["type"]), resource["senders"].as_array().map_or(0, Vec::len), resource["receivers"].as_array().map_or(0, Vec::len)),
        "sources" => {
            let channels = resource["channels"].as_array().map(|list| format!(" · {} ch", list.len())).unwrap_or_default();
            format!("{}{channels}", tail(&resource["format"]))
        }
        "flows" => {
            let rate = resource["sample_rate"]["numerator"].as_u64().map(|numerator| format!(" · {} kHz", numerator as f64 / 1000.0)).unwrap_or_default();
            let bits = resource["bit_depth"].as_u64().map(|bit_depth| format!(" · {bit_depth} bit")).unwrap_or_default();
            format!("{}{rate}{bits}", resource["media_type"].as_str().unwrap_or(&tail(&resource["format"])))
        }
        "senders" => format!("{} · {}", tail(&resource["transport"]), if resource["subscription"]["active"].as_bool() == Some(true) { "active" } else { "off" }),
        "receivers" => {
            let from = resource["subscription"]["sender_id"].as_str().and_then(|id| state.resources.get("senders")?.get(id)).and_then(|sender| sender.json["label"].as_str().map(str::to_string));
            match (resource["subscription"]["active"].as_bool() == Some(true), from) {
                (true, Some(label)) => format!("← {label}"),
                (true, None) => "active".into(),
                _ => format!("{} · off", tail(&resource["format"])),
            }
        }
        _ => String::new(),
    }
}

/// Gives the id of the node that a resource belongs to. Why: a picked node shows only its own resources.
fn node_of(kind: &str, resource: &Value, state: &Store) -> String {
    match kind {
        "nodes" => resource["id"].as_str().unwrap_or("").into(),
        "devices" => resource["node_id"].as_str().unwrap_or("").into(),
        _ => resource["device_id"].as_str().and_then(|device_id| state.resources.get("devices")?.get(device_id)).and_then(|device| device.json["node_id"].as_str().map(str::to_string)).unwrap_or_default(),
    }
}

/// Gives a sender's or receiver's IS-05 Connection API (its device's `urn:x-nmos:control:sr-ctrl/…` control), or "".
///
/// Why: the IS-05 rack reads the staged and active state of each sender and receiver from this API.
fn connection_api_of(resource: &Value, state: &Store) -> String {
    let Some(device) = resource["device_id"].as_str().and_then(|device_id| state.resources.get("devices")?.get(device_id)) else { return String::new() };
    let controls = device.json["controls"].as_array().into_iter().flatten().filter(|control| control["type"].as_str().is_some_and(|control_type| control_type.starts_with("urn:x-nmos:control:sr-ctrl/")));
    // Use the newest version offered.
    controls.max_by_key(|control| control["type"].as_str().unwrap_or("").to_string()).and_then(|control| control["href"].as_str()).unwrap_or("").to_string()
}

/// Tells if a resource belongs to one of this Tap's own nodes. Why: own resources glow and sort first.
fn mine(resource: &Value, kind: &str, state: &Store) -> bool {
    let host = wbs_net::host_ip_version_4().to_string();
    let node = node_of(kind, resource, state);
    state.resources.get("nodes").and_then(|nodes| nodes.get(&node)).is_some_and(|node| node.json["href"].as_str().is_some_and(|href| href.contains(&format!("//{host}:")) || href.contains("//127.0.0.1:")))
}

/// Gives the first value of `key` in the query string. Why: one name for each query read in status().
fn query_value(query: &str, key: &str) -> Option<String> {
    wbs_plugin::reply::query_value(query, key)
}

/// Gives one row of a list: id, label, second line, node, mine, from (and the IS-05 fields of senders and receivers).
///
/// Why: the lists and the opened resource use the same row.
fn row(kind: &str, id: &str, resource: &Resource, state: &Store) -> Value {
    let resource_json = &resource.json;
    let mut row_json = json!({
        "id": id, "label": resource_json["label"].as_str().filter(|label| !label.is_empty()).unwrap_or(id), "sub": sub(kind, resource_json, state),
        "node": node_of(kind, resource_json, state), "mine": mine(resource_json, kind, state), "from": resource.from,
    });
    if kind == "senders" || kind == "receivers" {
        row_json["conn"] = json!(connection_api_of(resource_json, state));
        row_json["device"] = resource_json["device_id"].clone();
        row_json["transport"] = json!(tail(&resource_json["transport"]));
        row_json["active"] = resource_json["subscription"]["active"].clone();
        row_json["sender_id"] = resource_json["subscription"]["sender_id"].clone();
    }
    row_json
}

/// Gives a resource's group: the first word of its label, without a module's instance ("DA.10" → "DA", "POD16.2" → "POD16").
///
/// Why: a list of hundreds of resources steps by module with ‹ ›.
pub fn group_of(label: &str) -> String {
    let word = label.split_whitespace().next().unwrap_or(label);
    match word.rsplit_once('.') {
        Some((module, instance)) if !module.is_empty() && !instance.is_empty() && instance.chars().all(|character| character.is_ascii_digit()) => module.to_string(),
        _ => word.to_string(),
    }
}

/// Counts each name, the largest count first (then by name, any case). Why: the steppers show the groups in this order.
fn tally(names: impl Iterator<Item = String>) -> Vec<(String, usize)> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for name in names { *counts.entry(name).or_default() += 1; }
    let mut tallied: Vec<(String, usize)> = counts.into_iter().collect();
    tallied.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.to_lowercase().cmp(&right.0.to_lowercase())));
    tallied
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
    let mut rest = head.split_whitespace();
    let Some(first) = rest.next() else { return head.trim().to_string() };
    if first.starts_with(|character: char| character.is_ascii_digit()) { return head.trim().to_string() }
    let mut words = vec![first.to_string()];
    for word in rest {
        if word.starts_with(['(', '#', '→']) { break }
        if let Some(digit_at) = word.find(|character: char| character.is_ascii_digit()) {
            if digit_at > 0 { words.push(word[..digit_at].to_string()) }
            break;
        }
        words.push(word.to_string());
    }
    words.join(" ")
}

/// Tells if each word of `words` (any case) is in the label, the second line or the id. Why: FIND uses it.
fn finds(words: &[String], id: &str, label: &str, sub: &str) -> bool {
    words.iter().all(|word| label.to_lowercase().contains(word) || sub.to_lowercase().contains(word) || id.to_lowercase().contains(word))
}

/// GET /api/is04: the APIs, a page of each kind (with groups and families), the opened resource and the read state.
///
/// Why: the IS-04 face shows it, and the IS-05 rack asks `kind=senders` / `kind=receivers`. Each call marks the
/// store as asked, so that the reader continues.
pub fn status(query: &str) -> Value {
    let mut state = store();
    state.asked = Some(Instant::now());
    let rows = query_value(query, "rows").and_then(|text| text.parse::<usize>().ok()).unwrap_or(ROWS).clamp(1, 200);
    let node = query_value(query, "node").filter(|node| !node.is_empty());
    // `kind=senders` alone gives only that kind (the IS-05 rack).
    let only = query_value(query, "kind");
    let words: Vec<String> = query_value(query, "q").unwrap_or_default().to_lowercase().split_whitespace().map(str::to_string).collect();
    let mut kinds = Map::new();
    for kind in KINDS {
        if only.as_deref().is_some_and(|only_kind| only_kind != kind) {
            continue;
        }
        let Some(by_id) = state.resources.get(kind) else {
            kinds.insert(kind.into(), json!({ "total": 0, "page": 0, "pages": 1, "rows": [] }));
            continue;
        };
        let label = |id: &String, resource: &Resource| resource.json["label"].as_str().filter(|label| !label.is_empty()).unwrap_or(id).to_string();
        let mut list: Vec<(&String, &Resource)> = by_id.iter()
            .filter(|(_, resource)| node.as_deref().is_none_or(|picked| kind == "nodes" || node_of(kind, &resource.json, &state) == picked))
            .filter(|(id, resource)| words.is_empty() || finds(&words, id, &label(id, resource), &sub(kind, &resource.json, &state)))
            .collect();
        // The groups of the rows found, the largest first. A picked group shows only its own rows, and its families.
        let groups = tally(list.iter().map(|(id, resource)| group_of(&label(id, resource))));
        let group = query_value(query, &format!("{kind}_g")).filter(|picked| groups.iter().any(|(name, _)| name == picked));
        let mut subs = Vec::new();
        let mut picked_family = None;
        if let Some(picked_group) = &group {
            list.retain(|(id, resource)| &group_of(&label(id, resource)) == picked_group);
            subs = tally(list.iter().map(|(id, resource)| family(&label(id, resource))));
            picked_family = query_value(query, &format!("{kind}_s")).filter(|picked| subs.iter().any(|(name, _)| name == picked));
            if let Some(picked) = &picked_family { list.retain(|(id, resource)| &family(&label(id, resource)) == picked); }
        }
        list.sort_by_cached_key(|(id, resource)| (!mine(&resource.json, kind, &state), resource.json["label"].as_str().unwrap_or("").to_lowercase(), (*id).clone()));
        let pages = list.len().div_ceil(rows).max(1);
        let page = query_value(query, kind).and_then(|text| text.parse::<usize>().ok()).unwrap_or(0).min(pages - 1);
        let shown: Vec<Value> = list.iter().skip(page * rows).take(rows).map(|(id, resource)| row(kind, id, resource, &state)).collect();
        kinds.insert(kind.into(), json!({ "total": list.len(), "page": page, "pages": pages, "rows": shown, "groups": groups, "group": group, "subs": subs, "sub": picked_family }));
    }
    let open = query_value(query, "open").and_then(|opened| {
        let (kind, id) = opened.split_once('/')?;
        let resource = state.resources.get(kind)?.get(id)?;
        let mut opened_row = row(kind, id, resource, &state);
        opened_row["kind"] = json!(kind);
        opened_row["json"] = resource.json.clone();
        Some(opened_row)
    });
    let apis = apis_json(&state);
    json!({ "apis": apis, "kinds": kinds, "open": open, "reading": state.reading || state.last.is_none(), "node": node })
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
