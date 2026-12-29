# Test: NMOS IS-04

## Automated test

From a clone of this repository alone: `node test/run.mjs` (it fetches the shell that
[module-interface.json](module-interface.json) names and writes `test/results/`; the guide is "Test a module" in the XTM's
[docs/SDK.md](https://github.com/WardBeckSystems/XTM.WBSps.ca/blob/main/docs/SDK.md#test-a-module)).

Run this command in the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca)):

```sh
node tools/module-test.mjs NMOS-IS-04.WBSps.ca
```

The command uses [test/module-test.json](test/module-test.json). It checks these items:

| Check | What it checks |
|---|---|
| `cargo test -p wbs-is04` | The families (`family`) and the groups (`group_of`) of labels. The toolkit's two devices (registry and testing, their ports and endpoints). |
| The XTM, headless, on NMOS → DISCOVERY | The IS-04 tab has its modules, with N9012 at the top right |
| `GET /api/is04` (only when the Tap answers) | The keys `apis`, `kinds`, `open`, `reading` |
| `GET /api/nmos-toolkit` (only when the Tap answers) | The keys `checked`, `docker`, `installed`, `running`, `links` |

These checks need no Docker and no NMOS node on the network.

## Test by hand

1. Open NMOS → NMOS IS-04. Make sure that the IS-04 APIS module shows `this TAP · Discovery`, `this TAP · IS-07` and
   `this TAP · IS-12`, each with a version and a count.
2. Make sure that IS-04 NODES shows this Tap's nodes, and that IS-04 DEVICES shows its devices. This Tap's devices glow.
3. Click a node. Make sure that the other lists show only its resources, and that IS-04 RESOURCE shows its fields. Click it
   again. Make sure that the lists show all.
4. Type `A566` in FIND. Make sure that each list shows only rows with A566.
5. On a list with many rows, click ‹ ›. Make sure that the list steps from ALL to each group, and that a second ‹ ›
   steps the families of the group.
6. Type a Node API (`http://<host>:<port>`) and click Add. Make sure that it shows in IS-04 APIS with ×. Click × and make
   sure that it goes.
7. With Docker installed, press TOOLKIT (INSTALL, then LAUNCH). Make sure that the key goes green, and that REGISTRY
   and TESTING open the controller (:8010/admin/) and the testing tool (:5000).

Last test by hand: not recorded in this repo.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```
