/* Sticky navigation respects the actual translated/header size. */
(() => {
  const header = document.querySelector('.site-header');
  const nav = header?.querySelector('.site-nav');
  if (!header || !nav) return;
  header.dataset.navReady = 'true';
  const language = document.documentElement.lang.split('-')[0];
  const labels = ({ de: ['Menü', 'Navigation öffnen'], fr: ['Menu', 'Ouvrir la navigation'] })[language] || ['Menu', 'Open navigation'];
  nav.id ||= 'site-navigation';
  const toggle = document.createElement('button');
  toggle.className = 'site-menu-toggle';
  toggle.type = 'button';
  toggle.textContent = labels[0];
  toggle.setAttribute('aria-label', labels[1]);
  toggle.setAttribute('aria-expanded', 'false');
  toggle.setAttribute('aria-controls', nav.id);
  header.append(toggle);
  const close = (returnFocus = false) => {
    header.dataset.menuOpen = 'false';
    toggle.setAttribute('aria-expanded', 'false');
    if (returnFocus) toggle.focus();
  };
  toggle.addEventListener('click', () => {
    const open = toggle.getAttribute('aria-expanded') !== 'true';
    header.dataset.menuOpen = String(open);
    toggle.setAttribute('aria-expanded', String(open));
  });
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && toggle.getAttribute('aria-expanded') === 'true') close(true);
  });
  document.addEventListener('click', event => {
    if (!header.contains(event.target)) close();
  });
  nav.addEventListener('click', event => {
    if (event.target.closest('a[href]')) close();
  });
  const query = matchMedia('(max-width:820px)');
  query.addEventListener('change', () => close());
  // Exclude an expanded mobile menu from anchor compensation; retain its closed height.
  const update = () => {
    const rect = header.getBoundingClientRect();
    const navHeight = query.matches && header.dataset.menuOpen === 'true' ? nav.getBoundingClientRect().height + 12 : 0;
    document.documentElement.style.setProperty('--header-height', `${Math.ceil(rect.height - navHeight)}px`);
  };
  new ResizeObserver(update).observe(header);
  update();
})();
