const styles = [
  'Ship', 'Fisheye', 'Visual', 'Fisheye Visual', 'Codestyle', 'Codestyle Visual',
  'Branches', 'Web', 'Constellation', 'Native Design', 'Native Design Money',
  'Native Design Map', 'Native Design Notifications', 'Wall', 'Butter',
  'Slot Machine', 'Record', 'Magnetic Rose', 'Silk'
];
const seconds = 3.5;
const player = document.querySelector('#styles video');
player.addEventListener("loadedmetadata", () => {
  console.assert(Math.abs(player.duration - styles.length * seconds) < 0.1, "Check the style preview timings");
});
const toggle = document.querySelector('#toggle');
const select = document.querySelector('select');
const seek = document.querySelector('input');
const count = document.querySelector('output');
styles.forEach(name => select.add(new Option(name)));

function update() {
  const index = Math.min(Math.floor(player.currentTime / seconds), styles.length - 1);
  select.selectedIndex = index;
  if (cards[index].getAttribute('aria-pressed') !== 'true') {
    cards.forEach((el, i) => el.setAttribute('aria-pressed', i === index));
  }
  count.value = (index + 1) + ' / ' + styles.length;
  seek.value = player.currentTime;
  toggle.classList.toggle('playing', !player.paused);
  toggle.setAttribute('aria-label', player.paused ? 'Play preview' : 'Pause preview');
}
function show(index) {
  // Seek past the transition so paused previews show the words in place.
  player.currentTime = ((index + styles.length) % styles.length + 0.5) * seconds;
  update();
}
function play() {
  player.play().catch(error => {
    if (error.name !== 'AbortError') {
      player.onclick = null;
      player.controls = true;
      document.querySelector('#styles').classList.remove('ready');
    }
  });
}
player.controls = false;
document.querySelector('#styles').classList.add('ready');
for (const event of ['timeupdate', 'play', 'pause']) player.addEventListener(event, update);
toggle.onclick = player.onclick = () => player.paused ? play() : player.pause();
document.querySelector('.demo').onclick = play;
document.querySelector('#back').onclick = () => show(select.selectedIndex - 1);
document.querySelector('#next').onclick = () => show(select.selectedIndex + 1);
select.onchange = () => show(select.selectedIndex);
seek.oninput = () => { player.currentTime = Number(seek.value); };

const groups = [
  ['Kinetic type', [0, 1, 2, 3, 13, 14, 15, 18]],
  ['Motion scenes', [4, 5, 6, 7, 8]],
  ['Native design', [9, 10, 11, 12]],
  ['Magnetic', [16, 17]]
];
const notes = [
  'A drifting stack of words', 'A moving magnifying lens', 'Symbols beside the lyrics',
  'Symbols through a curved lens', 'Typed lines with a blinking cursor',
  'Live typing with symbols', 'A growing path between words', 'A web spun one word at a time',
  'A trail of stars', 'A conversation in bubbles', 'Wallet cards and payments',
  'A route through San Francisco', 'A stack of alerts', 'A scrolling wall of type',
  'Phrases that glide into view', 'Letters that fall into place', 'A spinning record of dots',
  'Petals that scatter into words', 'A soft shift in focus'
];
const cards = [];
for (const [title, indices] of groups) {
  const article = document.createElement('article');
  const heading = document.createElement('h3');
  heading.textContent = title;
  article.append(heading);
  for (const index of indices) {
    const card = document.createElement('button');
    card.style.setProperty('--index', index);
    const title = document.createElement('div');
    title.textContent = styles[index];
    const note = document.createElement('span');
    note.textContent = notes[index];
    title.append(note);
    card.append(title);
    card.onclick = () => {
      player.pause();
      show(index);
      toggle.focus({preventScroll:true});
      player.scrollIntoView({block:'center'});
    };
    article.append(card);
    cards[index] = card;
  }
  document.querySelector('.catalog').append(article);
}
update();

const messages = document.querySelector('.messages video');
const control = document.querySelector('.messages button');
messages.controls = false;
control.hidden = false;
function syncMessages() {
  control.textContent = messages.paused ? 'Play' : 'Pause';
  control.classList.toggle('playing', !messages.paused);
}
messages.onplay = messages.onpause = syncMessages;
control.onclick = messages.onclick = () => messages.paused ? messages.play().catch(syncMessages) : messages.pause();
if (!matchMedia('(prefers-reduced-motion: reduce)').matches) messages.play().catch(syncMessages);

document.querySelector('aside button').onclick = () => document.querySelector('aside').remove();
const command = document.querySelector('.brew code');
const statusText = document.querySelector('.brew span');
document.querySelector('.brew button').onclick = async () => {
  try {
    await navigator.clipboard.writeText(command.textContent);
    statusText.textContent = 'Copied';
  } catch {
    window.getSelection().selectAllChildren(command);
    statusText.textContent = 'Press ⌘C to copy';
  }
  setTimeout(() => { statusText.textContent = ''; }, 2000);
};
