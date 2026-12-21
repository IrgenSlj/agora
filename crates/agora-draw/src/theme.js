// The colour mode: the one a frame around the page asks for, else ?theme= in the address,
// else the device's. It sets one attribute and reads nothing else.
(() => {
  const set = (m) => {
    if (m === 'dark' || m === 'bright') document.documentElement.dataset.theme = m;
  };
  set(new URLSearchParams(location.search).get('theme'));
  addEventListener('message', (e) => {
    if (e.source === parent && e.data) set(e.data.agoraTheme);
  });
})();
