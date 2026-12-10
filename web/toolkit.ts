/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The NMOS TOOLKIT key (user, 2026-12-09: "i would like to be able to install and launch docker to install the NMOS
 * toolkit   I would like this to be a button an an IS-12 and IS-07 module"), on the IS-04, IS-07 and IS-12 modules.
 * The TAP does it (GET / POST /api/nmos-toolkit, NMOS-IS-04.WBSps.ca/rust/src/toolkit.rs): Sony's nmos-cpp registry
 * with the nmos-js controller, and the AMWA testing tool, in Docker.
 *
 *   INSTALL     the two images pulled (once)          LAUNCH   both started (they stay up, with the machine too)
 *   TOOLKIT     lit green while running: press again to stop it; REGISTRY (the controller) and TESTING open them
 *   DOCKER      what only the user can do (install Docker, start it, the docker group): the runtime prompt
 */

import { ShownTimer } from '../../src/modules/visible-loop';

const DAEMON = 'http://localhost:8467';
const PATH = '/api/nmos-toolkit';

const esc = (v: unknown) =>
  String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));

/** what the TAP says, shared by every key on the page (one poll each 3 s while any shows) */
let last: any = null;
let online: boolean | null = null;
/** every key on the page and its unwatch (a host re-rendered away is dropped) */
const hosts = new Map<HTMLElement, () => void>();
let timer: ShownTimer | null = null;
let fixEl: HTMLElement | null = null;
const dismissed = new Set<string>();

function poll(): void {
  fetch(`${DAEMON}${PATH}`, { cache: 'no-store' })
    .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
    .then((d) => { online = true; last = d; paint(); })
    .catch(() => { online = false; last = null; paint(); });
}

function post(what: string): void {
  fetch(`${DAEMON}${PATH}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ do: what }) })
    .then((r) => r.json())
    .then((d) => { if (d?.error) alert(`NMOS toolkit: ${d.error}`); poll(); })
    .catch(() => poll());
}

/** the key's word and look for the TAP's state */
function face(): { word: string; cls: string; title: string; act: string } {
  const d = last;
  if (!online || !d) return { word: 'TOOLKIT', cls: '', title: 'NMOS toolkit: the TAP is not running', act: '' };
  if (!d.checked) return { word: 'TOOLKIT', cls: '', title: 'Looking for Docker…', act: '' };
  if (d.docker !== 'ok') return { word: 'DOCKER', cls: 'nmos-kit-warn', title: d.fix?.title ?? 'Docker is needed', act: 'fix' };
  if (d.busy) return { word: String(d.busy).split(' ')[0].toUpperCase() + '…', cls: 'nmos-kit-busy', title: d.busy, act: '' };
  if (!d.installed) return { word: 'INSTALL', cls: '', title: 'Pull the NMOS toolkit (Sony nmos-cpp registry + nmos-js controller, AMWA testing) into Docker', act: 'install' };
  if (!d.running) return { word: 'LAUNCH', cls: '', title: 'Start the NMOS toolkit: the registry on :8010, testing on :5000', act: 'launch' };
  return { word: 'TOOLKIT', cls: 'dv-on', title: 'The NMOS toolkit runs (press to stop it)', act: 'stop' };
}

function prune(): void {
  for (const [h, off] of hosts) if (!h.isConnected) { off(); hosts.delete(h); }
}

function paint(): void {
  prune();
  const f = face(), d = last ?? {};
  for (const h of hosts.keys()) {
    const k = h.querySelector<HTMLButtonElement>('[data-kit="go"]')!;
    k.textContent = f.word;
    k.className = `dv-key nmos-kit-key ${f.cls}`;
    k.title = f.title;
    k.disabled = !f.act;
    k.dataset.act = f.act;
    k.setAttribute('aria-pressed', String(f.cls === 'dv-on'));
    h.querySelectorAll<HTMLButtonElement>('[data-kit-open]').forEach((b) => {
      const on = !!d[b.dataset.kitOpen!];
      b.hidden = !on;
      b.title = d.links?.[b.dataset.kitOpen!] ?? '';
    });
    const st = h.querySelector<HTMLElement>('[data-kit-state]')!;
    st.textContent = d.error ? String(d.error) : '';
    st.classList.toggle('dv-bad', !!d.error);
  }
  // the prompt closes by itself once Docker answers
  if (fixEl && (!d.fix || d.docker === 'ok')) closeFix();
}

const fixKey = (fix: any) => `${fix.title}|${(fix.options ?? []).map((o: any) => o.command).join('|')}`;
function closeFix(): void { fixEl?.remove(); fixEl = null; }

/** the runtime prompt (pg-fix styles): why, the commands (for now, then always), Copy */
function showFix(fix: any): void {
  const key = fixKey(fix);
  closeFix();
  const el = document.createElement('div');
  el.className = 'pg-fix-backdrop';
  el.innerHTML = `
    <div class="pg-fix" role="dialog" aria-modal="true" aria-labelledby="nmosFixTitle">
      <div class="pg-fix-kicker">NMOS toolkit · Docker</div>
      <h3 id="nmosFixTitle">${esc(fix.title)}</h3>
      <p class="pg-fix-why">${esc(fix.why)}</p>
      ${(fix.options ?? []).map((o: any, i: number) => `
        <div class="pg-fix-opt">
          <div class="pg-fix-opt-head"><b>${esc(o.label)}</b>${o.note ? `<span>${esc(o.note)}</span>` : ''}</div>
          <div class="pg-fix-cmd"><code>${esc(o.command)}</code><button type="button" data-fix-copy="${i}">Copy</button></div>
        </div>`).join('')}
      <p class="pg-fix-how">Paste it into a terminal and press Enter (it asks for your password). This closes by itself once the TAP can use Docker.</p>
      <div class="pg-fix-actions"><button type="button" data-fix-dismiss>Not now</button></div>
    </div>`;
  el.addEventListener('click', (e) => {
    const t = e.target as HTMLElement;
    const copy = t.closest<HTMLElement>('[data-fix-copy]');
    if (copy) {
      navigator.clipboard?.writeText(fix.options[Number(copy.dataset.fixCopy)]?.command ?? '').then(() => {
        copy.textContent = 'Copied';
        setTimeout(() => (copy.textContent = 'Copy'), 1500);
      });
      return;
    }
    if (t.closest('[data-fix-dismiss]') || t === el) { dismissed.add(key); closeFix(); }
  });
  document.body.appendChild(el);
  fixEl = el;
}

/** The toolkit's keys into `host` (inside a module); polled while that module shows. */
export function mountToolkit(host: HTMLElement): void {
  host.classList.add('nmos-kit');
  host.innerHTML = `<button type="button" class="dv-key nmos-kit-key" data-kit="go" disabled>TOOLKIT</button>
    <div class="nmos-kit-links">
      <button type="button" class="dv-key" data-kit-open="registry" hidden>REGISTRY</button>
      <button type="button" class="dv-key" data-kit-open="testing" hidden>TESTING</button>
    </div>
    <div class="nmos-kit-state" data-kit-state></div>`;
  host.addEventListener('click', (e) => {
    const t = e.target as HTMLElement;
    const open = t.closest<HTMLElement>('[data-kit-open]')?.dataset.kitOpen;
    if (open && last?.links?.[open]) { window.open(last.links[open], '_blank', 'noopener'); return; }
    const k = t.closest<HTMLButtonElement>('[data-kit="go"]');
    if (!k) return;
    const act = k.dataset.act;
    if (act === 'fix' && last?.fix) { showFix(last.fix); return; }
    if (act === 'stop' && !confirm('Stop the NMOS toolkit (registry, controller and testing)?')) return;
    if (act) { post(act); }
  });
  prune();
  if (!timer) timer = new ShownTimer(3000, poll);
  hosts.set(host, timer.watch(host.closest('.dv-m498') ?? host));
  paint();
}
