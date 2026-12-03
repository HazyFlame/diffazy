/* =============================================================================
 * diffazy - frontend
 * - Uu tien goi backend Rust (Tauri). Neu mo file HTML truc tiep trong browser
 *   thi dung engine JS du phong (cung thuat toan) de UI van hoat dong.
 * - Boc trong IIFE + guard de neu script bi nap 2 lan cung khong loi.
 * ========================================================================== */

(function () {
if (window.__diffAppLoaded) return;
window.__diffAppLoaded = true;

const BUILD_STAMP = 'v0.1.0';

const $ = (id) => document.getElementById(id);

const el = {
  inputLeft: $('inputLeft'),
  inputRight: $('inputRight'),
  fmtLeft: $('fmtLeft'),
  fmtRight: $('fmtRight'),
  countLeft: $('countLeft'),
  countRight: $('countRight'),
  noteLeft: $('noteLeft'),
  noteRight: $('noteRight'),
  normLeft: $('normLeft'),
  normRight: $('normRight'),
  optSortKeys: $('optSortKeys'),
  optSortArrays: $('optSortArrays'),
  optIgnoreCase: $('optIgnoreCase'),
  optIgnoreWs: $('optIgnoreWs'),
  optArrayKey: $('optArrayKey'),
  optFormat: $('optFormat'),
  optOnlyDiff: $('optOnlyDiff'),
  btnCompare: $('btnCompare'),
  btnSample: $('btnSample'),
  btnSwap: $('btnSwap'),
  btnClear: $('btnClear'),
  stats: $('stats'),
  emptyState: $('emptyState'),
  diffTable: $('diffTable'),
  diffScroll: $('diffScroll'),
  statusText: $('statusText'),
  engineTag: $('engineTag'),
  timing: $('timing'),
  viewMode: $('viewMode'),
};

const state = {
  result: null,
  view: 'split',
  onlyDiff: false,
  sampleIndex: 0,
  busy: false,
};

const isTauri = !!(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke);

/* =============================================================================
 * 1. ENGINE - goi Rust hoac fallback JS
 * ========================================================================== */

async function runCompare(req) {
  if (isTauri) {
    return await window.__TAURI__.core.invoke('compare', {
      left: req.left,
      right: req.right,
      options: req.options,
    });
  }
  return jsCompare(req);
}

/* =============================================================================
 * 2. FALLBACK JS ENGINE (giu nguyen hanh vi cua backend Rust)
 * ========================================================================== */

const AUTO_KEYS = ['id', '_id', 'key', 'code', 'name', 'uuid', 'sku', 'slug', 'username'];

function collapseWs(s) {
  return s.replace(/[ \t]+/g, ' ').trim();
}

function naturalCmp(a, b) {
  const x = parseFloat(a);
  const y = parseFloat(b);
  const isNum = (v, src) => !Number.isNaN(v) && /^-?\d+(\.\d+)?$/.test(String(src).trim());
  if (isNum(x, a) && isNum(y, b)) return x - y;
  return a < b ? -1 : a > b ? 1 : 0;
}

function scalarStr(v) {
  if (v === null) return '';
  if (typeof v === 'string') return v;
  if (typeof v === 'number' || typeof v === 'boolean') return String(v);
  return JSON.stringify(v);
}

function pickKey(arr, hint) {
  const h = (hint || '').trim();
  if (h) {
    const ok = arr.every((o) => Object.keys(o).some((k) => k.toLowerCase() === h.toLowerCase()));
    if (ok) {
      // tra ve ten key thuc te trong object
      const first = arr[0];
      return Object.keys(first).find((k) => k.toLowerCase() === h.toLowerCase());
    }
  }
  for (const cand of AUTO_KEYS) {
    if (arr.every((o) => Object.prototype.hasOwnProperty.call(o, cand))) return cand;
  }
  return null;
}

function sortArray(arr, opts) {
  if (arr.length < 2) return arr;
  const allObj = arr.every((v) => v && typeof v === 'object' && !Array.isArray(v));
  if (allObj) {
    const key = pickKey(arr, opts.arrayKey);
    if (!key) return arr.slice().sort((a, b) => {
      const sa = JSON.stringify(a), sb = JSON.stringify(b);
      return sa < sb ? -1 : sa > sb ? 1 : 0;
    });
    return arr.slice().sort((a, b) => naturalCmp(scalarStr(a[key]), scalarStr(b[key])));
  }
  if (arr.every((v) => v === null || typeof v !== 'object')) {
    return arr.slice().sort((a, b) => naturalCmp(scalarStr(a), scalarStr(b)));
  }
  return arr.slice().sort((a, b) => {
    const sa = JSON.stringify(a), sb = JSON.stringify(b);
    return sa < sb ? -1 : sa > sb ? 1 : 0;
  });
}

function canonValue(v, opts) {
  if (Array.isArray(v)) {
    let arr = v.map((x) => canonValue(x, opts));
    if (opts.sortArrays) arr = sortArray(arr, opts);
    return arr;
  }
  if (v && typeof v === 'object') {
    const keys = Object.keys(v);
    if (opts.sortKeys) keys.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    const out = {};
    for (const k of keys) out[k] = canonValue(v[k], opts);
    return out;
  }
  return v;
}

function postProcess(text, opts, structured) {
  return text.split('\n').map((line) => {
    let l = opts.ignoreWs && !structured ? collapseWs(line) : line.replace(/[ \t]+$/, '');
    if (opts.ignoreCase) l = l.toLowerCase();
    return l;
  }).join('\n');
}

function tryXmlDoc(text) {
  try {
    const doc = new DOMParser().parseFromString(text, 'application/xml');
    if (!doc || !doc.documentElement) return null;
    if (doc.getElementsByTagName('parsererror').length > 0) return null;
    if (doc.documentElement.nodeName === 'parsererror') return null;
    return doc;
  } catch (e) {
    return null;
  }
}

function xmlNode(node) {
  const attrs = [];
  if (node.attributes) for (const a of node.attributes) attrs.push([a.name, a.value]);
  const children = [];
  for (const c of node.children) children.push(xmlNode(c));
  let text = '';
  for (const n of node.childNodes) {
    if (n.nodeType === 3 || n.nodeType === 4) text += n.nodeValue;
  }
  return { name: node.localName || node.nodeName, attrs, children, text: text.trim() };
}

function xmlSignature(n) {
  const attrs = n.attrs.slice().sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
  let s = '<' + n.name;
  for (const [k, v] of attrs) s += ` ${k}="${v}"`;
  s += '>' + n.text;
  for (const c of n.children) s += xmlSignature(c);
  return s + '</>';
}

function sortXml(node, opts) {
  for (const c of node.children) sortXml(c, opts);
  if (!opts.sortArrays || node.children.length < 2) return;
  const key = (opts.arrayKey || '').trim() || 'id';
  const getKey = (n) => {
    const hit = n.attrs.find(([k]) => k.toLowerCase() === key.toLowerCase());
    return hit ? hit[1] : '';
  };
  node.children.sort((a, b) => {
    if (a.name !== b.name) return a.name < b.name ? -1 : 1;
    const c = naturalCmp(getKey(a), getKey(b));
    if (c !== 0) return c;
    const sa = xmlSignature(a), sb = xmlSignature(b);
    return sa < sb ? -1 : sa > sb ? 1 : 0;
  });
}

const escText = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const escAttr = (s) => escText(s).replace(/"/g, '&quot;');

function renderXml(node, indent, opts, out) {
  const pad = '  '.repeat(indent);
  let attrs = node.attrs.slice();
  if (opts.sortKeys) attrs.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
  const attrStr = attrs.map(([k, v]) => ` ${k}="${escAttr(v)}"`).join('');
  if (node.children.length === 0) {
    out.push(node.text === ''
      ? `${pad}<${node.name}${attrStr} />`
      : `${pad}<${node.name}${attrStr}>${escText(node.text)}</${node.name}>`);
    return;
  }
  out.push(`${pad}<${node.name}${attrStr}>`);
  if (node.text !== '') out.push(`${pad}  ${escText(node.text)}`);
  for (const c of node.children) renderXml(c, indent + 1, opts, out);
  out.push(`${pad}</${node.name}>`);
}

function canonicalize(input, opts, forced) {
  const trimmed = input.trim();
  if (!trimmed) return { format: forced || 'text', text: '', note: null };

  let fmt = forced;
  if (!fmt) {
    if (trimmed.startsWith('<') && tryXmlDoc(trimmed)) fmt = 'xml';
    else {
      try { JSON.parse(trimmed); fmt = 'json'; }
      catch (e) { fmt = tryXmlDoc(trimmed) ? 'xml' : 'text'; }
    }
  }

  if (fmt === 'json') {
    try {
      const v = canonValue(JSON.parse(trimmed), opts);
      return { format: 'json', text: postProcess(JSON.stringify(v, null, 2), opts, true), note: null };
    } catch (e) {
      return { format: 'text', text: postProcess(input, opts, false), note: 'JSON không hợp lệ, đã so sánh như text thường' };
    }
  }
  if (fmt === 'xml') {
    const doc = tryXmlDoc(trimmed);
    if (!doc) {
      return { format: 'text', text: postProcess(input, opts, false), note: 'XML không hợp lệ, đã so sánh như text thường' };
    }
    const root = xmlNode(doc.documentElement);
    sortXml(root, opts);
    const out = [];
    renderXml(root, 0, opts, out);
    return { format: 'xml', text: postProcess(out.join('\n'), opts, true), note: null };
  }
  return { format: 'text', text: postProcess(input, opts, false), note: null };
}

/* --- Myers diff --------------------------------------------------------- */

function myers(a, b) {
  const n = a.length, m = b.length;
  if (n === 0) return b.map((_, j) => ({ t: 'ins', j }));
  if (m === 0) return a.map((_, i) => ({ t: 'del', i }));

  let pre = 0;
  while (pre < n && pre < m && a[pre] === b[pre]) pre++;
  let suf = 0;
  while (suf < n - pre && suf < m - pre && a[n - 1 - suf] === b[m - 1 - suf]) suf++;

  const ops = [];
  for (let i = 0; i < pre; i++) ops.push({ t: 'eq', i, j: i });
  const mid = myersCore(a.slice(pre, n - suf), b.slice(pre, m - suf));
  for (const op of mid) {
    if (op.t === 'eq') ops.push({ t: 'eq', i: op.i + pre, j: op.j + pre });
    else if (op.t === 'del') ops.push({ t: 'del', i: op.i + pre });
    else ops.push({ t: 'ins', j: op.j + pre });
  }
  for (let k = 0; k < suf; k++) ops.push({ t: 'eq', i: n - suf + k, j: m - suf + k });
  return ops;
}

function myersCore(a, b) {
  const n = a.length, m = b.length;
  if (n === 0) return b.map((_, j) => ({ t: 'ins', j }));
  if (m === 0) return a.map((_, i) => ({ t: 'del', i }));

  const max = n + m;
  if (max > 12000) {
    const ops = [];
    for (let i = 0; i < n; i++) ops.push({ t: 'del', i });
    for (let j = 0; j < m; j++) ops.push({ t: 'ins', j });
    return ops;
  }

  const off = max;
  const v = new Int32Array(2 * max + 2);
  const trace = [];
  let found = false;

  for (let d = 0; d <= max; d++) {
    trace.push(v.slice());
    for (let k = -d; k <= d; k += 2) {
      const idx = off + k;
      let x;
      if (k === -d || (k !== d && v[idx - 1] < v[idx + 1])) x = v[idx + 1];
      else x = v[idx - 1] + 1;
      let y = x - k;
      while (x < n && y < m && a[x] === b[y]) { x++; y++; }
      v[idx] = x;
      if (x >= n && y >= m) { found = true; break; }
    }
    if (found) break;
  }

  const rev = [];
  let x = n, y = m;
  let d = trace.length - 1;
  while (d >= 0) {
    const vprev = trace[d];
    const k = x - y;
    const idx = off + k;
    if (d === 0) {
      while (x > 0 && y > 0) { x--; y--; rev.push({ t: 'eq', i: x, j: y }); }
      break;
    }
    const prevK = (k === -d || (k !== d && vprev[idx - 1] < vprev[idx + 1])) ? k + 1 : k - 1;
    const prevX = vprev[off + prevK];
    const prevY = prevX - prevK;
    while (x > prevX && y > prevY) { x--; y--; rev.push({ t: 'eq', i: x, j: y }); }
    if (x === prevX) { y--; rev.push({ t: 'ins', j: y }); }
    else { x--; rev.push({ t: 'del', i: x }); }
    d--;
  }
  rev.reverse();
  return rev;
}

function tokenize(s) {
  const out = [];
  let cur = '', cls = 0;
  for (const ch of s) {
    const c = /[A-Za-z0-9_]/.test(ch) ? 1 : (ch === ' ' || ch === '\t') ? 2 : 3;
    if (c === cls) cur += ch;
    else {
      if (cur) out.push(cur);
      cur = ch; cls = c;
    }
  }
  if (cur) out.push(cur);
  return out;
}

function pushSeg(list, text, k) {
  if (!text) return;
  const last = list[list.length - 1];
  if (last && last.k === k) { last.t += text; return; }
  list.push({ t: text, k });
}

function diffWords(a, b) {
  if (a === b) return [[{ t: a, k: 0 }], [{ t: b, k: 0 }]];
  if (a.length > 4000 || b.length > 4000) return [[{ t: a, k: 1 }], [{ t: b, k: 1 }]];
  const ta = tokenize(a), tb = tokenize(b);
  const left = [], right = [];
  for (const op of myers(ta, tb)) {
    if (op.t === 'eq') { pushSeg(left, ta[op.i], 0); pushSeg(right, tb[op.j], 0); }
    else if (op.t === 'del') pushSeg(left, ta[op.i], 1);
    else pushSeg(right, tb[op.j], 1);
  }
  if (!left.length) left.push({ t: '', k: 0 });
  if (!right.length) right.push({ t: '', k: 0 });
  return [left, right];
}

function buildRows(a, b) {
  const ops = myers(a, b);
  const rows = [];
  let i = 0;
  while (i < ops.length) {
    if (ops[i].t === 'eq') {
      rows.push({
        kind: 'equal', lno: ops[i].i + 1, rno: ops[i].j + 1,
        l: [{ t: a[ops[i].i], k: 0 }], r: [{ t: b[ops[i].j], k: 0 }],
      });
      i++;
      continue;
    }
    const dels = [], inss = [];
    while (i < ops.length && ops[i].t !== 'eq') {
      if (ops[i].t === 'del') dels.push(ops[i].i);
      else inss.push(ops[i].j);
      i++;
    }
    const paired = Math.min(dels.length, inss.length);
    for (let p = 0; p < paired; p++) {
      const [l, r] = diffWords(a[dels[p]], b[inss[p]]);
      rows.push({ kind: 'mod', lno: dels[p] + 1, rno: inss[p] + 1, l, r });
    }
    for (let p = paired; p < dels.length; p++) {
      rows.push({ kind: 'del', lno: dels[p] + 1, rno: null, l: [{ t: a[dels[p]], k: 1 }], r: [] });
    }
    for (let p = paired; p < inss.length; p++) {
      rows.push({ kind: 'add', lno: null, rno: inss[p] + 1, l: [], r: [{ t: b[inss[p]], k: 1 }] });
    }
  }
  return rows;
}

function jsCompare(req) {
  const opts = req.options;
  const forced = ['json', 'xml', 'text'].includes(opts.formatMode) ? opts.formatMode : null;
  const cl = canonicalize(req.left, opts, forced);
  const cr = canonicalize(req.right, opts, forced);
  const la = cl.text ? cl.text.split('\n') : [];
  const lb = cr.text ? cr.text.split('\n') : [];
  const rows = buildRows(la, lb);

  const stats = { added: 0, removed: 0, modified: 0, equal: 0, rows: rows.length, leftLines: la.length, rightLines: lb.length, identical: false };
  for (const r of rows) {
    if (r.kind === 'add') stats.added++;
    else if (r.kind === 'del') stats.removed++;
    else if (r.kind === 'mod') stats.modified++;
    else stats.equal++;
  }
  stats.identical = stats.added === 0 && stats.removed === 0 && stats.modified === 0;

  return {
    left: { format: cl.format, lineCount: la.length, note: cl.note, normalized: cl.text },
    right: { format: cr.format, lineCount: lb.length, note: cr.note, normalized: cr.text },
    rows, stats,
  };
}

/* =============================================================================
 * 3. RENDER
 * ========================================================================== */

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

function segsHtml(segs, kind) {
  if (!segs || !segs.length) return '';
  const cls = kind === 'del' ? 'seg-del' : kind === 'add' ? 'seg-add' : 'seg-mod';
  return segs.map((s) => {
    const t = esc(s.t) || '&nbsp;';
    return s.k ? `<span class="seg ${cls}">${t}</span>` : t;
  }).join('');
}

function visibleRows(rows) {
  if (!state.onlyDiff) return rows;
  const keep = new Set();
  rows.forEach((r, i) => {
    if (r.kind !== 'equal') { keep.add(i - 1); keep.add(i); keep.add(i + 1); }
  });
  const out = [];
  rows.forEach((r, i) => {
    if (keep.has(i)) { out.push(r); return; }
    const last = out[out.length - 1];
    if (last && last.kind === 'gap') last.count++;
    else out.push({ kind: 'gap', count: 1 });
  });
  return out;
}

function renderDiff() {
  const res = state.result;
  const table = el.diffTable;

  if (!res || !res.rows.length) {
    table.hidden = true;
    el.emptyState.hidden = false;
    return;
  }
  el.emptyState.hidden = true;
  table.hidden = false;

  const rows = visibleRows(res.rows);
  const unified = state.view === 'unified';

  table.className = unified ? 'diff unified' : 'diff';
  table.innerHTML = unified
    ? '<colgroup><col class="col-ln" /><col class="col-code" /></colgroup><tbody></tbody>'
    : '<colgroup><col class="col-ln" /><col class="col-code" /><col class="col-ln" /><col class="col-code" /></colgroup><tbody></tbody>';

  const html = [];
  for (const r of rows) {
    if (r.kind === 'gap') {
      html.push(`<tr class="gap-row"><td colspan="${unified ? 2 : 4}">⋯ ${r.count} dòng giống nhau</td></tr>`);
      continue;
    }
    if (unified) {
      if (r.kind === 'equal') {
        html.push(`<tr class="row-equal"><td class="ln">${r.lno}</td><td class="code"><span class="marker"> </span>${segsHtml(r.l, 'equal')}</td></tr>`);
      } else if (r.kind === 'del') {
        html.push(`<tr class="row-del"><td class="ln">${r.lno}</td><td class="code"><span class="marker">−</span>${segsHtml(r.l, 'del')}</td></tr>`);
      } else if (r.kind === 'add') {
        html.push(`<tr class="row-add"><td class="ln">${r.rno}</td><td class="code"><span class="marker">+</span>${segsHtml(r.r, 'add')}</td></tr>`);
      } else {
        html.push(`<tr class="row-mod-l"><td class="ln">${r.lno}</td><td class="code"><span class="marker">−</span>${segsHtml(r.l, 'del')}</td></tr>`);
        html.push(`<tr class="row-mod-r"><td class="ln">${r.rno}</td><td class="code"><span class="marker">+</span>${segsHtml(r.r, 'add')}</td></tr>`);
      }
      continue;
    }
    const leftEmpty = !r.l || !r.l.length;
    const rightEmpty = !r.r || !r.r.length;
    html.push(
      `<tr class="row-${r.kind}">` +
      `<td class="ln ln-l">${r.lno == null ? '' : r.lno}</td>` +
      `<td class="code code-l${leftEmpty ? ' empty-cell' : ''}">${segsHtml(r.l, r.kind === 'del' ? 'del' : 'mod')}</td>` +
      `<td class="ln ln-r">${r.rno == null ? '' : r.rno}</td>` +
      `<td class="code code-r${rightEmpty ? ' empty-cell' : ''}">${segsHtml(r.r, r.kind === 'add' ? 'add' : 'mod')}</td>` +
      '</tr>'
    );
  }
  table.tBodies[0].innerHTML = html.join('');
}

function renderStats() {
  const res = state.result;
  if (!res) { el.stats.innerHTML = '<span class="muted">Chưa có kết quả</span>'; return; }
  const s = res.stats;
  const parts = [];
  if (s.identical) parts.push('<span class="chip ok">✓ Giống nhau 100%</span>');
  if (s.added) parts.push(`<span class="chip add">+${s.added} thêm</span>`);
  if (s.removed) parts.push(`<span class="chip del">−${s.removed} xoá</span>`);
  if (s.modified) parts.push(`<span class="chip mod">~${s.modified} sửa</span>`);
  parts.push(`<span class="chip eq">=${s.equal} giống</span>`);
  parts.push(`<span class="muted">A ${s.leftLines} dòng · B ${s.rightLines} dòng</span>`);
  el.stats.innerHTML = parts.join('');
}

function setBadge(node, format) {
  node.textContent = format || '—';
  node.className = 'badge ' + (format || '');
}

function renderSides() {
  const res = state.result;
  if (!res) return;
  setBadge(el.fmtLeft, res.left.format);
  setBadge(el.fmtRight, res.right.format);
  el.countLeft.textContent = `${res.left.lineCount} dòng`;
  el.countRight.textContent = `${res.right.lineCount} dòng`;

  const showNote = (node, note) => {
    if (note) { node.textContent = '⚠ ' + note; node.classList.remove('hidden'); }
    else { node.textContent = ''; node.classList.add('hidden'); }
  };
  showNote(el.noteLeft, res.left.note);
  showNote(el.noteRight, res.right.note);

  el.normLeft.textContent = res.left.normalized || '(trống)';
  el.normRight.textContent = res.right.normalized || '(trống)';
}

/* =============================================================================
 * 4. ACTIONS
 * ========================================================================== */

function collectOptions() {
  return {
    formatMode: el.optFormat.value,
    sortKeys: el.optSortKeys.checked,
    sortArrays: el.optSortArrays.checked,
    arrayKey: el.optArrayKey.value,
    ignoreCase: el.optIgnoreCase.checked,
    ignoreWhitespace: el.optIgnoreWs.checked,
  };
}

async function compare() {
  const left = el.inputLeft.value;
  const right = el.inputRight.value;

  if (!left.trim() && !right.trim()) {
    state.result = null;
    el.diffTable.hidden = true;
    el.emptyState.hidden = false;
    el.stats.innerHTML = '<span class="muted">Chưa có kết quả</span>';
    el.statusText.textContent = 'Hãy nhập dữ liệu vào ít nhất một ô';
    return;
  }

  const t0 = performance.now();
  try {
    const res = await runCompare({ left, right, options: collectOptions() });
    const ms = Math.round(performance.now() - t0);
    state.result = res;
    renderSides();
    renderStats();
    renderDiff();
    el.timing.textContent = `${ms} ms`;
    const s = res.stats;
    el.statusText.textContent = s.identical
      ? 'Hai bên giống nhau sau khi chuẩn hoá'
      : `${s.added} thêm · ${s.removed} xoá · ${s.modified} sửa trên ${s.rows} dòng hiển thị`;
  } catch (err) {
    console.error(err);
    el.statusText.textContent = 'Lỗi: ' + (err && err.message ? err.message : String(err));
  }
}

let debounceTimer = null;
function scheduleCompare(delay = 420) {
  clearTimeout(debounceTimer);
  debounceTimer = setTimeout(() => {
    if (el.inputLeft.value.trim() || el.inputRight.value.trim()) compare();
    else {
      state.result = null;
      el.diffTable.hidden = true;
      el.emptyState.hidden = false;
      el.stats.innerHTML = '<span class="muted">Chưa có kết quả</span>';
      el.statusText.textContent = 'Sẵn sàng';
    }
  }, delay);
}

function liveDetect() {
  const guess = (text) => {
    const t = text.trim();
    if (!t) return null;
    if (t.startsWith('<')) return 'xml';
    if (/^[\[{]/.test(t)) return 'json';
    return 'text';
  };
  setBadge(el.fmtLeft, guess(el.inputLeft.value));
  setBadge(el.fmtRight, guess(el.inputRight.value));
  el.countLeft.textContent = `${el.inputLeft.value ? el.inputLeft.value.split('\n').length : 0} dòng`;
  el.countRight.textContent = `${el.inputRight.value ? el.inputRight.value.split('\n').length : 0} dòng`;
}

/* =============================================================================
 * 5. SAMPLES
 * ========================================================================== */

const SAMPLES = [
  {
    name: 'JSON - đơn hàng',
    left: `{
  "orderId": "SO-2024-1187",
  "customer": { "name": "Nguyễn Văn An", "email": "an@example.com", "tier": "gold" },
  "items": [
    { "id": "SKU-03", "name": "Bàn phím cơ", "qty": 1, "price": 1250000 },
    { "id": "SKU-01", "name": "Chuột không dây", "qty": 2, "price": 450000 },
    { "id": "SKU-02", "name": "Màn hình 27 inch", "qty": 1, "price": 4200000 }
  ],
  "total": 6350000,
  "status": "pending"
}`,
    right: `{
  "status": "paid",
  "total": 7450000,
  "orderId": "SO-2024-1187",
  "customer": { "email": "an@example.com", "name": "Nguyễn Văn An", "tier": "gold" },
  "items": [
    { "id": "SKU-01", "name": "Chuột không dây", "qty": 3, "price": 450000 },
    { "id": "SKU-02", "name": "Màn hình 27 inch", "qty": 1, "price": 4200000 },
    { "id": "SKU-04", "name": "Đế tản nhiệt", "qty": 1, "price": 350000 },
    { "id": "SKU-03", "name": "Bàn phím cơ", "qty": 1, "price": 1250000 }
  ]
}`,
  },
  {
    name: 'XML - danh mục',
    left: `<catalog>
  <product id="p2">
    <name>Màn hình 27 inch</name>
    <price currency="VND">4200000</price>
    <stock>12</stock>
  </product>
  <product id="p1">
    <name>Chuột không dây</name>
    <price currency="VND">450000</price>
    <stock>40</stock>
  </product>
</catalog>`,
    right: `<catalog>
  <product id="p1">
    <name>Chuột không dây</name>
    <price currency="VND">490000</price>
    <stock>40</stock>
  </product>
  <product id="p2">
    <name>Màn hình 27 inch</name>
    <price currency="VND">4200000</price>
    <stock>8</stock>
  </product>
  <product id="p3">
    <name>Đế tản nhiệt</name>
    <price currency="VND">350000</price>
    <stock>25</stock>
  </product>
</catalog>`,
  },
  {
    name: 'Text - cấu hình',
    left: `server.host = 10.0.0.12
server.port = 8080
db.pool = 20
cache.ttl = 300
feature.newCheckout = false`,
    right: `server.host = 10.0.0.12
server.port = 9090
db.pool = 20
cache.ttl = 600
feature.newCheckout = true
feature.darkMode = true`,
  },
];

function loadSample() {
  const s = SAMPLES[state.sampleIndex % SAMPLES.length];
  state.sampleIndex++;
  el.inputLeft.value = s.left;
  el.inputRight.value = s.right;
  liveDetect();
  compare();
  el.statusText.textContent = `Đã nạp mẫu: ${s.name}`;
}

/* =============================================================================
 * 6. EVENTS
 * ========================================================================== */

el.btnCompare.addEventListener('click', () => compare());

el.btnSample.addEventListener('click', loadSample);

el.btnSwap.addEventListener('click', () => {
  const a = el.inputLeft.value;
  el.inputLeft.value = el.inputRight.value;
  el.inputRight.value = a;
  liveDetect();
  compare();
});

el.btnClear.addEventListener('click', () => {
  el.inputLeft.value = '';
  el.inputRight.value = '';
  state.result = null;
  el.diffTable.hidden = true;
  el.emptyState.hidden = true;
  el.stats.innerHTML = '<span class="muted">Chưa có kết quả</span>';
  setBadge(el.fmtLeft, null);
  setBadge(el.fmtRight, null);
  el.countLeft.textContent = '0 dòng';
  el.countRight.textContent = '0 dòng';
  el.noteLeft.classList.add('hidden');
  el.noteRight.classList.add('hidden');
  el.normLeft.classList.add('hidden');
  el.normRight.classList.add('hidden');
  el.statusText.textContent = 'Sẵn sàng';
  el.timing.textContent = '—';
  el.emptyState.hidden = false;
  el.inputLeft.focus();
});

for (const id of ['inputLeft', 'inputRight']) {
  el[id].addEventListener('input', () => {
    liveDetect();
    scheduleCompare();
  });
  el[id].addEventListener('paste', () => setTimeout(() => { liveDetect(); scheduleCompare(120); }, 0));
}

el.optArrayKey.addEventListener('input', () => scheduleCompare(500));
el.optFormat.addEventListener('change', () => compare());
for (const id of ['optSortKeys', 'optSortArrays', 'optIgnoreCase', 'optIgnoreWs']) {
  el[id].addEventListener('change', () => compare());
}

el.optOnlyDiff.addEventListener('change', () => {
  state.onlyDiff = el.optOnlyDiff.checked;
  renderDiff();
});

el.viewMode.addEventListener('click', (e) => {
  const btn = e.target.closest('button[data-view]');
  if (!btn) return;
  state.view = btn.dataset.view;
  [...el.viewMode.querySelectorAll('button')].forEach((b) => b.classList.toggle('active', b === btn));
  renderDiff();
});

document.querySelectorAll('[data-norm]').forEach((btn) => {
  btn.addEventListener('click', () => {
    const side = btn.dataset.norm;
    const pre = side === 'left' ? el.normLeft : el.normRight;
    pre.classList.toggle('hidden');
    btn.textContent = pre.classList.contains('hidden') ? 'Xem chuẩn hoá' : 'Ẩn chuẩn hoá';
  });
});

document.addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
    e.preventDefault();
    compare();
  }
  if (e.key === 'Tab' && (document.activeElement === el.inputLeft || document.activeElement === el.inputRight)) {
    e.preventDefault();
    const t = document.activeElement;
    const s = t.selectionStart;
    t.value = t.value.slice(0, s) + '  ' + t.value.slice(t.selectionEnd);
    t.selectionStart = t.selectionEnd = s + 2;
  }
});

/* =============================================================================
 * 7. BOOT
 * ========================================================================== */

el.engineTag.textContent = (isTauri ? 'engine: rust (tauri)' : 'engine: js (preview)') + ' · ' + BUILD_STAMP;
el.emptyState.hidden = false;
window.__diffReady = true;
if (new URLSearchParams(location.search).has('demo')) loadSample();

})();
