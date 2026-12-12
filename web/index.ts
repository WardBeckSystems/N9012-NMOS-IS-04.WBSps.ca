/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * NMOS IS-04, a tab of the Discovery bay (user, 2026-12-09: "there should also be an NMOS-04 and 05 rack... each needs
 * a listing of all things found discovered"). The TAP reads (GET /api/is04, this repo's rust/store.rs):
 *
 *   IS-04       the NMOS TOOLKIT key (toolkit.ts); what was found; a Node API (http://host:port) or a registry's Query
 *               API (…/x-nmos/query) added by hand
 *   APIS        every Node API (Bonjour, this TAP's own) and registry Query API read, its version and count
 *   NODES … RECEIVERS   every resource found, 8 a module, BACK / NEXT through the rest. A node clicked shows only its
 *               own in the others (clicked again: all); any row clicked opens it whole in RESOURCE
 *   RESOURCE    the one opened: every field, where it was read from
 *   FIND        words typed on the IS-04 module find in every list (label, second line or id); each list is grouped by
 *               module (its first word: A566, MATRIX, DA…), ‹ › at its top steps ALL → each group; a group picked, a
 *               second ‹ › steps its families (the label up to its first number: A566 BUS, A566 GUEST…)
 */

import { ShownTimer } from '../../src/modules/visible-loop';
import { registerApiHover, type ApiTarget } from '../../src/app/api-hover';
import { mountToolkit } from './toolkit';

export { mountToolkit } from './toolkit';

const DAEMON = 'http://localhost:8467';
const POLL_MS = 3000;
const KINDS = ['nodes', 'devices', 'sources', 'flows', 'senders', 'receivers'] as const;
/** each module's model number top right (user, 2026-12-11: "is04 A 04 D 04N 04DEV 04S 04F 04R are the module names
 *  and identities"); the IS-04 module itself stays IS-04 */
// IS in each (user, 2026-12-12: "these need IS in the model number")
const MODEL: Record<string, string> = { apis: 'IS-04A', nodes: 'IS-04N', devices: 'IS-04DEV', sources: 'IS-04S', flows: 'IS-04F', senders: 'IS-04SND', receivers: 'IS-04R' };

export const esc = (v: unknown) =>
  String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
const KEY = '<span class="dv-sq" aria-hidden="true"></span>';

/** One M498 of rows (8), its function at the foot, BACK / NEXT when there is more than a page; `groups` (more than one)
 *  a ‹ GROUP › stepper at its top. */
export function nmosModule(tag: string, label: string, rows: string[], empty: string, pager?: { kind: string; page: number; pages: number; total: number },
  groups?: { kind: string; list: [string, number][]; group: string | null; subs?: [string, number][]; sub?: string | null }): string {
  const step = (attr: string, kind: string, list: [string, number][], on: string | null | undefined, all: string) =>
    `<div class="nmos-group"><button type="button" class="dv-btn" ${attr}="${kind}" data-step="-1" aria-label="Before">‹</button>
        <span title="${esc(list.map(([n, c]) => `${n} ${c}`).join('\n'))}">${on ? `${esc(on)} · ${list.find(([n]) => n === on)?.[1] ?? 0}` : all}</span>
        <button type="button" class="dv-btn" ${attr}="${kind}" data-step="1" aria-label="After">›</button></div>`;
  const grp = groups && (groups.list.length > 1 || groups.group)
    ? step('data-nmos-group', groups.kind, groups.list, groups.group, `ALL · ${groups.list.length} GROUPS`)
      + (groups.group && (groups.subs?.length ?? 0) > 1 ? step('data-nmos-sub', groups.kind, groups.subs!, groups.sub, `ALL ${esc(groups.group)} · ${groups.subs!.length}`) : '')
    : '';
  const nav = pager && pager.pages > 1
    ? `<div class="nmos-pager"><button type="button" class="dv-btn" data-nmos-page="${pager.kind}" data-step="-1" ${pager.page ? '' : 'disabled'} aria-label="Back">BACK</button>
        <span>${pager.page * 8 + 1}–${Math.min(pager.total, pager.page * 8 + 8)} / ${pager.total}</span>
        <button type="button" class="dv-btn" data-nmos-page="${pager.kind}" data-step="1" ${pager.page + 1 < pager.pages ? '' : 'disabled'} aria-label="Next">NEXT</button></div>`
    : '';
  return `<div class="dv-m498 nmos-mod">
    <div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>${tag}</span></div><div class="wbs-mod-does">${label}</div>${grp}
    <div class="dv-m498-body">${rows.length ? rows.join('') : `<div class="dv-empty">${empty}</div>`}</div>${nav}
    <i class="dv-screw dv-screw-bottom"></i>
  </div>`;
}

/** A row: name over its second line, lit (`live`) when it glows, open (`open`) when picked. */
export const nmosRow = (attrs: string, name: string, sub: string, live: boolean, open: boolean, title = '') =>
  `<div class="dv-row${open ? ' dv-open' : ''}${live ? ' dv-live' : ''}" ${attrs} title="${esc(title)}"><span class="dv-strip">
    <span class="dv-name">${esc(name)}</span><span class="dv-sub">${esc(sub)}</span></span>${KEY}</div>`;

/** A resource's fields on the strip card: a value short, objects and lists as JSON. */
export const nmosFields = (o: Record<string, unknown>) => Object.entries(o).map(([k, v]) => {
  const s = typeof v === 'string' ? v : JSON.stringify(v);
  return `<div class="nmos-prop"><span class="nmos-pname">${esc(k)}</span><span class="nmos-val">${esc(s === '' ? '—' : s)}</span></div>`;
}).join('');

/** A foot title written again whole (src/modules/foot-title.ts keeps a split one in data-does). */
export function setFoot(el: HTMLElement, s: string): void {
  if ((el.dataset.does ?? el.textContent) !== s) { el.classList.remove('does-split'); el.dataset.does = s; el.textContent = s; }
}

export class Is04View {
  private d: any = null;
  private online: boolean | null = null;
  private page: Record<string, number> = {};
  /** each list's group shown ('' = all) and the groups it last had */
  private group: Record<string, string> = {};
  private groups: Record<string, [string, number][]> = {};
  private sub: Record<string, string> = {};
  private subs: Record<string, [string, number][]> = {};
  private find = '';
  private findTimer = 0;
  private node = '';
  private open = '';
  private key = '';

  constructor(private el: HTMLElement) {}

  build(): this {
    this.el.innerHTML = `
      <section class="dv-m498 nmos-tools" data-rack-break="page" data-rack-group="NMOS IS-04" aria-label="NMOS IS-04">
        <div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>IS-04</span></div><div class="wbs-mod-does">DISCOVERY</div>
        <div data-nmos-kit></div>
        <div class="nmos-mode" data-is04-mode></div>
        <input class="nmos-find" type="search" spellcheck="false" placeholder="FIND" data-is04-find aria-label="Find in every list">
        <div class="dv-add">
          <textarea rows="3" spellcheck="false" data-is04-url placeholder="http://node:port or http://registry:port/x-nmos/query" aria-label="NMOS node or registry to add"></textarea>
          <div class="dv-add-row"><button type="button" class="dv-btn" data-is04-act="add">Add</button></div>
        </div>
        <i class="dv-screw dv-screw-bottom"></i>
      </section>
      <div class="dv-rack nmos-rack" data-is04-list="apis"></div>
      ${KINDS.map((k) => `<div class="dv-rack nmos-rack" data-is04-list="${k}"></div>`).join('')}
      <section class="dv-m498 nmos-detail" data-rack-units="2" style="--rack-units:2" aria-label="The resource opened">
        <div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>IS-04</span></div><div class="wbs-mod-does" data-is04-title>RESOURCE</div>
        <div class="nmos-props" data-is04-props></div>
        <i class="dv-screw dv-screw-bottom"></i>
      </section>`;
    mountToolkit(this.el.querySelector<HTMLElement>('[data-nmos-kit]')!);
    this.el.addEventListener('click', (e) => this.click(e));
    this.el.querySelector<HTMLInputElement>('[data-is04-find]')!.addEventListener('input', (e) => {
      clearTimeout(this.findTimer);
      const v = (e.target as HTMLInputElement).value.trim();
      this.findTimer = window.setTimeout(() => { this.find = v; this.page = {}; this.group = {}; this.sub = {}; this.key = ''; this.poll(); }, 250);
    });
    registerApiHover((el) => this.apiOf(el));
    const timer = new ShownTimer(POLL_MS, () => this.poll());
    this.el.querySelectorAll('.nmos-tools, .nmos-detail').forEach((m) => timer.watch(m));
    return this;
  }

  private query(): string {
    const q = new URLSearchParams();
    for (const k of KINDS) if (this.page[k]) q.set(k, String(this.page[k]));
    for (const k of KINDS) if (this.group[k]) q.set(`${k}_g`, this.group[k]);
    for (const k of KINDS) if (this.group[k] && this.sub[k]) q.set(`${k}_s`, this.sub[k]);
    if (this.find) q.set('q', this.find);
    if (this.node) q.set('node', this.node);
    if (this.open) q.set('open', this.open);
    const s = q.toString();
    return s ? `?${s}` : '';
  }

  private poll(): void {
    fetch(`${DAEMON}/api/is04${this.query()}`, { cache: 'no-store' })
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then((d) => { this.online = true; this.d = d; this.render(); })
      .catch(() => { this.online = false; this.d = null; this.render(); });
  }

  private post(body: unknown): void {
    fetch(`${DAEMON}/api/is04`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })
      .then((r) => r.json()).then((d) => { if (d?.error) alert(d.error); this.poll(); }).catch(() => this.poll());
  }

  private click(e: Event): void {
    const t = e.target as HTMLElement;
    if (t.closest('[data-is04-act="add"]')) {
      const box = this.el.querySelector<HTMLTextAreaElement>('[data-is04-url]')!;
      const v = box.value.trim();
      if (!v) return;
      const query = /\/x-nmos\/query/.test(v);
      const m = /^(https?:\/\/[^/]+)/.exec(v);
      this.post({ add: m ? m[1] : v, query });
      box.value = '';
      return;
    }
    const rm = t.closest<HTMLElement>('[data-is04-rm]')?.dataset.is04Rm;
    if (rm) { e.stopPropagation(); this.post({ remove: rm }); return; }
    const gb = t.closest<HTMLElement>('[data-nmos-group]');
    if (gb) {
      // ‹ › step ALL → each group → ALL
      const k = gb.dataset.nmosGroup!, names = ['', ...(this.groups[k] ?? []).map(([n]) => n)];
      const i = Math.max(0, names.indexOf(this.group[k] ?? ''));
      this.group[k] = names[(i + +gb.dataset.step! + names.length) % names.length];
      this.sub[k] = ''; this.page[k] = 0; this.key = ''; this.poll(); return;
    }
    const sb = t.closest<HTMLElement>('[data-nmos-sub]');
    if (sb) {
      const k = sb.dataset.nmosSub!, names = ['', ...(this.subs[k] ?? []).map(([n]) => n)];
      const i = Math.max(0, names.indexOf(this.sub[k] ?? ''));
      this.sub[k] = names[(i + +sb.dataset.step! + names.length) % names.length];
      this.page[k] = 0; this.key = ''; this.poll(); return;
    }
    const pg = t.closest<HTMLElement>('[data-nmos-page]');
    if (pg) { const k = pg.dataset.nmosPage!; this.page[k] = Math.max(0, (this.page[k] ?? 0) + +pg.dataset.step!); this.key = ''; this.poll(); return; }
    const row = t.closest<HTMLElement>('[data-is04-open]')?.dataset.is04Open;
    if (row) {
      const [kind, id] = [row.slice(0, row.indexOf('/')), row.slice(row.indexOf('/') + 1)];
      // a node: the others show only its own (again: all)
      if (kind === 'nodes') { this.node = this.node === id ? '' : id; this.page = {}; }
      this.open = this.open === row && kind !== 'nodes' ? '' : row;
      this.key = '';
      this.poll();
    }
  }

  private render(): void {
    const mode = this.el.querySelector<HTMLElement>('[data-is04-mode]')!;
    if (this.online === false) {
      mode.textContent = 'NO TAP';
      this.el.querySelectorAll<HTMLElement>('[data-is04-list]').forEach((l) => { l.innerHTML = ''; });
      return;
    }
    const d = this.d;
    if (!d) return;
    const key = JSON.stringify([d.apis, KINDS.map((k) => [d.kinds?.[k]?.total, d.kinds?.[k]?.page, d.kinds?.[k]?.rows, d.kinds?.[k]?.groups, d.kinds?.[k]?.group, d.kinds?.[k]?.subs, d.kinds?.[k]?.sub]), d.open, d.reading, this.node]);
    if (key === this.key) return;
    this.key = key;
    const n = (k: string) => d.kinds?.[k]?.total ?? 0;
    const regs = (d.apis ?? []).filter((a: any) => a.kind === 'query' && !a.error).length;
    mode.textContent = d.reading && !n('nodes') ? 'LOOKING…' : `${n('nodes')} NODES · ${regs} REGISTR${regs === 1 ? 'Y' : 'IES'}`;

    const apis = (d.apis ?? []).map((a: any) => {
      const rm = a.manual ? ` data-is04-rm-host="1"` : '';
      const sub = a.error ? 'no answer' : a.ver ? `${a.kind === 'query' ? 'registry' : 'node'} ${a.ver} · ${a.count}` : 'reading…';
      const row = nmosRow(`data-is04-api="${esc(a.base)}"${rm}`, a.name, sub, !a.error && !!a.ver, false, `${a.base}${a.error ? `\n${a.error}` : ''}`);
      return a.manual ? row.replace('</span></span>', `</span><button type="button" class="dv-x" data-is04-rm="${esc(a.base)}" aria-label="Forget ${esc(a.name)}">×</button></span>`) : row;
    });
    this.el.querySelector('[data-is04-list="apis"]')!.innerHTML = nmosModule(MODEL.apis, 'APIS', apis, 'Listening…');

    for (const k of KINDS) {
      const v = d.kinds?.[k] ?? { rows: [], total: 0, page: 0, pages: 1 };
      this.page[k] = v.page;
      this.groups[k] = v.groups ?? [];
      this.group[k] = v.group ?? '';
      this.subs[k] = v.subs ?? [];
      this.sub[k] = v.sub ?? '';
      const rows = (v.rows ?? []).map((r: any) => {
        const live = k === 'nodes' ? this.node === r.id : (k === 'senders' || k === 'receivers') ? r.active === true : r.mine;
        return nmosRow(`data-is04-open="${k}/${esc(r.id)}"`, r.label, r.sub, live, this.open === `${k}/${r.id}`, `${r.id}\n${(r.from ?? []).join(', ')}`);
      });
      const label = k.toUpperCase() + (this.node && k !== 'nodes' ? ' ·' : '');
      this.el.querySelector(`[data-is04-list="${k}"]`)!.innerHTML = nmosModule(MODEL[k], label, rows, d.reading ? 'Reading…' : this.find ? `Nothing finds “${this.find}”` : 'None found', { kind: k, page: v.page, pages: v.pages, total: v.total },
        { kind: k, list: this.groups[k], group: v.group ?? null, subs: this.subs[k], sub: v.sub ?? null });
    }

    const title = this.el.querySelector<HTMLElement>('[data-is04-title]')!;
    const props = this.el.querySelector<HTMLElement>('[data-is04-props]')!;
    const o = d.open;
    if (!o) {
      setFoot(title, 'RESOURCE');
      props.innerHTML = '<div class="nmos-hint">Click a node (its own in the others) or any row: every field</div>';
      return;
    }
    setFoot(title, `${o.kind.replace(/s$/, '').toUpperCase()} · ${o.label}`);
    props.innerHTML = `<div class="nmos-head">${esc(o.label)}</div>${nmosFields({ ...o.json, 'read from': (o.from ?? []).join(', ') })}`;
  }

  /** What a control here is on the TAP, for the card a resting pointer opens. */
  private apiOf(el: Element): ApiTarget | null {
    if (!this.el.contains(el)) return null;
    const h = el as HTMLElement, dd = h.dataset;
    const module = 'IS-04 NMOS';
    const does = 'Every NMOS IS-04 node, device, source, flow, sender and receiver found (Bonjour nodes and registries)';
    if (dd.is04Open) return { module, does, control: h.querySelector('.dv-name')?.textContent ?? '', value: dd.is04Open, method: 'GET', path: `/api/is04?open=${dd.is04Open}`, read: '/api/is04 → open' };
    if (dd.kit !== undefined || dd.kitOpen) return { module, does: 'The NMOS toolkit in Docker: nmos-cpp registry + nmos-js controller, AMWA testing', control: 'TOOLKIT', value: h.textContent ?? '', method: 'POST', path: '/api/nmos-toolkit', body: { do: (h as HTMLElement).dataset.act || 'launch' }, read: '/api/nmos-toolkit' };
    return null;
  }
}
