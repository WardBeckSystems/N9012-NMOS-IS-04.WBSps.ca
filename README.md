# NMOS IS-04 · WBSps.ca

The Ward-Beck Audio Tap's AMWA **NMOS IS-04** (Discovery & Registration) listing, plus the **NMOS toolkit** in Docker, as a module. It holds the face (`web/`, a tab of the XTM Discovery bay) and the Tap plugin (`rust/`, crate `wbs-is04`).

## Everything found

- **Node APIs:** found on Bonjour (`_nmos-node._tcp`), plus this Tap's own nodes on 127.0.0.1 (Discovery :9012, IS-07 :9013, IS-12 :9014; one host's Bonjour does not always carry them between processes).
- **Registry Query APIs:** found on Bonjour (`_nmos-query._tcp`), every page followed (`Link: rel="next"`).
- **Added by hand:** any Node or Query API.
- Every node, device, source, flow, sender and receiver, merged by id: a resource registered and heard says both. One unseen for a minute is dropped.
- Read every 20 s, and only while the tab asks. Nothing is read off screen.
- Senders and receivers carry their device's IS-05 Connection API (`conn`) for the [NMOS IS-05](https://github.com/WardBeckSystems/NMOS-IS-05.WBSps.ca) rack.

## The NMOS toolkit (Docker)

| container | image | what |
|---|---|---|
| `wbs-nmos-registry` | `rhastie/nmos-cpp` (Sony nmos-cpp) | IS-04 Registration + Query API on :8010 (query WebSocket :8011), the nmos-js controller at `http://<host>:8010/admin/`, MQTT broker :1883 |
| `wbs-nmos-testing` | `amwa/nmos-testing` | the AMWA test suite at `http://<host>:5000/` |

- Both run with `--network host --restart unless-stopped`: they come back with the machine until stopped here.
- nmos-cpp's own Bonjour can't announce the registry beside the host's avahi, so the Tap announces `_nmos-register._tcp` and `_nmos-query._tcp` (:8010, pri 10) while it runs. The Tap's own nodes then register there.
- Anything only the user can do comes back as a runtime prompt (`fix`): install Docker, start its daemon, or join the docker group.
- The **TOOLKIT** key (`web/toolkit.ts`, `mountToolkit(el)`) sits on the IS-04, IS-07 and IS-12 modules:
  - INSTALL pulls the images.
  - LAUNCH starts the containers.
  - TOOLKIT is lit while they run; press it again to stop them.
  - REGISTRY and TESTING open the toolkit's pages.
  - DOCKER (amber) opens the prompt.

## API (on the Tap, `localhost:8467`)

    GET  /api/is04?<kind>=<page>&node=<id>&open=<kind>/<id>&rows=8&kind=<only this kind>
         {apis, kinds: {nodes|devices|sources|flows|senders|receivers: {total, page, pages, rows}}, open, reading}
    POST /api/is04  {"add": "http://host:port", "query": bool} | {"remove": "http://host:port"}
    GET  /api/nmos-toolkit   {docker, version, installed, running, registry, testing, busy, error, fix, links}
    POST /api/nmos-toolkit   {"do": "install" | "launch" | "stop"}   (in the background; GET says how it goes)

Hand-added APIs are saved in `is04.json` beside the Tap's log (`WBS_IS04_FILE`).

## Mounted

- Tap: `modules/NMOS-IS-04.WBSps.ca` (crate in the workspace, `wbs_is04::plug()` in `host/src/main.rs`).
- XTM: `NMOS-IS-04.WBSps.ca/` (`Is04View` in `src/views/discovery-view.ts`, `web/is04.css` in `css/xtm.css`). The NMOS IS-05 face uses its shared row and module helpers.

© 2016 Tony Kuzub. Ward-Beck Systems is a trademark. Licensed under the Apache License 2.0; maintainer: i@like.audio.
