const themeKey = 'hotbrown.theme';
const root = document.documentElement;
try {
  if (localStorage.getItem(themeKey) === 'light') root.dataset.theme = 'light';
} catch { /* Storage may be disabled. */ }

document.addEventListener('DOMContentLoaded', () => {
  const toggle = document.getElementById('theme');
  // The media query supplies a fallback until the site theme takes over.
  const icon = document.querySelector('link[rel="icon"]:not([media])');
  document.querySelector('link[rel="icon"][media]')?.remove();
  function sync() {
    const dark = root.dataset.theme !== 'light';
    if (icon) icon.href = dark ? '/mark-white.svg' : '/mark.svg';
    toggle.setAttribute('aria-pressed', String(dark));
    toggle.title = dark ? 'Switch to light mode' : 'Switch to dark mode';
  }
  toggle.addEventListener('click', () => {
    root.dataset.theme = root.dataset.theme === 'light' ? 'dark' : 'light';
    toggle.classList.toggle("extinguished", root.dataset.theme === "dark");
    sync();
    try { localStorage.setItem(themeKey, root.dataset.theme); } catch {}
  });
  sync();
  toggle.hidden = false;
});

// Count full public page loads only. Local journals and previews stay offline.
if (location.origin === 'https://hotbrown.coffee') {
  window.goatcounter = { path: location.pathname };
  const counter = document.createElement('script');
  counter.async = true;
  counter.dataset.goatcounter = 'https://stats.hotbrown.coffee/count';
  counter.src = 'https://stats.hotbrown.coffee/count.js';
  document.head.append(counter);
}
