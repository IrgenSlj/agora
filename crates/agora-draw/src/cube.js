// The cube viewer. Rust placed and named everything; this only shows, hides and zooms it
// (docs/architecture.md, Views). No request leaves the page, and the address is only read.
(() => {
  const sec = document.getElementById('cube');
  const view = document.getElementById('view');
  if (!sec || !view) return;
  const $ = (id) => document.getElementById(id);
  const stage = $('stage'), tip = $('tip');
  const TOP = +$('zhi').max; // the highest floor
  // The section's class prefix, the spec's word for it and its default, in the spec's order.
  const KEYS = [['m', 'colour', 'repo'], ['g', 'group', 'repo'], ['z', 'size', 'items'],
    ['lb', 'names', 'lid'], ['v', 'view', 'iso']];
  const buttons = [...sec.querySelectorAll('.bar button[data-k]')];
  const on = (k) => [...sec.classList].find((c) => c.startsWith(k + '-')).slice(k.length + 1);
  const cur = () => $(`s-${on('z')}-${on('g')}-${on('v')}`);

  // Each block's card and each use's line come from their titles, which the tip replaces.
  sec.querySelectorAll('svg.cube :is(.c, .u, .up) > title').forEach((t) => {
    t.parentNode.dataset.t = t.textContent;
    t.remove();
  });

  // A mode button is the only way in: a value with no button is ignored.
  function set(k, v) {
    const b = buttons.find((x) => x.dataset.k === k && x.dataset.v === v);
    if (!b) return;
    for (const x of buttons.filter((x) => x.dataset.k === k)) {
      x.setAttribute('aria-pressed', x === b ? 'true' : 'false');
      sec.classList.remove(k + '-' + x.dataset.v);
    }
    sec.classList.add(k + '-' + v);
  }
  buttons.forEach((b) => (b.onclick = () => {
    // Strips mean something else in another grouping: its cut starts whole.
    if (b.dataset.k === 'g') { $('xlo').value = 0; $('xhi').value = $('xhi').max; }
    set(b.dataset.k, b.dataset.v);
    unpin();
    clip();
  }));
  $('ghost').onchange = (e) => sec.classList.toggle('ghost', e.target.checked);

  // Zoom and move: the stage scales; each name shows once it fits on its block.
  let s = 1, tx = 0, ty = 0;
  const put = () => { stage.style.transform = `translate(${tx}px,${ty}px) scale(${s})`; names(); };
  const fit = () => { s = 1; tx = 0; ty = 0; put(); };
  function zoom(by, mx, my) {
    const f = Math.min(40, Math.max(0.5, s * by)) / s;
    tx = mx - (mx - tx) * f; ty = my - (my - ty) * f; s *= f; put();
  }
  view.addEventListener('wheel', (e) => {
    e.preventDefault();
    const r = view.getBoundingClientRect();
    zoom(Math.exp(-e.deltaY * 0.0015), e.clientX - r.left, e.clientY - r.top);
  }, { passive: false });

  // The mouse moves the cube at once. A finger scrolls the page past it until a tap takes the
  // cube; then one finger moves it, two zoom, a double tap fits, and the button lets go.
  const moving = new Map(); // each pointer that moves the cube, and where it was last
  let down = null, tap = null, last = 0;
  const held = () => sec.classList.contains('held');
  const near = (p, e) => Math.hypot(e.clientX - p[0], e.clientY - p[1]) <= (e.pointerType === 'mouse' ? 4 : 10);
  function hold(yes) {
    sec.classList.toggle('held', yes);
    $('hold').textContent = yes ? 'Let go to scroll' : 'Tap to move';
    moving.clear();
    unpin();
  }
  view.addEventListener('pointerdown', (e) => {
    if (e.button) return;
    const at = [e.clientX, e.clientY];
    if (e.pointerType !== 'mouse' && !held()) { tap = at; down = null; return; }
    if (!moving.size) down = at;
    moving.set(e.pointerId, at);
  });
  addEventListener('pointermove', (e) => {
    const was = moving.get(e.pointerId), now = [e.clientX, e.clientY];
    if (!was) return;
    moving.set(e.pointerId, now);
    const two = [...moving].find(([id]) => id !== e.pointerId)?.[1], n = two ? 2 : 1;
    tx += (now[0] - was[0]) / n;
    ty += (now[1] - was[1]) / n;
    if (!two) return put();
    // The point between two fingers stays between them; their distance sets the zoom.
    const r = view.getBoundingClientRect(), gap = (p) => Math.max(8, Math.hypot(p[0] - two[0], p[1] - two[1]));
    zoom(gap(now) / gap(was), (now[0] + two[0]) / 2 - r.left, (now[1] + two[1]) / 2 - r.top);
  });
  const lift = (e) => {
    if (tap && e.type === 'pointerup' && near(tap, e)) hold(true);
    tap = null;
    moving.delete(e.pointerId);
  };
  addEventListener('pointerup', lift);
  addEventListener('pointercancel', lift); // the page took the finger back, to scroll
  view.addEventListener('dblclick', fit);
  $('hold').onclick = () => hold(!held());
  $('in').onclick = () => zoom(1.25, view.clientWidth / 2, view.clientHeight / 2);
  $('out').onclick = () => zoom(0.8, view.clientWidth / 2, view.clientHeight / 2);

  // The cut: floors a..z and strips c..d kept; the rest is cut, or ghosted.
  let cut = [0, TOP, 0, 99];
  function names() {
    const sv = cur(), vb = sv.viewBox.baseVal;
    // The stage keeps room at its sides: text holds its screen size where the picture shrinks.
    const w = view.clientWidth - 2 * parseFloat(getComputedStyle(stage).paddingLeft);
    const e = s * Math.min(w / vb.width, view.clientHeight / vb.height);
    sv.style.setProperty('--e', e);
    const [a, z, c, d] = cut;
    const kept = (o) => o.split(' ').some((k) => {
      const [l, x] = k.split('.').map(Number);
      return l >= a && l <= z && x >= c && x <= d;
    });
    sv.querySelectorAll('.c').forEach((b) =>
      b.classList.toggle('named', +b.dataset.z <= e && !(b.dataset.o && kept(b.dataset.o))));
    // A strip's name waits for the names beside it; alone, it always shows.
    sv.querySelectorAll('.dist').forEach((t) => t.classList.toggle('named', c === d || +t.dataset.z <= e));
  }
  function clip() {
    const sv = cur(), n = +sv.dataset.n, strips = sv.dataset.names.split('|');
    const whole = +$('xhi').value >= +$('xhi').max;
    $('xlo').max = $('xhi').max = n - 1;
    if (whole) $('xhi').value = n - 1;
    let a = +$('zlo').value, z = +$('zhi').value, c = +$('xlo').value, d = +$('xhi').value;
    if (a > z) [a, z] = [z, a];
    if (c > d) [c, d] = [d, c];
    d = Math.min(d, n - 1);
    cut = [a, z, c, d];
    const full = a === 0 && z === TOP && c === 0 && d === n - 1;
    $('zt').textContent = a === z ? `L${a}` : `L${a}–L${z}`;
    $('xt').textContent = c === d ? strips[c] : `${strips[c]} … ${strips[d]}`;
    $('xl').textContent = on('g') === 'role' ? 'Roles' : 'Repositories';
    sv.querySelectorAll('[data-l],[data-d],[data-b]').forEach((el) => {
      const q = el.dataset;
      let ok = true;
      for (const k of ['l', 'l2']) if (q[k] !== undefined && (+q[k] < a || +q[k] > z)) ok = false;
      for (const k of ['d', 'd2']) if (q[k] !== undefined && (+q[k] < c || +q[k] > d)) ok = false;
      // A wall between two strips stays while both do.
      if (q.b !== undefined && q.a === undefined && (+q.b <= c || +q.b > d)) ok = false;
      el.classList.toggle('cut', !ok);
    });
    sv.classList.toggle('clipped', !full);
    // The section box lives in one group the script adds to each picture.
    let box = sv.querySelector('.sec');
    if (!box) sv.append(box = document.createElementNS(sv.namespaceURI, 'g'));
    box.setAttribute('class', 'sec');
    box.replaceChildren();
    sv.dataset.vb0 ??= sv.getAttribute('viewBox');
    share(full, strips.slice(c, d + 1));
    if (full) {
      sv.setAttribute('viewBox', on('lb') === 'callouts' ? sv.dataset.vb : sv.dataset.vb0);
      fit();
      return;
    }
    // The section box, its outline alone: the edges that meet neither the far corner (0) nor the
    // near one (7), between the corners Rust projected (wall, floor line, side).
    const g = sv.dataset.grid.split(' ').map((p) => p.split(',').map(Number));
    const at = (i) => { const k = i & 1 ? d + 1 : c, l = i & 4 ? z + 1 : a; return g[(k * (TOP + 2) + l) * 2 + ((i >> 1) & 1)]; };
    for (let i = 0; i < 8; i++) for (const bit of [1, 2, 4]) if (!(i & bit) && i && (i | bit) < 7) {
      const [p, q] = [at(i), at(i | bit)], line = document.createElementNS(sv.namespaceURI, 'line');
      for (const [k, v] of [['x1', p[0]], ['y1', p[1]], ['x2', q[0]], ['y2', q[1]]]) line.setAttribute(k, v);
      line.setAttribute('class', 'secl');
      box.append(line);
    }
    // Refit to what the cut keeps.
    let u = null;
    sv.querySelectorAll('.c:not(.cut)' + (on('lb') === 'callouts' ? ', .calls g:not(.cut)' : '')).forEach((el) => {
      const r = el.getBBox();
      if (!r.width) return;
      u = u ? [Math.min(u[0], r.x), Math.min(u[1], r.y), Math.max(u[2], r.x + r.width), Math.max(u[3], r.y + r.height)]
        : [r.x, r.y, r.x + r.width, r.y + r.height];
    });
    if (u) sv.setAttribute('viewBox', `${u[0] - 30} ${u[1] - 30} ${u[2] - u[0] + 60} ${u[3] - u[1] + 60}`);
    fit();
  }
  ['zlo', 'zhi', 'xlo', 'xhi'].forEach((id) => ($(id).oninput = clip));

  // The address keeps the view in the spec's words, so a link shares it and pastes into --view.
  function share(full, repos) {
    const q = [];
    const [a, z] = cut;
    if (a !== 0 || z !== TOP) q.push(a === z ? `floors=${a}` : `floors=${a}-${z}`);
    if (!full && on('g') === 'repo' && repos.length < +cur().dataset.n) {
      q.push('repos=' + repos.map(encodeURIComponent).join(','));
    }
    for (const [k, word, dflt] of KEYS) if (on(k) !== dflt) q.push(`${word}=${on(k)}`);
    history.replaceState(null, '', q.length ? '#' + q.join('&') : location.pathname + location.search);
  }

  // Hover: a block's card and its uses; a use's own words. Click pins the card; Esc lets go.
  let pin = null;
  const name = (i) => { const l = cur().querySelector(`.c.i${i} .ln`); return l ? l.textContent : ''; };
  function card(b) {
    const i = b.dataset.i, sv = cur();
    const ends = (k, o) => [...new Set([...sv.querySelectorAll(`[data-a][data-${k}="${i}"]`)].map((u) => name(u.dataset[o])))];
    const uses = ends('a', 'b'), users = ends('b', 'a');
    return b.dataset.t + (uses.length ? `\nuses ${uses.join(', ')}` : '') + (users.length ? `\nused by ${users.join(', ')}` : '');
  }
  function light(b) {
    const sv = cur();
    sv.querySelectorAll('.hi, .hc').forEach((x) => x.classList.remove('hi', 'hc'));
    sv.classList.toggle('hov', !!b);
    if (!b) return;
    b.classList.add('hc');
    sv.querySelectorAll(`[data-a="${b.dataset.i}"],[data-b="${b.dataset.i}"]:not(.vp)`).forEach((x) => x.classList.add('hi'));
  }
  function show(text, x, y) {
    tip.textContent = text;
    tip.hidden = !text;
    tip.style.left = x + 14 + 'px';
    tip.style.top = y + 12 + 'px';
    const r = tip.getBoundingClientRect();
    if (r.right > innerWidth) tip.style.left = Math.max(8, innerWidth - r.width - 8) + 'px';
    if (r.bottom > innerHeight) tip.style.top = Math.max(8, innerHeight - r.height - 8) + 'px';
  }
  function unpin() { pin = null; tip.classList.remove('pin'); tip.hidden = true; light(null); }
  view.addEventListener('pointermove', (e) => {
    if (pin || moving.size || e.pointerType !== 'mouse') return;
    const b = e.target.closest('.c'), u = !b && e.target.closest('[data-t]');
    light(b);
    show(b ? card(b) : u ? u.dataset.t : '', e.clientX, e.clientY);
  });
  view.addEventListener('pointerleave', () => { if (!pin) { tip.hidden = true; light(null); } });
  view.addEventListener('click', (e) => {
    if (!down || !near(down, e)) return;
    const again = held() && e.timeStamp - last < 320;
    last = again ? 0 : e.timeStamp;
    if (again) { unpin(); return fit(); }
    const b = e.target.closest('.c');
    if (!b) return unpin();
    pin = b;
    tip.classList.add('pin');
    light(b);
    show(card(b), e.clientX, e.clientY);
  });

  // Keys: + and - zoom, 0 fits, arrows move, Esc lets go of a pinned card, then of the cube.
  view.addEventListener('keydown', (e) => {
    const w = view.clientWidth / 2, h = view.clientHeight / 2, step = 40;
    const act = { '+': () => zoom(1.25, w, h), '=': () => zoom(1.25, w, h), '-': () => zoom(0.8, w, h), '0': fit,
      ArrowLeft: () => { tx += step; put(); }, ArrowRight: () => { tx -= step; put(); },
      ArrowUp: () => { ty += step; put(); }, ArrowDown: () => { ty -= step; put(); } }[e.key];
    if (act) { e.preventDefault(); act(); }
  });
  addEventListener('keydown', (e) => { if (e.key === 'Escape') pin ? unpin() : hold(false); });
  addEventListener('resize', names);
  $('fit').onclick = fit;
  $('reset').onclick = () => {
    for (const [k, , dflt] of KEYS) set(k, dflt);
    $('zlo').value = 0; $('zhi').value = TOP; $('xlo').value = 0; $('xhi').value = $('xhi').max;
    unpin();
    clip();
  };

  // The address can carry a view: #floors=2-5&repos=a,b&colour=reach&view=front; without one,
  // the view the page was drawn with (data-spec). Only words a button or slider can show are
  // taken; anything else is ignored.
  const H = new URLSearchParams(location.hash.slice(1) || sec.dataset.spec || '');
  for (const [k, word] of KEYS) if (H.has(word)) set(k, H.get(word));
  const fl = /^(\d)(?:-(\d))?$/.exec(H.get('floors') || '');
  if (fl) { $('zlo').value = Math.min(+fl[1], TOP); $('zhi').value = Math.min(+(fl[2] ?? fl[1]), TOP); }
  sec.classList.add('live');
  [...sec.querySelectorAll('.bar, .xs, .zs, .hold')].forEach((x) => (x.hidden = false));
  const sv = cur(), strips = sv.dataset.names.split('|');
  $('xlo').max = $('xhi').max = +sv.dataset.n - 1;
  $('xhi').value = $('xhi').max;
  if (H.has('repos') && on('g') === 'repo') {
    const at = H.get('repos').split(',').map((r) => strips.indexOf(r)).sort((x, y) => x - y);
    if (at.length && at[0] >= 0 && at[at.length - 1] - at[0] === at.length - 1) {
      $('xlo').value = at[0];
      $('xhi').value = at[at.length - 1];
    }
  }
  clip();
})();
