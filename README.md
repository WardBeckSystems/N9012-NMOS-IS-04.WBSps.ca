# N9012 NMOS IS-04 · WBSps.ca

This module lists each AMWA **NMOS IS-04** (Discovery & Registration) resource that the Ward-Beck Audio Tap finds. It
also installs and runs the **NMOS toolkit** in Docker.

- The XTM shows it as a tab of the **Discovery** bay (MOIP → DISCOVERY → IS-04).
- The Ward-Beck Audio Tap runs it (`/api/is04`, `/api/nmos-toolkit`, crate `wbs-is04`).
- The user asked for it (user, 2026-12-09: "there should also be an NMOS-04 and 05 rack... each needs a listing of
  all things found discovered", and "i would like to be able to install and launch docker to install the NMOS
  toolkit").

## What it finds

- **Node APIs:** the Node APIs that Bonjour finds (`_nmos-node._tcp`). Also this Tap's own nodes on 127.0.0.1
  (Discovery :9012, IS-07 :9013, IS-12 :9014), because the Bonjour of one host does not always carry them between
  processes.
- **Registry Query APIs:** the Query APIs that Bonjour finds (`_nmos-query._tcp`). The Tap follows each page
  (`Link: rel="next"`).
- **Added by hand:** a Node API or a Query API that the user types on the IS-04 DISCOVERY module.
- Each node, device, source, flow, sender and receiver, merged by id. A resource that is registered and also heard
  shows both sources. A resource that the Tap does not see for 1 min goes.
- The Tap reads each API each 20 s, and only while the tab asks. It reads nothing while the tab is off screen.
- Senders and receivers carry their device's IS-05 Connection API (`conn`) for the
  [NMOS IS-05](https://github.com/WardBeckSystems/NMOS-IS-05.WBSps.ca) bucket.

## Controls

| Module | Control | What it does |
|---|---|---|
| IS-04 DISCOVERY | TOOLKIT | The NMOS toolkit key (see below) |
| IS-04 DISCOVERY | FIND | Words typed here find rows in each list (label, second line or id, any case) |
| IS-04 DISCOVERY | Add | Adds the typed Node API (`http://host:port`) or Query API (`…/x-nmos/query`) |
| IS-04 APIS | × | Removes an API that the user added by hand |
| IS-04 NODES … IS-04 RECEIVERS | Row | Opens the resource in IS-04 RESOURCE. A node shows only its own resources in the other lists; a second click shows all |
| IS-04 NODES … IS-04 RECEIVERS | ‹ › | Steps from ALL to each group (the first word of the label: A566, MATRIX, DA…). A second ‹ › steps the families of the group (A566 BUS, A566 GUEST…) |
| IS-04 NODES … IS-04 RECEIVERS | BACK / NEXT | Steps through the pages of 8 rows |
| IS-04 RESOURCE | – | Each field of the opened resource, and the APIs that the Tap read it from |

Each module has the model number **N9012**: the port of the Tap's NMOS node. The foot of a module tells what it is.

## The NMOS toolkit (Docker)

| Container | Image | What it has |
|---|---|---|
| `wbs-nmos-registry` | `rhastie/nmos-cpp` (Sony nmos-cpp) | IS-04 Registration + Query API on :8010 (query WebSocket :8011), the nmos-js controller at `http://<host>:8010/admin/`, an MQTT broker on :1883 |
| `wbs-nmos-testing` | `amwa/nmos-testing` | The AMWA test suite at `http://<host>:5000/` |

- Both run with `--network host --restart unless-stopped`. They start again with the machine until the user stops
  them here.
- The own Bonjour of nmos-cpp cannot announce the registry beside the host's avahi. Thus the Tap announces
  `_nmos-register._tcp` and `_nmos-query._tcp` (:8010, pri 10) while the registry runs, and only while the install
  profile announces. The Tap's own nodes then register there.
- A step that only the user can do comes back as a runtime prompt (`fix`): install Docker, start its daemon, or join
  the docker group.
- The **TOOLKIT** key (`web/toolkit.ts`, `mountToolkit(el)`) is on the IS-04 DISCOVERY, IS-07 and IS-12 modules:
  - INSTALL pulls the images.
  - LAUNCH starts the containers.
  - TOOLKIT is green while they run. Press it again to stop them.
  - REGISTRY and TESTING open the toolkit's pages.
  - DOCKER (amber) opens the prompt.
- The plugin's devices (GET /api/plugins) are the two containers. The resources found on the network are other devices.

### The NVIDIA NMOS controller (lab profile)

| Container | Image | What it has |
|---|---|---|
| `wbs-nv-controller` | `nvcr.io/nvidia/holoscan-for-media/controller-ui:0.8.0` (NVIDIA Holoscan for Media) | NVIDIA's NMOS controller page at `http://<host>:3000/` (`WBS_NV_CONTROLLER_PORT`), reading the registry above |

- Only in the lab profile, only while the registry runs, and only when the image is on the machine. The Tap never
  pulls it: it is on NGC under the NVIDIA AI Product Agreement, behind a sign-in. `install.sh --profile lab` asks for
  the NGC API key (that accepts the terms), runs `docker login nvcr.io` and pulls; it keeps no key. With no image,
  GET gives the commands in `nvidia.fix`.
- Its `config.json` (`{"NMOSRegistryBaseUrl": "http://<host>:8010"}`) is written beside `tap.json` as
  `nv-controller-config.json` and mounted read only. No NVIDIA registry: the controller reads the nmos-cpp one.
- STOP stops it with the toolkit; the lab supervision launches it again at most once a minute.
- The controller connects the Tap's RX 1-16 through the Tap's NMOS node (:9012, IS-05 PATCH; `apps/discovery`).

## How to use

Open **MOIP → DISCOVERY → IS-04**, with the Tap running. Pick a node: the other lists show only what is in it. Pick any
line: IS-04 RESOURCE shows its fields. The steps of each module are in [module.json](module.json).

## Reuse it

- **As a crate:** `wbs-is04`. `plug()` gives a Tap host the routes below. `store::status(query)` gives the same JSON in
  Rust; `store::control(body)` adds or removes an API. An example that the tests run is in
  [rust/src/lib.rs](rust/src/lib.rs).
- **As a client:** any program can read `GET /api/is04` on the Tap. The Tap reads the network only while something asks.
- **As face parts:** `nmosModule`, `nmosRow` and `nmosFields` draw a list module in the XTM. `mountToolkit(el)` puts the
  TOOLKIT key on a module.

## API (on the Tap, `localhost:8467`)

    GET  /api/is04?<kind>=<page>&node=<id>&open=<kind>/<id>&rows=8&kind=<only this kind>&q=<words>&<kind>_g=<group>&<kind>_s=<family>
         {apis, kinds: {nodes|devices|sources|flows|senders|receivers: {total, page, pages, rows, groups, group, subs, sub}}, open, reading, node}
    POST /api/is04  {"add": "http://host:port", "query": bool} | {"remove": "http://host:port"}
    GET  /api/nmos-toolkit   {checked, docker, version, installed, running, registry, testing, busy, error, fix, links,
                              nvidia: {image, installed, running, url, error, fix}}
    POST /api/nmos-toolkit   {"do": "install" | "launch" | "stop"}   (in the background; GET shows how it goes)

The Tap keeps the APIs added by hand in `is04.json` beside its log (or in `WBS_IS04_FILE`).

## Files

| File | Job |
|---|---|
| `rust/src/lib.rs` | The crate root: the Bonjour daemon and the start |
| `rust/src/store.rs` | The store of resources: the Bonjour finders, the reader of each API, the APIs added by hand (`POST /api/is04`) |
| `rust/src/list.rs` | The reply of `GET /api/is04`: pages, FIND, groups, families, the opened resource |
| `rust/src/toolkit.rs` | The NMOS toolkit in Docker: the watcher, the actions, the announcement, the runtime prompt, the devices |
| `rust/src/nvidia.rs` | The NVIDIA NMOS controller in the lab profile: its config, launch rule, stop and status |
| `rust/src/plugin.rs` | The plugin for the Tap host: the routes, the devices and the start |
| `rust/build.rs` | Writes the plugin's endpoint catalogue |
| `web/index.ts` | The face: the IS-04 view (`Is04View`) |
| `web/nmos-module.ts` | The parts of an NMOS list module (module, row, fields, foot title), shared with the other NMOS faces |
| `web/toolkit.ts` | The TOOLKIT key and its runtime prompt |
| `web/is04.css` | The face's styles |
| `module.json` | The cards of the modules: what each one is, its core code and its steps |
| `test/module-test.json` | The checks for `tools/module-test.mjs` (see [TEST.md](TEST.md)) |

The other NMOS faces (IS-05, IS-07, IS-12, BCP-008) import `web/nmos-module.ts` and `web/toolkit.ts` through the XTM
shell (`src/modules/nmos.ts`), not from this repo.

## Mounted

- Tap: `modules/NMOS-IS-04.WBSps.ca` (a crate in the workspace, `wbs_is04::plug()` in `host/src/main.rs`).
- XTM: `NMOS-IS-04.WBSps.ca/` (`Is04View` in `src/views/discovery-view.ts`, `web/is04.css` in `css/xtm.css`).

## Licence

Licensed under the Apache License 2.0 (see LICENSE and NOTICE). © 2016 Tony Kuzub, contributor and maintainer
(i@like.audio). Ward-Beck Systems is a trademark.
