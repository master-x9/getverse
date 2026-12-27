const styles = [
  'Ship', 'Fisheye', 'Visual', 'Fisheye Visual', 'Codestyle', 'Codestyle Visual',
  'Branches', 'Web', 'Constellation', 'Native Design', 'Native Design Money',
  'Native Design Map', 'Native Design Notifications', 'Wall', 'Butter',
  'Slot Machine', 'Record', 'Magnetic Rose', 'Silk'
];
const seconds = 3.5;
const player = document.querySelector('video');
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
