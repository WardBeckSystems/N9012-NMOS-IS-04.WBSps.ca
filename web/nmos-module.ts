/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The HTML parts of an NMOS list module: the module with its rows, one row, the fields of one resource, and the
 * foot title.
 *
 * Why it is a separate file: the IS-04 face and the faces of IS-05, IS-07, IS-12 and BCP-008 draw their lists with
 * the same parts. index.ts holds only the IS-04 view.
 *
 * Used by: index.ts (re-exports each item), and the other NMOS faces through the XTM shell (src/modules/nmos.ts).
 */

/** Escapes text for HTML. Why: labels, ids and fields come from the network and go into innerHTML. */
export const esc = (v: unknown) =>
  String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
/** The square key at the right end of a row. Why: each row on an M498 has the same key. */
const KEY = '<span class="dv-sq" aria-hidden="true"></span>';

/**
 * Gives the HTML of one M498 module of rows (8 rows on a page).
 *
 * The function name shows at the foot. BACK / NEXT show when there is more than one page. When `groups` has more
 * than one group, a ‹ GROUP › stepper shows at the top. When a group is picked and it has more than one family, a
 * second ‹ › stepper shows.
 *
 * Why: each NMOS list (APIS, NODES … RECEIVERS, and the lists of IS-05, IS-07 and IS-12) is one module of the same
 * shape.
 */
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

/**
 * Gives the HTML of one row: the name above its second line. The row glows when `live` is true. It shows as open
 * when `open` is true.
 *
 * Why: all NMOS lists use the same row, so that a live item glows the same in each list ("if it glows it goes").
 */
export const nmosRow = (attrs: string, name: string, sub: string, live: boolean, open: boolean, title = '') =>
  `<div class="dv-row${open ? ' dv-open' : ''}${live ? ' dv-live' : ''}" ${attrs} title="${esc(title)}"><span class="dv-strip">
    <span class="dv-name">${esc(name)}</span><span class="dv-sub">${esc(sub)}</span></span>${KEY}</div>`;

/**
 * Gives the HTML of a resource's fields on the strip card. A string shows as it is. Objects and lists show as JSON.
 *
 * Why: the RESOURCE module shows each field of the opened resource.
 */
export const nmosFields = (o: Record<string, unknown>) => Object.entries(o).map(([k, v]) => {
  const s = typeof v === 'string' ? v : JSON.stringify(v);
  return `<div class="nmos-prop"><span class="nmos-pname">${esc(k)}</span><span class="nmos-val">${esc(s === '' ? '—' : s)}</span></div>`;
}).join('');

/**
 * Writes a foot title again as one whole text.
 *
 * Why: src/modules/foot-title.ts keeps a split title in data-does. A title that changes must replace that split
 * title, else the old text stays.
 */
export function setFoot(el: HTMLElement, s: string): void {
  if ((el.dataset.does ?? el.textContent) !== s) { el.classList.remove('does-split'); el.dataset.does = s; el.textContent = s; }
}
