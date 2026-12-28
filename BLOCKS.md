# Block diagrams: NMOS-IS-04.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## N9012 NMOS IS-04 Discovery, APIs, Nodes, Lists and Resource

Read from: [rust/src/plugin.rs](rust/src/plugin.rs), [rust/src/lib.rs](rust/src/lib.rs), [rust/src/store.rs](rust/src/store.rs), [rust/src/list.rs](rust/src/list.rs), [rust/src/toolkit.rs](rust/src/toolkit.rs), [rust/src/nvidia.rs](rust/src/nvidia.rs)

```mermaid
flowchart LR
    N9012__bonjour(["BONJOUR BROWSE"])
    N9012__manual[("ADDED APIS")]
    N9012__own(["OWN NODES"])
    N9012__ask{{"ASK GATE"}}
    N9012__reader["API READER"]
    N9012__store[("RESOURCE STORE")]
    N9012__list["LIST BUILDER"]
    N9012__reply(["GET /api/is04"])
    N9012__toolkit[["DOCKER TOOLKIT"]]
    N9012__announce(["REGISTRY ANNOUNCE"])
    N9012__nvidia[["NVIDIA CONTROLLER"]]
    N9012__state(["GET /api/nmos-toolkit"])
    N9012__bonjour --> N9012__reader
    N9012__manual --> N9012__reader
    N9012__own --> N9012__reader
    N9012__reader --> N9012__store
    N9012__store --> N9012__list
    N9012__list --> N9012__reply
    N9012__toolkit --> N9012__state
    N9012__nvidia --> N9012__state
    N9012__ask -.-> N9012__reader
    N9012__toolkit -.-> N9012__announce
    N9012__toolkit -.-> N9012__nvidia
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| BONJOUR BROWSE | input | _nmos-node._tcp and _nmos-query._tcp; off when the profile does not receive | – |
| ADDED APIS | store | POST /api/is04 {add / remove: http://host:port}, kept in is04.json | – |
| OWN NODES | input | This Tap on 127.0.0.1: ports 9012, 9013 and 9014 | – |
| ASK GATE | switch | Reads only for 30 s after the last GET /api/is04 | – |
| API READER | processor | Each 20 s: newest v1.x; 3 s connect, 20 s reply; registries by 1000 per page, at most 200 pages | – |
| RESOURCE STORE | store | Nodes, devices, sources, flows, senders, receivers merged by id; dropped after 60 s unseen | – |
| LIST BUILDER | filter | Picked node, FIND words, groups and families, own first, 8 rows per page (1 to 200), IS-05 control address | – |
| GET /api/is04 | output | APIs, a page of each kind and the opened resource with every field | – |
| DOCKER TOOLKIT | control | POST /api/nmos-toolkit install, launch, stop: nmos-cpp registry :8010 and AMWA testing tool :5000; checked each 5 s watched, else 60 s | – |
| REGISTRY ANNOUNCE | output | Bonjour _nmos-register and _nmos-query at :8010, priority 10, while the registry runs | – |
| NVIDIA CONTROLLER | control | Lab profile only, image pulled by the user: page on :3000 against the registry | – |
| GET /api/nmos-toolkit | output | Docker state, fix commands, links and containers | – |
