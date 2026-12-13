/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The NMOS TOOLKIT key on the IS-04, IS-07 and IS-12 modules.
 *
 * Why: the user asked for it (user, 2026-12-09: "i would like to be able to install and launch docker to install the
 * NMOS toolkit   I would like this to be a button an an IS-12 and IS-07 module"). The Tap does the work
 * (GET / POST /api/nmos-toolkit, NMOS-IS-04.WBSps.ca/rust/src/toolkit.rs). The toolkit is Sony's nmos-cpp registry
 * with the nmos-js controller, and the AMWA testing tool, in Docker. It is a separate file because three faces show
 * the same key.
 *
 * The key shows one of these words:
 * - INSTALL: pulls the two images (one time).
 * - LAUNCH: starts the two containers. They stay up, also after the machine starts again.
 * - TOOLKIT: green while the toolkit runs. Press it again to stop the toolkit. REGISTRY (the controller) and TESTING
 *   open their pages.
 * - DOCKER: a step that only the user can do (install Docker, start it, join the docker group). The key opens the
 *   runtime prompt.
 *
 * Used by: index.ts, and the IS-07 and IS-12 faces through the XTM shell (src/modules/nmos.ts).
 */

import { ShownTimer } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

/** The Tap's address. Why: the toolkit's state and actions are on the local Tap. */
const DAEMON = tapBase();
/** The API path of the toolkit. Why: GET gives its state; POST {do} starts an action. */
const PATH = '/api/nmos-toolkit';

/** Escapes text for HTML. Why: the prompt shows the Tap's text in innerHTML. */
const esc = (v: unknown) =>
  String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));

/** The Tap's last reply. Why: all keys on the page share it; one poll each 3 s runs while one of them shows. */
let last: any = null;
/** True when the Tap answered the last poll, false when not, null before the first poll. */
let online: boolean | null = null;
/** Each key on the page and its unwatch function. Why: prune() drops a key when a new draw removed its host. */
const hosts = new Map<HTMLElement, () => void>();
/** The one poll timer of all keys. Why: it runs only while one key shows. */
let timer: ShownTimer | null = null;
/** The open runtime prompt, or null. Why: only one prompt opens at a time. */
let fixEl: HTMLElement | null = null;
/** The prompts that the user closed with "Not now". Why: such a prompt does not open again by itself. */
const dismissed = new Set<string>();

/** Reads GET /api/nmos-toolkit and paints each key. Why: the key shows the toolkit's state. */
function poll(): void {
  fetch(`${DAEMON}${PATH}`, { cache: 'no-store' })
    .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
    .then((d) => { online = true; last = d; paint(); })
    .catch(() => { online = false; last = null; paint(); });
}

/** Sends POST /api/nmos-toolkit {do}, shows an error, then polls. Why: the key installs, launches and stops the toolkit. */
function post(what: string): void {
  fetch(`${DAEMON}${PATH}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ do: what }) })
    .then((r) => r.json())
    .then((d) => { if (d?.error) alert(`NMOS toolkit: ${d.error}`); poll(); })
    .catch(() => poll());
}

/** Gives the key's word, class, title and action for the Tap's state. Why: one key shows each step of the toolkit. */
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

/** Drops each key whose host is no longer in the page. Why: a new draw of a module removes its old key. */
function prune(): void {
  for (const [h, off] of hosts) if (!h.isConnected) { off(); hosts.delete(h); }
}

/** Paints each key, its links and its state line from the last reply. Why: all keys on the page show the same state. */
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
  // The prompt closes by itself when Docker answers.
  if (fixEl && (!d.fix || d.docker === 'ok')) closeFix();
}

/** Gives a key for a prompt (its title and commands). Why: "Not now" must recognise the same prompt again. */
const fixKey = (fix: any) => `${fix.title}|${(fix.options ?? []).map((o: any) => o.command).join('|')}`;
/** Closes the runtime prompt. Why: Docker answers, or the user closes it. */
function closeFix(): void { fixEl?.remove(); fixEl = null; }

/**
 * Opens the runtime prompt (pg-fix styles): the reason, the commands (for now, then for always) and Copy.
 *
 * Why: only the user can install or start Docker, with sudo. The prompt gives the commands ("UI runtime prompts").
 */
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

/**
 * Puts the toolkit's keys into `host` (inside a module) and polls while that module shows.
 *
 * Why: the IS-04, IS-07 and IS-12 modules each call it to show the NMOS TOOLKIT key.
 */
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
