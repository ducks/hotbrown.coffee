const themeKey = 'hotbrown.theme';
const root = document.documentElement;
try {
  if (localStorage.getItem(themeKey) === 'light') root.dataset.theme = 'light';
} catch { /* Storage may be disabled. */ }

document.addEventListener('DOMContentLoaded', () => {
  const toggle = document.getElementById('theme');
  function sync() {
    const dark = root.dataset.theme !== 'light';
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
