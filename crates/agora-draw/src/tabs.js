// The tabs: each view in its own frame, made on first visit and kept, so a view keeps its zoom
// and pins. One colour mode for the bar and every view: each view's theme script hears it.
(() => {
  const root = document.documentElement;
  const box = document.getElementById('views');
  const tabs = [...document.querySelectorAll('nav a')];
  const mode = document.getElementById('mode');
  const full = document.getElementById('full');
  let m = new URLSearchParams(location.search).get('theme');
  try { m = m || localStorage.getItem('agora-theme'); } catch (e) { /* no storage: ask the device */ }
  if (m !== 'dark' && m !== 'bright') m = matchMedia('(prefers-color-scheme: light)').matches ? 'bright' : 'dark';
  const tell = (f) => { if (f.contentWindow) f.contentWindow.postMessage({ agoraTheme: m }, '*'); };
  const setMode = (to) => {
    m = to;
    root.dataset.theme = m;
    mode.textContent = m === 'dark' ? 'Bright' : 'Dark';
    mode.setAttribute('aria-pressed', String(m === 'bright'));
    try { localStorage.setItem('agora-theme', m); } catch (e) { /* the mode lasts this visit */ }
    box.querySelectorAll('iframe').forEach(tell);
  };
  mode.onclick = () => setMode(m === 'dark' ? 'bright' : 'dark');

  const frames = new Map();
  let current = null;
  const show = () => {
    const tab = tabs.find((t) => t.hash === location.hash) || tabs[0];
    if (!frames.has(tab)) {
      const f = document.createElement('iframe');
      f.title = tab.textContent;
      f.src = tab.dataset.file;
      f.addEventListener('load', () => tell(f));
      box.append(f);
      frames.set(tab, f);
    }
    for (const t of tabs) {
      if (t === tab) t.setAttribute('aria-current', 'page');
      else t.removeAttribute('aria-current');
      if (frames.has(t)) frames.get(t).hidden = t !== tab;
    }
    current = frames.get(tab);
  };
  addEventListener('hashchange', show);
  // A phone may not offer full screen to a frame; then the button stays hidden.
  full.hidden = !document.fullscreenEnabled;
  full.onclick = () => { if (current) current.requestFullscreen().catch(() => {}); };

  box.textContent = '';
  setMode(m);
  show();
})();
