# N9012 NMOS IS-04 · WBSps.ca

<!-- made:blocks -->
## Block diagrams

Solid lines: audio or data. Dotted lines: side chain or control. What each block does: [BLOCKS.md](BLOCKS.md).

### N9012 NMOS IS-04 Discovery, APIs, Nodes, Lists and Resource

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

<!-- /made:blocks -->

<!-- made:top -->
| Module | What it does | Live module | Archive document | Core code |
|---|---|---|---|---|
| **N9012 NMOS IS-04 Discovery** | FINDS EVERY NMOS RESOURCE ON THE NETWORK | [#discovery-2](https://xtm.wbsps.ca/#discovery-2) | new module | [wbs-is04](https://github.com/WardBeckSystems/N9012-NMOS-IS-04.WBSps.ca/tree/main/rust/src) |
| **N9012 NMOS IS-04 APIs** | THE NODES AND REGISTRIES THAT ARE READ | [#discovery-2](https://xtm.wbsps.ca/#discovery-2) | new module | [wbs-is04](https://github.com/WardBeckSystems/N9012-NMOS-IS-04.WBSps.ca/tree/main/rust/src) |
| **N9012 NMOS IS-04 Nodes** | THE NODES FOUND | [#discovery-2](https://xtm.wbsps.ca/#discovery-2) | new module | [wbs-is04](https://github.com/WardBeckSystems/N9012-NMOS-IS-04.WBSps.ca/tree/main/rust/src) |
| **N9012 NMOS IS-04 Lists** | THE RESOURCES OF ONE KIND | [#discovery-2](https://xtm.wbsps.ca/#discovery-2) | new module | [wbs-is04](https://github.com/WardBeckSystems/N9012-NMOS-IS-04.WBSps.ca/tree/main/rust/src) |
| **N9012 NMOS IS-04 Resource** | EVERY FIELD OF ONE RESOURCE | [#discovery-2](https://xtm.wbsps.ca/#discovery-2) | new module | [wbs-is04](https://github.com/WardBeckSystems/N9012-NMOS-IS-04.WBSps.ca/tree/main/rust/src) |
<!-- /made:top -->

This module lists each AMWA **NMOS IS-04** (Discovery & Registration) resource that the Ward-Beck Audio Tap finds. It
also installs and runs the **NMOS toolkit** in Docker.

- The XTM shows it as a tab of the **Discovery** bay (NMOS → NMOS IS-04).
- The Ward-Beck Audio Tap runs it (`/api/is04`, `/api/nmos-toolkit`, crate `wbs-is04`).
- The user asked for it (user, 2026-12-09: "there should also be an NMOS-04 and 05 rack... each needs a listing of
  all things found discovered", and "i would like to be able to install and launch docker to install the NMOS
  toolkit").

## Manual

<!-- made:manual -->
The same manual is in the console: put the pointer on the module and press **?**.

- N9012 NMOS IS-04 Discovery
- N9012 NMOS IS-04 APIs
- N9012 NMOS IS-04 Nodes
- N9012 NMOS IS-04 Lists
- N9012 NMOS IS-04 Resource

### N9012 NMOS IS-04 Discovery

#### What it is for

This module starts the search for NMOS equipment on the network. NMOS IS-04 is the standard for discovery and registration. Use it to count what is there, to find a name and to add a device by its address.

#### How it works

The Audio Tap finds nodes and registries by Bonjour and reads each one every 20 s while this tab is on screen. The result fills the lists beside this module. The toolkit key can also run a registry and the test tool of AMWA (Advanced Media Workflow Association) in Docker on this computer. Other equipment can then register there.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **TOOLKIT** | Installs, starts and stops the NMOS toolkit. It says INSTALL, then LAUNCH, then TOOLKIT in green while the toolkit runs. It says DOCKER when Docker is not ready. Push it then to read what to do. |
| 2 | **REGISTRY** | Shown only while the registry runs. Opens the page of the registry, on port 8010. |
| 3 | **TESTING** | Shown only while the test tool runs. Opens the page of the AMWA test tool, on port 5000. |
| 4 | **Count screen** | Shows the number of NODES and of REGISTRIES that answer. It shows LOOKING… at the start. |
| 5 | **FIND** | Shows only the lines that have your words, in all lists. It looks in the name, the second line and the identifier. |
| 6 | **Address box** | Takes the address of a node, such as http://host:port. For a registry, add /x-nmos/query to the address. |
| 7 | **ADD** | Adds the address in the box. The Tap keeps it after a restart. |

#### How to add a device that is not found

1. Find the address and the port of its Node API in the manual of the device.
2. Type http://, the address, a colon and the port in the address box.
3. Push ADD.
4. Look for the address in IS-04 APIS.

**Result:** Its key lights in IS-04 APIS, and its resources come into the lists.

#### How to run a registry on this computer

1. Install Docker and start it.
2. Push INSTALL and wait until the key says LAUNCH.
3. Push LAUNCH and wait until the key says TOOLKIT.
4. Push REGISTRY to see what is registered.

**Result:** The nodes of the Tap register, and other NMOS equipment can use port 8010 of this computer.

#### How to find one name in all lists

1. Click FIND.
2. Type a part of the name.
3. Read the lists beside the module.
4. Clear FIND to see all lines again.

**Result:** Each list shows only the lines that have your words.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The count screen shows NO TAP. | The Audio Tap does not run on this computer. | Start the Ward-Beck Audio Tap on this computer. If you do not have it, push the NO TAP screen to download it. |
| The toolkit key says DOCKER. | Docker is not installed, not started, or not permitted for the Tap. | Push the key. Copy the command that it shows, and run it in a terminal. |
| ADD gives a message about http://. | The address does not start with http://. | Type the address again with http:// at the start. An https:// address does not work. |
| The lists are shorter than you expect. | FIND still has words, or a node is picked. | Clear FIND, and push the picked node again in IS-04 NODES. |

#### Good to know

- TOOLKIT asks you before it stops the registry. Equipment that is registered there loses its registry.

### N9012 NMOS IS-04 APIs

#### What it is for

This module shows each address that the Audio Tap reads for NMOS. Use it to see if a device or registry answers.

#### How it works

Each line is one address of a node or of a registry. Some come from Bonjour, some are the nodes of this Tap, and some are yours from the address box in IS-04 DISCOVERY. The Tap reads each one every 20 s and puts all results together in the lists.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **List** | Shows the name of each address. The second line shows node or registry, the version and the number of resources. The key of a line lights while the address answers. |
| 2 | **×** | On a line that you added. Removes an address that you added by hand. |

#### How to make sure that a device answers

1. Find the address of the device in the list.
2. Look at the key of the line.
3. Read the second line.

**Result:** A lit key and a version show that the Tap reads the device.

#### How to remove an old address

1. Find the line that has × on it.
2. Push ×.

**Result:** The line goes away, and its resources leave the lists after 1 min.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| A line shows “no answer”. | The device is off, or its address or port changed. | Hold the pointer on the line and read the cause. Correct the network, or remove the line and add the new address. |
| The list shows “Listening…”. | Nothing announces NMOS on this network. | Add an address in IS-04 DISCOVERY, or make sure that Bonjour can pass through the network switch. |
| A line has no ×. | The Tap found that address itself. | No action is necessary. The line goes away when the device leaves the network. |

### N9012 NMOS IS-04 Nodes

#### What it is for

This module lists the NMOS nodes: usually one node for each piece of equipment. Use it to show only one piece of equipment in the other lists.

#### How it works

A node holds devices, and the devices hold sources, flows, senders and receivers. When you pick a node here, the lists of the other kinds show only its parts, and a dot stands in their titles. The fields of the node open in IS-04 RESOURCE.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **‹ and ›** | Shown when the names make more than one group. Step through the groups of names. A group is the first word of the name. |
| 2 | **List** | Shows 8 nodes on a page. Push a node to filter the other lists. Push it again to show everything. The key of the picked node lights. |
| 3 | **BACK and NEXT** | Shown when there are more than 8 nodes. Turn the pages. The words between them show the lines and the total. |

#### How to show only the parts of one device

1. Find the node. Push NEXT if necessary.
2. Push its line.
3. Read IS-04 SENDERS and IS-04 RECEIVERS.
4. Push the same line again.

**Result:** The lists show one node, and then all nodes again.

#### How to read the address of a node

1. Push the node.
2. Look at href in IS-04 RESOURCE.

**Result:** You have the address that you need for a controller or for a test.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The other lists are almost empty. | A node is still picked. | Push the picked node again. Its key goes dark. |
| The list shows “Nothing finds” and your words. | FIND in IS-04 DISCOVERY has words that no node has. | Clear FIND. |
| The list shows “None found”. | No node answers the Tap. | Look at IS-04 APIS, and add an address in IS-04 DISCOVERY. |

### N9012 NMOS IS-04 Lists

#### What it is for

These five modules have the same face, one for each kind: IS-04 DEVICES, IS-04 SOURCES, IS-04 FLOWS, IS-04 SENDERS and IS-04 RECEIVERS. Use them to find one resource of the network.

#### How it works

A source is where the sound or picture comes from, and a flow is one format of it. A sender puts a flow on the network, and a receiver takes one. The lists show the node that you pick in IS-04 NODES, or all nodes. FIND in IS-04 DISCOVERY works on all of them.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **‹ and ›** | Shown when the names make more than one group. Step from ALL through the groups of names. A group is the first word of the name, such as MATRIX. A second pair of keys steps through the families of a large group. |
| 2 | **List** | Shows 8 resources on a page. The key of a sender or receiver lights while it is active. In the other lists it lights for a resource of this Tap. Push a line to open it, and push it again to close it. |
| 3 | **BACK and NEXT** | Shown when there are more than 8 lines. Turn the pages. The words between them show the lines and the total. |

#### How to find an active sender

1. Push the node in IS-04 NODES.
2. Look at IS-04 SENDERS.
3. Push › until the group of the sender shows, if there are groups.
4. Find the line with a lit key and push it.

**Result:** IS-04 RESOURCE shows all fields of that sender.

#### How to compare what a receiver takes with what is sent

1. Push the receiver in IS-04 RECEIVERS and read its caps field.
2. Push the flow in IS-04 FLOWS and read its media\_type field.
3. Compare the two.

**Result:** The receiver can take the flow when its caps field has the same media type.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| A list misses resources that you know. | A node, a group or FIND makes the list shorter. | Push the picked node again, step with ‹ to ALL, and clear FIND. |
| The key of a sender is dark. | The sender is off. | Look at its state on the NMOS IS-05 tab. Start it on the device or with a controller. |
| A resource goes away. | The Tap did not see it for 1 min. | Make sure that the device is on the network. Then look at IS-04 APIS. |

### N9012 NMOS IS-04 Resource

#### What it is for

This module shows each field of the resource that you pick in one of the lists. Use it to read an identifier, an address or a format exactly as the device gives it.

#### How it works

The Audio Tap keeps the last answer of the device. This module prints it with no change, one field on each line. The last field, read from, tells which address gave the answer. The title at the foot changes to the kind, such as IS-04 SENDER.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Fields** | Show the name of each field and its value. An empty value shows as —. Before you pick a line, the screen tells you to click a node or row. |

#### How to get the stream description address of a sender

1. Push the sender in IS-04 SENDERS.
2. Find manifest\_href in the fields.
3. Select the text and copy it.
4. Paste the address where your equipment asks for the SDP (Session Description Protocol) file.

**Result:** The equipment can read the stream description from the sender.

#### How to find the device of a receiver

1. Push the receiver in IS-04 RECEIVERS.
2. Copy the value of device\_id.
3. Clear FIND in IS-04 DISCOVERY and paste the value there.
4. Look at IS-04 DEVICES.

**Result:** IS-04 DEVICES shows only that device.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The screen only shows the instruction text. | No line is open. A second push on a line closes it. | Push a line one time in a list. |
| A value is not the newest one. | The Tap reads each device every 20 s. | Wait 20 s and look again. |
<!-- /made:manual -->

## Front

<!-- made:front -->
<img src="docs/front.png" alt="The front of the N9012 NMOS IS-04 Discovery" height="420">
<img src="docs/front-n9012-is-04-apis.png" alt="The front of the N9012 NMOS IS-04 APIs" height="420">
<img src="docs/front-n9012-is-04-nodes.png" alt="The front of the N9012 NMOS IS-04 Nodes" height="420">
<img src="docs/front-n9012-is-04-devices.png" alt="The front of the N9012 NMOS IS-04 Lists" height="420">
<img src="docs/front-n9012-nmos-is-04-resource.png" alt="The front of the N9012 NMOS IS-04 Resource" height="420">
<!-- /made:front -->

## In its bucket

<!-- made:bucket -->
<img src="docs/bucket.png" alt="The whole bucket: DISCOVERY in the XTM" width="100%">
<!-- /made:bucket -->

## Its board

<!-- made:board -->
Hold the model number N9012 for 0.6 s: the board opens.

<img src="docs/pcb.png" alt="The board: IN, GUIDE, CIRCUIT, SETTINGS, OUT" width="100%">
<!-- /made:board -->

## How to use

<!-- made:use -->
Open the XTM at [#discovery-2](https://xtm.wbsps.ca/#discovery-2). The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) must run on the same computer.

**N9012 NMOS IS-04 Discovery**

1. WATCH the count of NODES.
2. PUSH FIND and type a name.
3. WATCH the lists show only that name.
4. PUSH the box and type a node address.
5. PUSH ADD.
6. WATCH the node show in IS-04 APIS.

**N9012 NMOS IS-04 APIs**

1. WATCH the lines. Each is one address.
2. WATCH the key. Lit means it answers.
3. PUSH × to remove one that you added.
4. WATCH its line go away.

**N9012 NMOS IS-04 Nodes**

1. PUSH NEXT to see more nodes.
2. PICK a node.
3. WATCH the other lists show only its parts.
4. PICK the same node again.
5. WATCH the lists show everything.

**N9012 NMOS IS-04 Lists**

1. PUSH › to show one group.
2. PUSH NEXT to see more lines.
3. PICK a line.
4. WATCH its fields show in IS-04 RESOURCE.

**N9012 NMOS IS-04 Resource**

1. PICK a node in IS-04 NODES.
2. PICK a line in IS-04 SENDERS.
3. WATCH every field of that sender here.
<!-- /made:use -->

Open **NMOS → NMOS IS-04**, with the Tap running. Pick a node: the other lists show only what is in it. Pick any
line: IS-04 RESOURCE shows its fields. The steps of each module are in [module.json](module.json).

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

## Ins and outs

<!-- made:io -->
In: data only, no audio; out: nothing.
<!-- /made:io -->

## API

<!-- made:api -->
The Tap answers on `http://localhost:8467`. The answers below are from a Tap with no settings, cut where "…" stands. Send a body with `curl -s localhost:8467/<route> -d '<body>'`.

**`GET /api/is04`**: gives these items.

```json
{
  "apis": [],
  "kinds": {
    "nodes": { "total": 0, "page": 0, "pages": 1, "rows": [] },
    "devices": { "total": 0, "page": 0, "pages": 1, "rows": [] },
    "sources": { "total": 0, "page": 0, "pages": 1, "rows": [] },
    "flows": { "total": 0, "page": 0, "pages": 1, "rows": [] },
    "senders": { "total": 0, "page": 0, "pages": 1, "rows": [] },
    "receivers": { "total": 0, "page": 0, "pages": 1, "rows": [] }
  },
  "open": null,
  "reading": true,
  "node": null
}
```

**`POST /api/is04`**

```jsonc
{"add":"http://192.0.2.10:8010","query":true}
   → { "ok": true }
{"remove":"http://192.0.2.10:8010"}
   → { "ok": true }
```

**`GET /api/nmos-toolkit`**

```json
{
  "supervised": false,
  "stopped_by_user": false,
  "restarts": 0,
  "checked": true,
  "docker": "stopped",
  "version": null,
  "installed": false,
  "running": false,
  "registry": false,
  "testing": false,
  "busy": null,
  "error": null,
  "fix": {
    "title": "Start Docker",
    "why": "Docker is installed but its daemon is not running.",
    "options": [{ "…": "3 keys" }, "… 1 more"]
  },
  "links": {
    "registry": "http://192.0.2.20:8010/admin/",
    "testing": "http://192.0.2.20:5000/",
    "query": "http://192.0.2.20:8010/x-nmos/query/"
  },
  "…": "1 more key"
}
```

**`POST /api/nmos-toolkit`**
<!-- /made:api -->

## Hooks and handles

<!-- made:hooks -->
### DSP and engine

Crate [`wbs-is04`](https://github.com/WardBeckSystems/N9012-NMOS-IS-04.WBSps.ca/tree/main/rust/src)

| Public item | What it does |
|---|---|
| `fn plug()` (`plugin`) | Registers the IS-04 plugin with the host. |
| `const KINDS: [&str; 6] = ["nodes", "devices", "sources", "flows", "senders" …` (`store`) | The six IS-04 resource kinds, in their order on the bucket. |
| `fn start()` (`store`) | Loads the APIs added by hand, and starts the two Bonjour finders and the reader. |
| `fn control(request: &Map<String, Value>) -> Result<Value, String>` (`store`) | POST /api/is04 {add \| remove: "http://host:port"}: adds a Node API by hand ({add, query: true}: a Query API). |
| `fn start()` (`toolkit`) | Starts the watcher thread. |
| `fn status() -> Value` (`toolkit`) | GET /api/nmos-toolkit: the state, the fix and the links. |
| `fn devices() -> Vec<wbs_plugin::Device>` (`toolkit`) | Gives the toolkit's two containers as devices (GET /api/plugins): the nmos-cpp registry (:8010, announced by the Tap while it runs) and the AMWA testing tool (:5000). |
| `fn control(request: &Map<String, Value>) -> Result<Value, String>` (`toolkit`) | POST /api/nmos-toolkit {do: "install" \| "launch" \| "stop"}: starts the action in the background. |
| `fn start()` | Starts the finders and the toolkit's watcher. |

Crate [`wbs-is04`](https://github.com/WardBeckSystems/N9012-NMOS-IS-04.WBSps.ca/tree/main/rust/src)

| Public item | What it does |
|---|---|
| `fn plug()` (`plugin`) | Registers the IS-04 plugin with the host. |
| `const KINDS: [&str; 6] = ["nodes", "devices", "sources", "flows", "senders" …` (`store`) | The six IS-04 resource kinds, in their order on the bucket. |
| `fn start()` (`store`) | Loads the APIs added by hand, and starts the two Bonjour finders and the reader. |
| `fn control(d: &Map<String, Value>) -> Result<Value, String>` (`store`) | POST /api/is04 {add \| remove: "http://host:port"}: adds a Node API by hand ({add, query: true}: a Query API). |
| `fn start()` (`toolkit`) | Starts the watcher thread. |
| `fn status() -> Value` (`toolkit`) | GET /api/nmos-toolkit: the state, the fix and the links. |
| `fn devices() -> Vec<wbs_plugin::Device>` (`toolkit`) | Gives the toolkit's two containers as devices (GET /api/plugins): the nmos-cpp registry (:8010, announced by the Tap while it runs) and the AMWA testing tool (:5000). |
| `fn control(d: &Map<String, Value>) -> Result<Value, String>` (`toolkit`) | POST /api/nmos-toolkit {do: "install" \| "launch" \| "stop"}: starts the action in the background. |
| `fn start()` | Starts the finders and the toolkit's watcher. |

### Face

| Export | File | What it is |
|---|---|---|
| `class Is04View` | [web/index.ts](web/index.ts) | The IS-04 view: the IS-04 module, the APIS module, one module for each kind, and the RESOURCE module. |
| `const escapeHtml` | [web/nmos-module.ts](web/nmos-module.ts) | Escapes text for HTML. |
| `const esc` | [web/nmos-module.ts](web/nmos-module.ts) | The same function under its former name. |
| `nmosModule(tag, label, rows, empty, pager?, groups?)` | [web/nmos-module.ts](web/nmos-module.ts) | Gives the HTML of one M498 module of rows (8 rows on a page). |
| `const nmosRow` | [web/nmos-module.ts](web/nmos-module.ts) | Gives the HTML of one row: the name above its second line. |
| `const nmosFields` | [web/nmos-module.ts](web/nmos-module.ts) | Gives the HTML of a resource's fields on the strip card. |
| `setFoot(foot, title)` | [web/nmos-module.ts](web/nmos-module.ts) | Writes a foot title again as one whole text. |
| `mountToolkit(host)` | [web/toolkit.ts](web/toolkit.ts) | Puts the toolkit's keys into `host` (inside a module) and polls while that module shows. |

`data-*` handles (the code looks for them): `data-act`, `data-does`, `data-fix-copy`, `data-fix-dismiss`, `data-is04-act`, `data-is04-find`, `data-is04-list`, `data-is04-mode`, `data-is04-open`, `data-is04-props`, `data-is04-rm`, `data-is04-title`, `data-is04-url`, `data-kit`, `data-kit-open`, `data-kit-state`, `data-nmos-group`, `data-nmos-kit`, `data-nmos-page`, `data-nmos-sub`, `data-step`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-is04-api`, `data-is04-rm-host`, `data-rack-break`, `data-rack-group`, `data-rack-units`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
The crate `wbs-is04` is a member of the workspace of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap), where this repo is `modules/NMOS-IS-04.WBSps.ca`. It builds there, not alone. Another crate of the workspace uses it with:

```toml
[dependencies]
wbs-is04 = { path = "../../NMOS-IS-04.WBSps.ca/rust" }
```

The example [rust/src/lib.rs](rust/src/lib.rs):

```rust
use wbs_is04::store::{family, group_of, status};

// The same query as GET /api/is04?kind=senders&rows=8: one page of the senders found.
let reply = status("kind=senders&rows=8");
let senders = &reply["kinds"]["senders"];
println!("{} senders on {} pages", senders["total"], senders["pages"]);
assert_eq!(senders["total"], 0); // nothing is found before start()

// The two steps of a list's ‹ › keys.
assert_eq!(group_of("A566 BUS 1"), "A566");
assert_eq!(family("A566 BUS 1"), "A566 BUS");
```

Build and test:

```sh
git clone --recurse-submodules https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
cargo test -p wbs-is04

# the face, in the XTM
git clone --recurse-submodules https://github.com/WardBeckSystems/XTM.WBSps.ca && cd XTM.WBSps.ca
npm install && npx vite
```
<!-- /made:build -->

## Reuse it

<!-- made:reuse -->
- **As a Tap plugin**: `wbs-is04` plugs into the Audio Tap. Put it in the dependencies of `host/`; the host finds its `plug()`. Leave it out, and the Tap runs without it.
- **As a face**: the XTM mounts this repo as `NMOS-IS-04.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/views/discovery-view.ts`):

  ```ts
  import { Is04View } from '../../NMOS-IS-04.WBSps.ca/web';
  ```
- **Licence**: Apache 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). Keep the notices. Ward-Beck Systems is a trademark; the licence does not cover the name.
<!-- /made:reuse -->

- **As a crate:** `wbs-is04`. `plug()` gives a Tap host the routes below. `store::status(query)` gives the same JSON in
  Rust; `store::control(body)` adds or removes an API. An example that the tests run is in
  [rust/src/lib.rs](rust/src/lib.rs).
- **As a client:** any program can read `GET /api/is04` on the Tap. The Tap reads the network only while something asks.
- **As face parts:** `nmosModule`, `nmosRow` and `nmosFields` draw a list module in the XTM. `mountToolkit(el)` puts the
  TOOLKIT key on a module.

## Test

<!-- made:test -->
The tests and the procedure by hand: [TEST.md](TEST.md). From the XTM's folder:

```sh
node tools/module-test.mjs NMOS-IS-04.WBSps.ca
```
<!-- /made:test -->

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
  [NMOS IS-05](https://github.com/WardBeckSystems/N705-NMOS-IS-05.WBSps.ca) bucket.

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

## API (on the Tap, `localhost:8467`)

    GET  /api/is04?<kind>=<page>&node=<id>&open=<kind>/<id>&rows=8&kind=<only this kind>&q=<words>&<kind>_g=<group>&<kind>_s=<family>
         {apis, kinds: {nodes|devices|sources|flows|senders|receivers: {total, page, pages, rows, groups, group, subs, sub}}, open, reading, node}
    POST /api/is04  {"add": "http://host:port", "query": bool} | {"remove": "http://host:port"}
    GET  /api/nmos-toolkit   {checked, docker, version, installed, running, registry, testing, busy, error, fix, links,
                              nvidia: {image, installed, running, url, error, fix}}
    POST /api/nmos-toolkit   {"do": "install" | "launch" | "stop"}   (in the background; GET shows how it goes)

- `rows` is 1 to 200 (default 8). `<kind>=<page>` starts at 0.
- Each entry of `apis` is `{kind, base, name, manual, ver, count, error}`.
- `add` must start with `http://`. With `"query": true` it is a Query API. `remove` removes only an API added by hand.
- GET `/api/nmos-toolkit` also gives `supervised`, `stopped_by_user` and `restarts` (lab supervision).
- The toolkit refuses an action while Docker is not ready, or while another action runs.

The Tap keeps the APIs added by hand in `is04.json` beside its log (or in `WBS_IS04_FILE`). The ports of this Tap's
own nodes come from `WBS_NMOS_PORT`, `WBS_IS07_PORT` and `WBS_IS12_PORT`. With the Local only profile, the Tap does
not browse Bonjour.

## Install

The engine is part of the Audio Tap, and the face is part of the XTM (Ward-Beck XTM console).

1. Install the Audio Tap. See [Quick Start](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap#-quick-start).
2. Open https://xtm.wbsps.ca on the same computer.
3. For the NMOS toolkit only: install Docker and start it. Then press TOOLKIT (INSTALL, then LAUNCH).

To install a changed engine, build the Tap with this repository in `modules/NMOS-IS-04.WBSps.ca`. Then run
`linux/install.sh` in the Tap's folder.

## MIDI 2.0

The draft profile is in [midi/README.md](midi/README.md) and [midi/profile.json](midi/profile.json). The `is04` plugin
publishes no parameters. The tool `tools/midi2_profiles.py` of the WBSps.ca workspace writes these files. Do not edit
them by hand.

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

- Tap: `modules/NMOS-IS-04.WBSps.ca` (a crate in the workspace). `host/Cargo.toml` names it, and `host/build.rs` calls
  `wbs_is04::plug()`.
- XTM: `NMOS-IS-04.WBSps.ca/` (`Is04View` in `src/views/discovery-view.ts`, `web/is04.css` in `css/xtm.css`).

## Test this repository alone

A clone of this repository is enough: the shared crates come from git.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```

## Licence

Licensed under the Apache License 2.0 (see LICENSE and NOTICE). © 2016 Tony Kuzub, contributor and maintainer
(i@like.audio). Ward-Beck Systems is a trademark.
