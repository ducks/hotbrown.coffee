const frame = document.querySelector('iframe');
const buttons = [...document.querySelectorAll('button')];
const params = new URLSearchParams(location.search);
const pages = ['about', 'experiments', 'equipment', 'home'];
const initial = pages.includes(params.get('page')) ? params.get('page') : 'about';
let mode = buttons.some(b => b.dataset.mode === params.get('layout')) ? params.get('layout') : 'journal';
let page = initial;
const base = new URL('../corporate/', location.href);
function choose(next) {
  mode = next;
  const doc = frame.contentDocument;
  const sections = [...doc.querySelectorAll('main section:not(.identity)')];
  const anchor = sections.find(s => s.getBoundingClientRect().bottom > 0);
  const top = anchor?.getBoundingClientRect().top;
  doc.body.dataset.layout = mode;
  if (anchor && frame.contentWindow.scrollY > 0) {
    frame.contentWindow.scrollBy(0,anchor.getBoundingClientRect().top - top);
  }
  buttons.forEach(b => b.setAttribute('aria-pressed', b.dataset.mode === mode));
  history.replaceState(null, '', '?page=' + page + '&layout=' + mode);
}
buttons.forEach(b => b.onclick = () => choose(b.dataset.mode));
const link = document.querySelector('#home');
link.onclick = e => {
  e.preventDefault();
  frame.src = link.href;
};
frame.onload = () => {
  const doc = frame.contentDocument;
  page = pages.find(p => doc.location.pathname.endsWith('/'+p+'/')) || 'home';
  link.textContent = page === 'home' ? 'About' : 'Home';
  link.href = new URL(page === 'home' ? 'about/' : './', base);
  doc.body.dataset.page = page;
  doc.querySelectorAll('a[href^="https://"]').forEach(a => {
    a.target = '_blank';
    a.rel = 'noopener noreferrer';
  });
  const sections = [...doc.querySelectorAll('main section:not(.identity)')];
  const patterns = {
    home: ['circular-register'],
    about: ['quarter-turn','transfer','overlap'],
    equipment: ['chamber-transition','arc-scale','linear-scale','distribution'],
    experiments: ['counterspace']
  };
  sections.forEach((section,i) => {
    section.dataset.ordinal = String(i+1).padStart(2,'0');
    section.querySelector("small").dataset.number = section.dataset.ordinal;
    const illustration = doc.createElement('img');
    illustration.className = 'plate';
    illustration.alt = '';
    illustration.src = new URL('../library/assets/'+patterns[page][i]+'.svg', location.href);
    section.append(illustration);
  });
  choose(mode);
};
frame.src = new URL(page === 'home' ? './' : page+'/',base);
