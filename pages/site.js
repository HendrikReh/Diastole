const film = document.querySelector('#film video');
const toggle = document.getElementById('toggle');
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

let wanted = !still;
function update() {
  toggle.textContent = wanted ? 'Pause film' : 'Play film';
  // Browsers may refuse to start it, for example to save power. Then the button says so.
  if (wanted) film.play().catch(() => { wanted = false; toggle.textContent = 'Play film'; });
  else film.pause();
}
toggle.hidden = false;
toggle.addEventListener('click', () => { wanted = !wanted; update(); });
update();

for (const block of document.querySelectorAll('.code')) {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'copy';
  button.textContent = 'Copy';
  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(block.querySelector('code').textContent);
      button.textContent = 'Copied';
    } catch {
      button.textContent = 'Select it';
    }
    setTimeout(() => { button.textContent = 'Copy'; }, 1800);
  });
  block.append(button);
}

// One line at a time. Pressing it again stops it.
const voice = new Audio();
const lines = [...document.querySelectorAll('[data-line]')];
const speaking = (button) => { for (const b of lines) b.setAttribute('aria-pressed', String(b === button)); };
for (const button of lines) {
  button.addEventListener('click', () => {
    if (button.getAttribute('aria-pressed') === 'true') { voice.pause(); speaking(null); return; }
    voice.src = `assets/voice/${button.dataset.line}.m4a`;
    speaking(button);
    voice.play().catch(() => speaking(null));
  });
}
voice.addEventListener('ended', () => speaking(null));
