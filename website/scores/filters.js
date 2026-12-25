const filters = document.querySelector('.score-filters');
const options = [...filters.querySelectorAll('input')];
const scores = document.querySelectorAll('.collection .score');

function applyCategory() {
  const category = new URLSearchParams(location.search).get('category');
  const selected = options.find((option) => option.value === category) ?? options[0];
  selected.checked = true;
  for (const score of scores) {
    score.hidden =
      selected.value !== '' && !score.dataset.categories.split(' ').includes(selected.value);
  }
}

if (options.length > 1) {
  applyCategory();
  filters.hidden = false;
  filters.addEventListener('change', (event) => {
    const offset =
      document.querySelector('.collection').getBoundingClientRect().top -
      filters.getBoundingClientRect().bottom;
    if (offset < 0) window.scrollBy({ top: offset, behavior: 'instant' });
    const url = new URL(location.href);
    if (event.target.value) url.searchParams.set('category', event.target.value);
    else url.searchParams.delete('category');
    history.pushState(null, '', url);
    applyCategory();
  });
  window.addEventListener('popstate', applyCategory);
}
