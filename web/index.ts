/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of NMOS (Networked Media Open Specifications) IS-04: a tab of the Discovery bay. It lists each NMOS resource that the Tap finds.
 *
 * Why: the user asked for it (user, 2026-12-09: "there should also be an NMOS-04 and 05 rack... each needs a listing
 * of all things found discovered"). The Tap reads the resources (GET /api/is04, rust/src/store.rs in this repository).
 *
 * The modules:
 * - DISCOVERY: the NMOS TOOLKIT key (toolkit.ts) and a count of what the Tap found. Add a Node API (Application
 *   Programming Interface, http://host:port) or
 *   a registry's Query API (…/x-nmos/query) by hand here.
 * - APIS: each Node API (Bonjour, and this Tap's own) and each registry Query API that the Tap reads, with its
 *   version and its count.
 * - NODES … RECEIVERS: each resource found, 8 on a module. BACK / NEXT step through the rest. Click a node to show
 *   only its own resources in the other lists. Click it again to show all. Click a row to open it in RESOURCE.
 * - RESOURCE: the opened resource, with each field and where the Tap read it from.
 * - FIND: words typed on the DISCOVERY module find items in each list (label, second line or id). Each list has groups
 *   by module (the first word of the label: A566, MATRIX, DA…). ‹ › at the top steps from ALL to each group. When
 *   a group is picked, a second ‹ › steps its families (the label up to its first number: A566 BUS, A566 GUEST…).
 *
 * Used by: the XTM (Ward-Beck XTM console) src/views/discovery-view.ts (Is04View). The other NMOS faces use the list parts
 * (nmos-module.ts) and the toolkit key (toolkit.ts) through the XTM shell (src/modules/nmos.ts).
 */

import { ShownTimer } from '../../src/modules/visible-loop';
import { registerApiHover, type ApiTarget } from '../../src/app/api-hover';
import { mountToolkit } from './toolkit';
import { nmosModule, nmosRow, nmosFields, setFoot } from './nmos-module';
import { escapeMarkup } from '../../src/core/escape-markup';
import { tapBase } from '../../src/core/tap-base';
import { tell } from '../../src/app/ask';

export { mountToolkit } from './toolkit';
export { nmosModule, nmosRow, nmosFields, setFoot } from './nmos-module';

/** The Tap's address. Why: the face reads and writes /api/is04 on the local Tap. */
const DAEMON = tapBase();
/** The time between two polls of /api/is04, in milliseconds. Why: the poll runs only while a module of the view shows. */
const POLL_MILLISECONDS = 3000;
/** The resource kinds, in the order of their modules. Why: the query, the lists and the groups all use this order. */
const KINDS = ['nodes', 'devices', 'sources', 'flows', 'senders', 'receivers'] as const;
/**
 * The model number at the top right of each module: the port of the Tap's NMOS node (user, 2026-12-17).
 *
 * Why: one number for the module and its lists. The foot names each module, with the name of the specification:
 * IS-04 DISCOVERY, IS-04 APIS, IS-04 NODES…
 */
const MODEL = 'N9012';

/**
 * The IS-04 view: the IS-04 module, the APIS module, one module for each kind, and the RESOURCE module.
 *
 * Why: the Discovery bay shows this view in its IS-04 tab. The view polls the Tap only while one of its modules
 * shows ("lazy off screen").
 */
export class Is04View {
  private reply: any = null;
  private online: boolean | null = null;
  private page: Record<string, number> = {};
  /** The group shown in each list ('' = all), and the groups that each list had at the last poll. */
  private group: Record<string, string> = {};
  private groups: Record<string, [string, number][]> = {};
  private sub: Record<string, string> = {};
  private subs: Record<string, [string, number][]> = {};
  private find = '';
  private findTimer = 0;
  private node = '';
  private open = '';
  private key = '';

  /** Keeps the host element. Why: build() draws the view into it. */
  constructor(private host: HTMLElement) {}

  /**
   * Draws the view, connects the clicks and FIND, and starts the poll.
   *
   * Why: discovery-view.ts calls it once when the IS-04 tab is made. FIND waits 250 milliseconds after the last key, so that
   * one poll goes for each word.
   */
  build(): this {
    this.host.innerHTML = `
      <section class="dv-m498 nmos-tools" data-rack-break="page" data-rack-group="NMOS IS-04" aria-label="NMOS IS-04">
        <div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>${MODEL}</span></div><div class="wbs-mod-does">IS-04 DISCOVERY</div>
        <div data-nmos-kit></div>
        <div class="nmos-mode" data-is04-mode></div>
        <input class="nmos-find" type="search" spellcheck="false" placeholder="FIND" data-is04-find aria-label="Find in every list">
        <div class="dv-add">
          <textarea rows="3" spellcheck="false" data-is04-url placeholder="http://node:port or http://registry:port/x-nmos/query" aria-label="NMOS node or registry to add"></textarea>
          <div class="dv-add-row"><button type="button" class="wbs-key dv-btn" data-is04-act="add">Add</button></div>
        </div>
        <i class="dv-screw dv-screw-bottom"></i>
      </section>
      <div class="dv-rack nmos-rack" data-is04-list="apis"></div>
      ${KINDS.map((kind) => `<div class="dv-rack nmos-rack" data-is04-list="${kind}"></div>`).join('')}
      <section class="dv-m498 nmos-detail" data-rack-units="2" style="--rack-units:2" aria-label="The resource opened">
        <div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>${MODEL}</span></div><div class="wbs-mod-does" data-is04-title>IS-04 RESOURCE</div>
        <div class="nmos-props" data-is04-props></div>
        <i class="dv-screw dv-screw-bottom"></i>
      </section>`;
    mountToolkit(this.host.querySelector<HTMLElement>('[data-nmos-kit]')!);
    this.host.addEventListener('click', (clickEvent) => this.click(clickEvent));
    this.host.querySelector<HTMLInputElement>('[data-is04-find]')!.addEventListener('input', (inputEvent) => {
      clearTimeout(this.findTimer);
      const words = (inputEvent.target as HTMLInputElement).value.trim();
      this.findTimer = window.setTimeout(() => { this.find = words; this.page = {}; this.group = {}; this.sub = {}; this.key = ''; this.poll(); }, 250);
    });
    registerApiHover((element) => this.apiOf(element));
    const timer = new ShownTimer(POLL_MILLISECONDS, () => this.poll());
    this.host.querySelectorAll('.nmos-tools, .nmos-detail').forEach((module) => timer.watch(module));
    return this;
  }

  /** Gives the query string of GET /api/is04 (pages, groups, FIND, node, open). Why: the Tap pages and filters the lists. */
  private query(): string {
    const parameters = new URLSearchParams();
    for (const kind of KINDS) if (this.page[kind]) parameters.set(kind, String(this.page[kind]));
    for (const kind of KINDS) if (this.group[kind]) parameters.set(`${kind}_g`, this.group[kind]);
    for (const kind of KINDS) if (this.group[kind] && this.sub[kind]) parameters.set(`${kind}_s`, this.sub[kind]);
    if (this.find) parameters.set('q', this.find);
    if (this.node) parameters.set('node', this.node);
    if (this.open) parameters.set('open', this.open);
    const queryString = parameters.toString();
    return queryString ? `?${queryString}` : '';
  }

  /** Reads GET /api/is04 and draws the view again. Why: the face shows what the Tap finds; NO TAP when it does not answer. */
  private poll(): void {
    fetch(`${DAEMON}/api/is04${this.query()}`, { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() : Promise.reject(response.status)))
      .then((reply) => { this.online = true; this.reply = reply; this.render(); })
      .catch(() => { this.online = false; this.reply = null; this.render(); });
  }

  /** Sends POST /api/is04 (add or remove an API), then polls. Why: the user adds and removes nodes and registries by hand. */
  private post(body: unknown): void {
    fetch(`${DAEMON}/api/is04`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })
      .then((response) => response.json()).then((reply) => { if (reply?.error) void tell(reply.error); this.poll(); }).catch(() => this.poll());
  }

  /**
   * Handles each click in the view: Add, × (remove), the group and family steppers, BACK / NEXT and a row.
   *
   * Why: one listener on the view's element handles all of its keys, also after each new draw.
   */
  private click(clickEvent: Event): void {
    const target = clickEvent.target as HTMLElement;
    if (target.closest('[data-is04-act="add"]')) {
      const box = this.host.querySelector<HTMLTextAreaElement>('[data-is04-url]')!;
      const address = box.value.trim();
      if (!address) return;
      const query = /\/x-nmos\/query/.test(address);
      const origin = /^(https?:\/\/[^/]+)/.exec(address);
      this.post({ add: origin ? origin[1] : address, query });
      box.value = '';
      return;
    }
    const removed = target.closest<HTMLElement>('[data-is04-rm]')?.dataset.is04Rm;
    if (removed) { clickEvent.stopPropagation(); this.post({ remove: removed }); return; }
    const groupButton = target.closest<HTMLElement>('[data-nmos-group]');
    if (groupButton) {
      // ‹ › steps from ALL to each group, then back to ALL.
      const kind = groupButton.dataset.nmosGroup!, names = ['', ...(this.groups[kind] ?? []).map(([name]) => name)];
      const position = Math.max(0, names.indexOf(this.group[kind] ?? ''));
      this.group[kind] = names[(position + +groupButton.dataset.step! + names.length) % names.length];
      this.sub[kind] = ''; this.page[kind] = 0; this.key = ''; this.poll(); return;
    }
    const subButton = target.closest<HTMLElement>('[data-nmos-sub]');
    if (subButton) {
      const kind = subButton.dataset.nmosSub!, names = ['', ...(this.subs[kind] ?? []).map(([name]) => name)];
      const position = Math.max(0, names.indexOf(this.sub[kind] ?? ''));
      this.sub[kind] = names[(position + +subButton.dataset.step! + names.length) % names.length];
      this.page[kind] = 0; this.key = ''; this.poll(); return;
    }
    const pageButton = target.closest<HTMLElement>('[data-nmos-page]');
    if (pageButton) { const kind = pageButton.dataset.nmosPage!; this.page[kind] = Math.max(0, (this.page[kind] ?? 0) + +pageButton.dataset.step!); this.key = ''; this.poll(); return; }
    const row = target.closest<HTMLElement>('[data-is04-open]')?.dataset.is04Open;
    if (row) {
      const [kind, id] = [row.slice(0, row.indexOf('/')), row.slice(row.indexOf('/') + 1)];
      // A node: the other lists show only its own resources. A second click shows all again.
      if (kind === 'nodes') { this.node = this.node === id ? '' : id; this.page = {}; }
      this.open = this.open === row && kind !== 'nodes' ? '' : row;
      this.key = '';
      this.poll();
    }
  }

  /**
   * Draws the count, the lists and the RESOURCE module from the last poll.
   *
   * Why: the face shows the Tap's state. When nothing changed since the last draw, the function draws nothing, so
   * that the modules are not drawn again without a reason.
   */
  private render(): void {
    const mode = this.host.querySelector<HTMLElement>('[data-is04-mode]')!;
    if (this.online === false) {
      mode.textContent = 'NO TAP';
      this.host.querySelectorAll<HTMLElement>('[data-is04-list]').forEach((list) => { list.innerHTML = ''; });
      return;
    }
    const reply = this.reply;
    if (!reply) return;
    const key = JSON.stringify([reply.apis, KINDS.map((kind) => [reply.kinds?.[kind]?.total, reply.kinds?.[kind]?.page, reply.kinds?.[kind]?.rows, reply.kinds?.[kind]?.groups, reply.kinds?.[kind]?.group, reply.kinds?.[kind]?.subs, reply.kinds?.[kind]?.sub]), reply.open, reply.reading, this.node]);
    if (key === this.key) return;
    this.key = key;
    const totalOf = (kind: string) => reply.kinds?.[kind]?.total ?? 0;
    const registries = (reply.apis ?? []).filter((api: any) => api.kind === 'query' && !api.error).length;
    mode.textContent = reply.reading && !totalOf('nodes') ? 'LOOKING…' : `${totalOf('nodes')} NODES · ${registries} REGISTR${registries === 1 ? 'Y' : 'IES'}`;

    const apis = (reply.apis ?? []).map((api: any) => {
      const removeHost = api.manual ? ` data-is04-rm-host="1"` : '';
      const sub = api.error ? 'no answer' : api.ver ? `${api.kind === 'query' ? 'registry' : 'node'} ${api.ver} · ${api.count}` : 'reading…';
      const row = nmosRow(`data-is04-api="${escapeMarkup(api.base)}"${removeHost}`, api.name, sub, !api.error && !!api.ver, false, `${api.base}${api.error ? `\n${api.error}` : ''}`);
      return api.manual ? row.replace('</span></span>', `</span><button type="button" class="dv-x" data-is04-rm="${escapeMarkup(api.base)}" aria-label="Forget ${escapeMarkup(api.name)}">×</button></span>`) : row;
    });
    this.host.querySelector('[data-is04-list="apis"]')!.innerHTML = nmosModule(MODEL, 'IS-04 APIS', apis, 'Listening…');

    for (const kind of KINDS) {
      const list = reply.kinds?.[kind] ?? { rows: [], total: 0, page: 0, pages: 1 };
      this.page[kind] = list.page;
      this.groups[kind] = list.groups ?? [];
      this.group[kind] = list.group ?? '';
      this.subs[kind] = list.subs ?? [];
      this.sub[kind] = list.sub ?? '';
      const rows = (list.rows ?? []).map((resource: any) => {
        const live = kind === 'nodes' ? this.node === resource.id : (kind === 'senders' || kind === 'receivers') ? resource.active === true : resource.mine;
        return nmosRow(`data-is04-open="${kind}/${escapeMarkup(resource.id)}"`, resource.label, resource.sub, live, this.open === `${kind}/${resource.id}`, `${resource.id}\n${(resource.from ?? []).join(', ')}`);
      });
      const label = `IS-04 ${kind.toUpperCase()}` + (this.node && kind !== 'nodes' ? ' ·' : '');
      this.host.querySelector(`[data-is04-list="${kind}"]`)!.innerHTML = nmosModule(MODEL, label, rows, reply.reading ? 'Reading…' : this.find ? `Nothing finds “${escapeMarkup(this.find)}”` : 'None found', { kind, page: list.page, pages: list.pages, total: list.total },
        { kind, list: this.groups[kind], group: list.group ?? null, subs: this.subs[kind], sub: list.sub ?? null });
    }

    const title = this.host.querySelector<HTMLElement>('[data-is04-title]')!;
    const fields = this.host.querySelector<HTMLElement>('[data-is04-props]')!;
    const opened = reply.open;
    if (!opened) {
      setFoot(title, 'IS-04 RESOURCE');
      fields.innerHTML = '<div class="nmos-hint">Click a node (its own in the others) or any row: every field</div>';
      return;
    }
    setFoot(title, `IS-04 ${opened.kind.replace(/s$/, '').toUpperCase()}`);
    fields.innerHTML = `<div class="nmos-head">${escapeMarkup(opened.label)}</div>${nmosFields({ ...opened.json, 'read from': (opened.from ?? []).join(', ') })}`;
  }

  /**
   * Gives the Tap API of a control in this view, for the card that opens when the pointer rests on it.
   *
   * Why: the API hover card (src/app/api-hover) shows which GET or POST each control uses.
   */
  private apiOf(element: Element): ApiTarget | null {
    if (!this.host.contains(element)) return null;
    const control = element as HTMLElement, data = control.dataset;
    const module = 'N9012 NMOS IS-04';
    const does = 'Every NMOS IS-04 node, device, source, flow, sender and receiver found (Bonjour nodes and registries)';
    if (data.is04Open) return { module, does, control: control.querySelector('.dv-name')?.textContent ?? '', value: data.is04Open, method: 'GET', path: `/api/is04?open=${data.is04Open}`, read: '/api/is04 → open' };
    if (data.kit !== undefined || data.kitOpen) return { module, does: 'The NMOS toolkit in Docker: nmos-cpp registry + nmos-js controller, AMWA testing', control: 'TOOLKIT', value: control.textContent ?? '', method: 'POST', path: '/api/nmos-toolkit', body: { do: control.dataset.act || 'launch' },
 read: '/api/nmos-toolkit' };
    return null;
  }
}
