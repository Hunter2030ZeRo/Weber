(() => {
  'use strict';
  const $ = selector => document.querySelector(selector);
  const root = document.documentElement;
  const ko = root.lang === 'ko';
  const nav = $('#nav');
  const menu = $('#menu');
  const language = $('#language');
  const search = $('#search');
  const query = $('input[type=search]');
  const hits = $('.hits');
  const mobile = matchMedia('(max-width:790px)');

  function revealCurrent() {
    const here = nav.querySelector('[aria-current]');
    if (here.offsetTop + here.offsetHeight > nav.scrollTop + nav.clientHeight ||
        here.offsetTop < nav.scrollTop) {
      nav.scrollTop = here.offsetTop - nav.clientHeight / 3;
    }
  }
  function showMenu(open) {
    document.body.classList.toggle('menu', open);
    menu.setAttribute('aria-expanded', String(open));
    $('#veil').hidden = !open;
    $('main').inert = open;
    if (open) revealCurrent();
  }
  menu.onclick = () => showMenu(!document.body.classList.contains('menu'));
  $('#veil').onclick = () => showMenu(false);
  mobile.addEventListener('change', () => showMenu(false));
  if (!mobile.matches) revealCurrent();

  language.ontoggle = () => {
    if (!language.open) return;
    const target = document.getElementById(location.hash.slice(1));
    const rect = target?.getBoundingClientRect();
    const visible = rect && rect.bottom >= $('header').offsetHeight && rect.top < innerHeight;
    const hash = visible ? location.hash : current ? sections[current].id : '';
    for (const a of language.querySelectorAll('a')) a.hash = hash;
  };
  document.addEventListener('click', e => {
    if (!language.contains(e.target)) language.open = false;
  });
  $('#theme').onclick = () => {
    root.dataset.theme = root.dataset.theme === 'dark' ? 'light' : 'dark';
    try { localStorage.setItem('weber-theme', root.dataset.theme); } catch {}
  };

  const sections = [...document.querySelectorAll('article h1,article h2')];
  const toc = [...document.querySelectorAll('.outline nav a')];
  let current;
  function track() {
    const threshold = $('header').offsetHeight + 42;
    const bottom = scrollY + innerHeight >= root.scrollHeight - 2;
    const index = bottom && scrollY > 0 ? sections.length - 1 :
      Math.max(0, sections.findLastIndex(node => node.getBoundingClientRect().top <= threshold));
    if (index === current) return;
    toc[current]?.removeAttribute('aria-current');
    toc[index].setAttribute('aria-current', 'location');
    current = index;
  }
  window.addEventListener('scroll', track, {passive:true});
  window.addEventListener('pageshow', track);
  track();

  let timer;
  const status = $('#status');
  async function copy(code) {
    try {
      await navigator.clipboard.writeText(code.textContent);
      return true;
    } catch {
      const range = document.createRange();
      range.selectNodeContents(code);
      const selection = getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      if (!document.execCommand('copy')) return false;
      selection.removeAllRanges();
      return true;
    }
  }
  for (const button of document.querySelectorAll('figcaption button')) {
    button.onclick = async () => {
      const ok = await copy(button.closest('figure').querySelector('code'));
      status.textContent = ok ? (ko ? '코드를 복사했습니다' : 'Code copied') :
        (ko ? '선택한 코드를 직접 복사하세요' : 'Copy the selected code manually');
      clearTimeout(timer);
      timer = setTimeout(() => { status.textContent = ''; }, 1800);
    };
  }

  let selected;
  function select(index) {
    if (!hits.querySelector('a')) return;
    hits.children[selected]?.classList.remove('selected');
    selected = (index + hits.children.length) % hits.children.length;
    const row = hits.children[selected];
    row.classList.add('selected');
    row.scrollIntoView({block:'nearest'});
  }
  function results() {
    const terms = query.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const matches = [];
    for (const [page, id, title, section, body] of window.weberIndex) {
      if (!terms.length && id !== 'top') continue;
      const heading = section.toLowerCase();
      const full = (title + ' ' + section + ' ' + page + ' ' + body).toLowerCase();
      if (!terms.every(term => full.includes(term))) continue;
      let rank = terms.reduce((sum, term) => sum + (heading === term ? 10 :
        heading.includes(term) ? 6 : page === term ? 4 : title.toLowerCase().includes(term) ? 2 : 0), 0);
      if (terms.length && id === 'top') rank += 1;
      for (const term of terms) {
        if (window.weberSymbols[term] === page && body.toLowerCase().includes(term)) rank += 12;
      }
      matches.push({page, id, title, section, body, rank});
    }
    hits.replaceChildren();
    for (const {page, id, title, section, body} of matches.sort((a,b) => b.rank - a.rank)) {
      const a = document.createElement('a');
      a.href = page + '.html#' + id;
      a.textContent = title === section ? title : title + ' › ' + section;
      const summary = document.createElement('small');
      const clean = body.replace(/\s+/g, ' ').trim();
      const found = terms.length ? clean.toLowerCase().indexOf(terms[0]) : 0;
      summary.textContent = (found > 25 ? '…' : '') + clean.slice(Math.max(0, found - 25), Math.max(0, found) + 100);
      a.append(summary);
      a.onclick = () => search.close();
      hits.append(a);
    }
    if (!matches.length) {
      const empty = document.createElement('p');
      empty.textContent = ko ? '일치하는 문서가 없습니다. 더 짧은 검색어를 입력해 보세요.' :
        'No matching sections. Try a shorter search.';
      hits.append(empty);
    }
    hits.scrollTop = 0;
    select(0);
  }
  function openSearch() {
    showMenu(false);
    language.open = false;
    search.showModal();
    query.value = '';
    results();
    query.focus();
  }
  $('#find').onclick = openSearch;
  $('.query button').onclick = () => search.close();
  query.oninput = results;
  search.onclick = e => { if (e.target === search) search.close(); };
  document.addEventListener('keydown', e => {
    if (e.isComposing) return;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      openSearch();
    } else if (e.key === 'Escape') {
      if (search.open) {
        e.preventDefault();
        search.close();
      }
      language.open = false;
      showMenu(false);
    } else if (search.open && e.target === query) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        select(selected + (e.key === 'ArrowDown' ? 1 : -1));
      } else if (e.key === 'Enter') hits.querySelector('.selected')?.click();
    }
  });
})();
