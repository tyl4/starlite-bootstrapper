import { Sky, ease } from './sky.js';
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const play = p => { if (!running) begin({ place: p.place_id, server: p.server }); };
const $ = id => document.getElementById(id);
const el = (tag, props = {}, ...kids) => { const n = Object.assign(document.createElement(tag), props); n.append(...kids); return n; };
const wait = ms => new Promise(r => setTimeout(r, ms));

const sky = new Sky($('sky')), osReduced = matchMedia('(prefers-reduced-motion: reduce)');
let settings, scope = null, page = 'home', running = null, leaving = false;

/* ---------- Saving and messages ---------- */
let toastTimer, saving = Promise.resolve();
function toast(text) { $('toast').textContent = text; $('toast').classList.add('on'); clearTimeout(toastTimer); toastTimer = setTimeout(() => $('toast').classList.remove('on'), 2600); }
const save = () => saving = saving.then(() => invoke('save_settings', { settings })).catch(e => toast(String(e)));
const COLORS = { blue: ['Blue', '201 219 255'], violet: ['Violet', '214 200 255'], rose: ['Rose', '255 200 214'], gold: ['Gold', '245 222 168'], mint: ['Mint', '184 238 216'] };
function applyLook(ms = 0) {
  const c = COLORS[settings.look.color][1]; document.documentElement.style.setProperty('--glow', c);
  sky.tint(c.replaceAll(' ', ',')); sky.reshape(settings.look.shape, sky.reduced ? 0 : ms); sky.pace = settings.look.quick ? .4 : 1;
}
const beat = ms => wait(sky.reduced ? 0 : ms * sky.pace);
function applyMotion() { sky.reduced = settings.motion === 'reduced' || osReduced.matches; document.documentElement.classList.toggle('reduced', sky.reduced); }

/* ---------- Controls ---------- */
let segId = 0;
function segment(options, current, change, label) {
  const name = 'seg' + segId++, thumb = el('i'), box = el('div', { className: 'seg', role: 'radiogroup', ariaLabel: label }, thumb);
  const move = () => { const l = box.querySelector(':checked')?.parentElement; if (l?.offsetWidth) { thumb.style.width = l.offsetWidth + 'px'; thumb.style.transform = `translateX(${l.offsetLeft}px)`; } };
  options.forEach((o, i) => box.append(el('label', {}, el('input', { type: 'radio', name, checked: i === current, onchange() { move(); change(i); } }), o)));
  new ResizeObserver(move).observe(box);
  return box;
}
const field = (title, note, control) => el('div', { className: 'field' }, el('div', {}, el('h3', { textContent: title }), el('p', { textContent: note })), control);
const toggle = (label, on, change) => el('input', { type: 'checkbox', className: 'switch', checked: on, ariaLabel: label, onchange() { change(this.checked); } });

/* ---------- Pages ---------- */
const order = ['home', 'graphics', 'performance', 'games', 'session', 'history', 'look', 'prefs'];
const starry = p => p === 'home' || p === 'look';
const lightY = p => order.indexOf(p) * 40;
async function show(next) {
  if (next === page) return;
  const dir = Math.sign(order.indexOf(next) - order.indexOf(page)), old = $(page), from = lightY(page), to = lightY(next);
  page = next;
  document.querySelectorAll('nav button').forEach(b => b.toggleAttribute('aria-current', b.dataset.page === next));
  $('light').style.transform = `translateY(${to}px)`;
  sky.to(sky.v, 'con', starry(next) ? 1 : 0, 380); sky.to(sky.v, 'field', starry(next) ? 1 : .3, 380);
  if (!sky.reduced) {
    const far = Math.abs(to - from);
    $('light').animate([{ transform: `translateY(${from}px)`, height: '9px' }, { transform: `translateY(${Math.min(from, to) + far * .1}px)`, height: 9 + far * .8 + 'px', offset: .4 }, { transform: `translateY(${to}px)`, height: '9px' }], { duration: 460, easing: 'cubic-bezier(.4,0,.1,1)' });
    await old.animate([{ opacity: 1 }, { opacity: 0, transform: `translateY(${-14 * dir}px)` }], { duration: 110, easing: 'ease-in' }).finished;
  }
  order.forEach(p => $(p).hidden = p !== page);
  document.querySelector('main').scrollTop = 0;
  render(page);
  if (!sky.reduced) $(page).animate([{ opacity: 0, transform: `translateY(${26 * dir}px)` }, { opacity: 1, transform: 'none' }], { duration: 420, easing: 'cubic-bezier(.16,1,.3,1)' });
}
document.querySelectorAll('nav button').forEach(b => b.onclick = () => show(b.dataset.page));
const render = p => ({ home, graphics, performance: performancePage, games, session, history: historyPage, look, prefs })[p]();

/* ---------- Launch page ---------- */
let info = {};
async function refresh() { info = await invoke('status'); if ($('home').hidden) render(page); else home(); }
const time = secs => { const m = Math.round(secs / 60), h = Math.floor(m / 60); return h ? `${h} h ${m % 60} min` : `${m} min`; };
function home() {
  const f = Object.keys(settings.flags).length, g = settings.profiles.filter(p => Object.keys(p.flags).length).length;
  $('summary').textContent = `${f ? 'Custom graphics' : 'Roblox’s default graphics'}${g ? `, plus ${g} game${g > 1 ? 's' : ''} set up separately` : ''}.`;
  $('installed').textContent = info.version ? `Roblox ${info.version}. Starlite checks for updates each time.` : 'Roblox isn’t installed here yet. The first launch downloads it.';
  $('quick').hidden = !settings.profiles.length;
  $('quick').replaceChildren(...settings.profiles.slice(0, 3).map(p => el('button', { textContent: p.name, ariaLabel: `Play ${p.name}`, onclick: () => play(p) })));
  $('linkOffer').hidden = info.links || !info.links_available;
}
async function setLinks(on) {
  try { await invoke('set_links', { on }); toast(on ? 'Play buttons now open Starlite' : 'Play buttons are back to how they were'); } catch (e) { toast(String(e)); }
  refresh();
}
$('linkOn').onclick = () => setLinks(true);
async function preflight() {
  $('recheck').disabled = true; $('recheck').textContent = 'Checking…';
  try {
    const rows = (await invoke('run_preflight')).map(c => el('div', { className: c.state }, el('dt', { textContent: c.label }), el('dd', { textContent: c.value }, el('small', { textContent: c.note }))));
    $('checks').replaceChildren(...rows);
    if (!sky.reduced) rows.forEach((r, i) => r.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 260, delay: i * 60, fill: 'backwards' }));
  } catch (e) { toast(String(e)); }
  $('recheck').disabled = false; $('recheck').textContent = 'Check again';
}
$('recheck').onclick = preflight;

/* ---------- Launch sequence ---------- */
const N = sky.stars.length;
const shell = (on, ms = 320) => { $('shell').inert = !on; return $('shell').animate({ opacity: on ? 1 : 0 }, { duration: sky.reduced ? 120 : ms, fill: 'forwards', easing: 'ease-out' }).finished; };
const stage = on => { $('stage').classList.toggle('on', on); $('stage').inert = !on; };
const say = (title, note = '') => { $('stageTitle').textContent = title; $('stageNote').textContent = note; };
const mb = n => Math.round(n / 1e6);

// Every package belongs to a star, however many packages Roblox ships.
function assign(run, sizes) {
  const n = sizes.length, top = Math.max(...sizes, 1);
  run.sizes = sizes; run.total = sizes.reduce((a, b) => a + b, 0); run.got = sizes.map(() => 0); run.ok = sizes.map(() => false);
  run.members = sky.stars.map((_, k) => n >= N ? sizes.map((_, i) => i).filter(i => Math.floor(i * N / n) === k) : [Math.floor(k * n / N)]);
  sky.stars.forEach((s, k) => sky.to(s, 'mag', .15 + .85 * Math.sqrt(Math.max(...run.members[k].map(i => sizes[i])) / top), 500));
}
function update(run, i) {
  run.members.forEach((m, k) => {
    if (!m.includes(i) || sky.stars[k].done) return;
    if (m.every(x => run.ok[x])) sky.verify(k);
    else sky.progress(k, m.reduce((a, x) => a + run.got[x], 0) / m.reduce((a, x) => a + run.sizes[x], 0));
  });
  $('stageNote').textContent = `${mb(run.got.reduce((a, b) => a + b, 0))} of ${mb(run.total)} MB`;
}
// `from` is 'home', or 'boot' when a website link opened Starlite.
async function begin(options = {}, from = 'home') {
  const run = running = { repair: false, ...options };
  sky.stars.forEach(s => s.done = false);
  $('retry').hidden = true; $('cancel').hidden = false; $('cancel').textContent = 'Cancel';
  say(run.repair ? 'Checking Roblox' : 'Checking for updates');
  await saving;
  invoke('start_launch', { place: run.place ?? null, server: run.server ?? null, repair: run.repair, retry: !!run.retry }).catch(e => failed(run, String(e)));
  if (from === 'boot') return;
  shell(false); sky.darken(500);
  sky.place('stage', 800); await beat(420);
  if (running === run) { stage(true); $('cancel').focus({ focusVisible: false }); }
}
function failed(run, message) {
  if (running !== run) return;
  run.failed = true; stage(true);
  say(run.repair ? 'Couldn’t repair Roblox' : 'Couldn’t open Roblox', message);
  $('retry').hidden = false; $('cancel').hidden = false; $('cancel').textContent = 'Back'; $('retry').focus({ focusVisible: false });
  sky.darken(600);
}
listen('launch', async ({ payload: e }) => {
  const run = running; if (!run || run.failed) return;
  switch (e.kind) {
    case 'plan': assign(run, e.sizes); return say(run.repair ? 'Repairing Roblox' : e.update ? 'Updating Roblox' : 'Installing Roblox', `0 of ${mb(run.total)} MB`);
    case 'progress': run.got[e.i] = e.bytes; return update(run, e.i);
    case 'verified': run.got[e.i] = run.sizes[e.i]; run.ok[e.i] = true; return update(run, e.i);
    case 'finishing': return say(run.repair ? 'Finishing up' : 'Opening Roblox');
    case 'current':
      say('Opening Roblox');
      for (let k = 0; k < N; k++) { if (running !== run) return; sky.verify(k); if (!sky.reduced && sky.pace === 1) await wait(26); }
      return;
    case 'failed': return failed(run, e.message);
    case 'repaired': await wait(500); if (running === run) { await backHome(false); toast('Roblox repaired'); } return;
    case 'running':
      run.finishing = true; $('cancel').hidden = true; say('Roblox is open');
      if (sky.pace < 1) await wait(250);
      else if (!sky.reduced) { sky.v.sweep = 0; await sky.to(sky.v, 'sweep', 1, 700, ease.inOut); sky.v.sweep = -1; } else await wait(500);
      if (e.close) { stage(false); await wait(150); await sky.collapse(); if (running === run) invoke('quit'); }
      else if (running === run) { await backHome(false); toast('Roblox is open'); }
  }
});
async function backHome() {
  stage(false); running = null;
  sky.relight(); await sky.place('home', 650);
  if (running) return;
  sky.to(sky.v, 'con', starry(page) ? 1 : 0, 300); sky.to(sky.v, 'field', starry(page) ? 1 : .3, 300);
  await refresh(); await shell(true); (page === 'home' ? $('launch') : document.querySelector('nav [aria-current]')).focus({ focusVisible: false });
}
const cancel = () => { if (!running || running.finishing || !$('stage').classList.contains('on')) return; if (!running.failed) invoke('cancel_launch'); backHome(); };
$('launch').onclick = () => { if (!running) begin(); };
$('retry').onclick = () => begin({ ...running, failed: false, retry: true });
$('cancel').onclick = cancel;
addEventListener('keydown', e => { if (e.key === 'Escape') cancel(); });
listen('link', async () => { if (!leaving && await invoke('has_link')) begin(); });
listen('session-ended', () => refresh());

/* ---------- Graphics ---------- */
const auto = keys => Object.fromEntries(keys.map(k => [k, '']));
const pick = (keys, ...opts) => ({ keys, opts: [['Automatic', auto(keys)], ...opts] });
const R = 'FFlagDebugGraphicsPrefer', tex = n => ({ DFFlagTextureQualityOverrideEnabled: 'True', DFIntTextureQualityOverride: String(n) });
const GFX = [
  ['Renderer', 'If a game stutters or shows glitches, try another one.', pick([R + 'D3D11', R + 'Vulkan', R + 'OpenGL'], ...[['Direct3D 11', 'D3D11'], ['Vulkan', 'Vulkan'], ['OpenGL', 'OpenGL']].map(([n, k]) => [n, { ...auto([R + 'D3D11', R + 'Vulkan', R + 'OpenGL']), [R + k]: 'True' }]))],
  ['Textures', 'Lower uses less graphics memory.', pick(['DFFlagTextureQualityOverrideEnabled', 'DFIntTextureQualityOverride'], ['Low', tex(0)], ['Medium', tex(1)], ['High', tex(2)], ['Highest', tex(3)])],
  ['Edge smoothing', 'Higher looks cleaner and costs frame rate.', pick(['FIntDebugForceMSAASamples'], ...['1', '2', '4', '8'].map(n => [n === '1' ? 'Off' : n + '×', { FIntDebugForceMSAASamples: n }]))],
  ['Render quality', 'Overrides the in-game graphics slider.', pick(['DFIntDebugFRMQualityLevelOverride'], ...[['Low', 3], ['Medium', 10], ['High', 21]].map(([n, q]) => [n, { DFIntDebugFRMQualityLevelOverride: String(q) }]))],
  ['Grass', 'Turning it off can help on large maps.', pick(['FIntFRMMaxGrassDistance', 'FIntFRMMinGrassDistance'], ['Off', { FIntFRMMaxGrassDistance: '0', FIntFRMMinGrassDistance: '0' }])],
  ['Sky', 'Plain gray instead of the game’s sky.', pick(['FFlagDebugSkyGray'], ['Gray', { FFlagDebugSkyGray: 'True' }])],
  ['Voxel lighting', 'Pausing it can make some games look flat or dark.', pick(['DFFlagDebugPauseVoxelizer'], ['Paused', { DFFlagDebugPauseVoxelizer: 'True' }])],
  ['Display scaling', 'Off draws at your screen’s full resolution.', pick(['DFFlagDisableDPIScale'], ['Off', { DFFlagDisableDPIScale: 'True' }])],
];
// Which choice each preset makes, in the same order as the controls above.
const PRESETS = { speed: [0, 1, 1, 1, 1, 0, 0, 0], balanced: [0, 2, 2, 2, 0, 0, 0, 0], quality: [0, 4, 4, 3, 0, 0, 0, 0], auto: [0, 0, 0, 0, 0, 0, 0, 0] };
document.querySelectorAll('[data-preset]').forEach(b => b.onclick = () => {
  const reset = b.dataset.preset === 'auto', patch = {};
  GFX.forEach(([, , { keys, opts }], i) => keys.forEach(k => patch[k] = reset && scope !== null ? null : opts[PRESETS[b.dataset.preset][i]][1][k] ?? ''));
  setFlags(patch); graphics(); toast(reset ? 'Graphics reset' : `${b.textContent} applied`);
});
const target = () => (settings.profiles.find(p => p.id === scope) ?? settings).flags;
function setFlags(patch) {
  const t = target(), inProfile = scope !== null;
  for (const [k, v] of Object.entries(patch)) if (v === null || (v === '' && !inProfile)) delete t[k]; else t[k] = v;
  save(); showFile();
}
async function showFile() { $('fileText').textContent = await invoke('flag_file', { settings, profile: scope }); }
function graphics() {
  const list = [null, ...settings.profiles.map(p => p.id)]; if (!list.includes(scope)) scope = null;
  const prof = settings.profiles.find(p => p.id === scope), t = target();
  $('scopeNote').textContent = prof ? `Only for ${prof.name}. Anything you don’t change follows your settings for all games.` : 'Roblox limits what launchers can change. Everything here is on its allowed list.';
  $('scope').replaceChildren(...(list.length > 1 ? [segment(['All games', ...settings.profiles.map(p => p.name)], list.indexOf(scope), i => { scope = list[i]; graphics(); }, 'Settings for')] : []));
  $('controls').replaceChildren(...GFX.map(([title, note, { keys, opts }]) => {
    const all = prof ? [['Same', Object.fromEntries(keys.map(k => [k, null]))], ...opts] : opts;
    const present = keys.some(k => k in t);
    let at = all.findIndex(([, f]) => keys.every(k => prof ? (present ? f[k] !== null && (f[k] ?? '') === (t[k] ?? '') : f[k] === null) : (f[k] ?? '') === (t[k] ?? '')));
    const names = all.map(o => o[0]); if (at < 0) { names.push('Imported'); at = names.length - 1; }
    return field(title, note, segment(names, at, i => all[i] && setFlags(all[i][1]), title));
  }));
  showFile();
}
let checked;
$('flagCheck').onclick = async () => {
  $('flagUse').hidden = true;
  try {
    checked = await invoke('check_flags', { text: $('flagText').value });
    const ok = Object.entries(checked.accepted), no = checked.rejected;
    $('flagResult').replaceChildren(el('div', { className: 'result' }, el('b', { textContent: `${ok.length} accepted, ${no.length} ignored` }),
      el('ul', {}, ...ok.map(([k, v]) => el('li', {}, k, el('span', { textContent: v }))), ...no.map(r => el('li', { className: 'no' }, r.name, el('span', { textContent: r.reason }))))));
    $('flagUse').hidden = !ok.length; $('flagUse').textContent = `Use ${ok.length} accepted`;
  } catch (e) { $('flagResult').replaceChildren(el('p', { className: 'error', textContent: String(e) })); }
};
$('flagText').oninput = () => { $('flagUse').hidden = true; $('flagResult').replaceChildren(); };
$('flagUse').onclick = () => { setFlags(checked.accepted); graphics(); $('flagText').value = ''; $('flagText').oninput(); toast('Flags added'); };

/* ---------- Games ---------- */
function games() {
  $('gameList').replaceChildren(...(settings.profiles.length ? settings.profiles.map(p => {
    const n = Object.keys(p.flags).length;
    return el('li', {}, el('div', {}, p.name, el('small', { textContent: `${p.server ? 'Joins your private server' : `Place ${p.place_id}`}. ${n ? 'Has its own graphics' : 'Same graphics as all games'}` })),
      el('button', { textContent: 'Play', ariaLabel: `Play ${p.name}`, onclick: () => play(p) }),
      el('button', { textContent: 'Graphics', ariaLabel: `Graphics for ${p.name}`, onclick() { scope = p.id; show('graphics'); } }),
      ...(info.links_available ? [el('button', { textContent: 'Shortcut', ariaLabel: `Desktop shortcut for ${p.name}`, onclick: () => shortcut(p.id, `${p.name} is on your desktop`) })] : []),
      el('button', { className: 'text', textContent: 'Remove', ariaLabel: `Remove ${p.name}`, onclick() { settings.profiles = settings.profiles.filter(x => x !== p); save(); games(); toast(`${p.name} removed`); } }));
  }) : [el('li', { className: 'empty', textContent: 'No games yet. Paste a link above to add one.' })]));
}
async function shortcut(profile, done) { try { await saving; await invoke('make_shortcut', { profile }); toast(done); } catch (e) { toast(String(e)); } }
$('addGame').onsubmit = e => {
  e.preventDefault();
  const name = $('gName').value.trim(), raw = $('gPlace').value.trim(), id = raw.match(/^\d+$/)?.[0] ?? raw.match(/roblox\.com\/(?:[a-z-]+\/)?games\/(\d+)/i)?.[1], server = raw.match(/privateServerLinkCode=([\w-]+)/i)?.[1] ?? '';
  const err = !name ? 'Add a name for the game.' : /\/share|share-links/i.test(raw) ? 'Open that share link in your browser first, then copy the address it ends up at.' : !id ? 'That link doesn’t have a place ID. Copy it from the game’s page.' : settings.profiles.some(p => p.place_id === id && p.server === server) ? 'You’ve already added that game.' : '';
  $('gErr').textContent = err; if (err) return;
  settings.profiles.push({ id: 'g' + id + (server && '-' + server.slice(-8)), name, place_id: id, server, flags: {} }); save(); e.target.reset(); games();
};

/* ---------- Session ---------- */
function session() {
  const s = settings.session, sw = (k, t, n) => field(t, n, toggle(t, s[k], v => { s[k] = v; save(); }));
  $('sessionControls').replaceChildren(
    sw('close_after', 'Close Starlite once Roblox opens', 'Frees its memory. A tiny helper stays to count playtime and restore your power plan.'),
    sw('discord', 'Discord status', 'Shows “Playing Roblox” and for how long. Never which game.'),
    sw('update_ahead', 'Update after you play', 'Fetches new Roblox versions when a session ends, so your next launch doesn’t wait.'));
  $('appList').replaceChildren(...(s.apps.length ? s.apps.map(a => el('li', {}, el('div', {}, a.split(/[\\/]/).pop(), el('small', { textContent: a })),
    el('button', { className: 'text', textContent: 'Remove', onclick() { s.apps = s.apps.filter(x => x !== a); save(); session(); } }))) : [el('li', { className: 'empty', textContent: 'No apps added.' })]));
}
$('addApp').onclick = async () => { const a = await invoke('pick_app'); if (a && !settings.session.apps.includes(a)) { settings.session.apps.push(a); save(); session(); } };

/* ---------- Preferences ---------- */
function prefs() {
  $('cacheRow').hidden = !info.cache; $('cacheNote').textContent = `${mb(info.cache)} MB. Keeping them makes updates smaller and repairs faster.`;
  $('startRow').hidden = !info.links_available;
  $('robloxControls').replaceChildren(...(info.links_available ? [field('Open website launches', 'Play buttons on roblox.com use Starlite. Turning this off puts back what you had before.', toggle('Open website launches', info.links, setLinks))] : []));
  $('folder').textContent = info.root ?? ''; $('folderReset').hidden = !settings.install_dir;
  $('robloxTitle').textContent = info.version ? `Roblox ${info.version}` : 'Roblox'; $('robloxNote').textContent = info.version ? 'Repair replaces every file. Remove also gives website launches back.' : 'Not installed here yet.';
  $('repair').hidden = $('remove').hidden = !info.version; $('remove').textContent = 'Remove'; $('remove').dataset.sure = '';
}
const setFolder = async d => { settings.install_dir = d; await save(); await refresh(); preflight(); if (d) toast('The next launch installs Roblox there'); };
$('repair').onclick = () => { if (!running) begin({ repair: true }); };
$('remove').onclick = async () => {
  if (!$('remove').dataset.sure) { $('remove').dataset.sure = '1'; $('remove').textContent = 'Remove Roblox files?'; return; }
  $('remove').disabled = true;
  try { await invoke('remove_roblox'); toast('Roblox files removed'); } catch (e) { toast(String(e)); }
  $('remove').disabled = false; refresh();
};
$('folderPick').onclick = async () => { const d = await invoke('pick_folder'); if (d) setFolder(d); };
$('folderReset').onclick = () => setFolder(null);
$('codeCopy').onclick = async () => {
  const code = await invoke('export_code', { settings });
  try { await navigator.clipboard.writeText(code); toast('Setup code copied'); } catch { $('codeIn').value = code; $('codeIn').select(); toast('Press Ctrl+C to copy the code'); }
};
$('codeIn').oninput = () => $('codeResult').replaceChildren();
$('codeRead').onclick = async () => {
  try {
    await saving; const next = await invoke('import_code', { code: $('codeIn').value });
    const f = Object.keys(next.flags).length, g = next.profiles.length;
    $('codeResult').replaceChildren(el('p', { className: 'quiet', textContent: `This code has ${f} graphics flag${f === 1 ? '' : 's'} and ${g} game${g === 1 ? '' : 's'}. Using it replaces your current setup.` }),
      el('div', { className: 'row' }, el('button', { className: 'primary small', textContent: 'Replace my setup', async onclick() { settings = next; await save(); applyMotion(); applyLook(900); prefs(); $('codeIn').value = ''; $('codeResult').replaceChildren(); toast('Setup replaced'); } })));
  } catch (e) { $('codeResult').replaceChildren(el('p', { className: 'error', textContent: String(e) })); }
};

$('cacheClear').onclick = async () => { try { await invoke('clear_cache'); toast('Saved downloads cleared'); } catch (e) { toast(String(e)); } refresh(); };
$('startAdd').onclick = () => shortcut(null, 'Starlite is in your Start menu');

/* ---------- Performance ---------- */
function performancePage() {
  const p = settings.performance, sw = (o, k, t, n) => field(t, n, toggle(t, o[k], v => { o[k] = v; save(); })), levels = ['normal', 'above', 'high'];
  $('perfControls').replaceChildren(
    sw(p, 'gpu', 'Use the fastest graphics card', 'Helps on laptops and PCs with two graphics chips. Does nothing with one.'),
    sw(settings.session, 'power_plan', 'High performance power plan', 'Used while you play, then your own plan comes back. Faster plans are left alone.'),
    sw(p, 'classic_fullscreen', 'Turn off fullscreen optimizations', 'Try this if fullscreen stutters. It can make switching windows slower.'),
    field('Process priority', 'Above normal can help when other apps are busy. High can make them stutter.', segment(['Normal', 'Above normal', 'High'], levels.indexOf(p.priority), i => { p.priority = levels[i]; save(); }, 'Process priority')));
}

/* ---------- History ---------- */
const dayKey = d => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
async function historyPage() {
  const all = (await invoke('history')).filter(e => e.secs >= 60), t = info.playtime ?? { week: 0, all: 0 };
  $('chart').hidden = $('byGame').hidden = $('historyRow').hidden = !all.length;
  $('historyClear').textContent = 'Clear history'; $('historyClear').dataset.sure = '';
  $('played').textContent = all.length ? `${time(t.week)} in the last 7 days, ${time(t.all)} in total. Only this PC keeps track.` : 'Nothing here yet. Play for a minute or more through Starlite and it shows up.';
  if (!all.length) return;
  const days = Array.from({ length: 14 }, (_, i) => { const d = new Date(); d.setHours(12); d.setDate(d.getDate() - 13 + i); return { d, secs: 0 }; });
  const at = Object.fromEntries(days.map(x => [dayKey(x.d), x]));
  all.forEach(e => { const x = at[dayKey(new Date(e.start * 1000))]; if (x) x.secs += e.secs; });
  // The scale steps through round values, so its labels are always whole.
  const most = Math.max(...days.map(x => x.secs)) / 60, top = [10, 20, 30, 60, 120, 240, 360, 480, 720, 960, 1440].find(m => m >= most) ?? 1440;
  const label = m => m < 60 || m % 60 ? `${m} min` : `${m / 60} h`;
  $('chart').replaceChildren(
    ...[1, .5].map(f => { const l = el('div', { className: 'line' }, el('span', { textContent: label(top * f) })); l.style.top = `${(1 - f) * 100}%`; return l; }),
    ...days.map((x, i) => {
      const h = x.secs / 60 / top * 100, bar = el('i'), name = x.d.toLocaleDateString(undefined, { weekday: 'short', month: 'short', day: 'numeric' });
      const day = el('section', { className: 'day', tabIndex: 0, ariaLabel: `${name}: ${time(x.secs)}` }, bar, el('b', { textContent: `${name}: ${x.secs ? time(x.secs) : 'none'}` }));
      bar.style.height = x.secs ? `max(3px, ${h}%)` : '0'; day.style.setProperty('--h', `${Math.min(h, 78)}%`);
      if (i % 2 === 1) day.append(el('small', { textContent: i === 13 ? 'Today' : x.d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' }) }));
      if (!sky.reduced) bar.animate([{ transform: 'scaleY(0)' }, { transform: 'none' }], { duration: 420, delay: i * 18, easing: 'cubic-bezier(.16,1,.3,1)', fill: 'backwards' });
      return day;
    }));
  const names = {}; settings.profiles.forEach(p => names[p.place_id] ??= p.name);
  const sums = {}; all.forEach(e => { const k = e.place ? names[e.place] ?? `Place ${e.place}` : 'Roblox home'; sums[k] = (sums[k] ?? 0) + e.secs; });
  const rows = Object.entries(sums).sort((a, b) => b[1] - a[1]).slice(0, 8);
  $('byGame').replaceChildren(el('table', {}, el('thead', {}, el('tr', {}, el('th', { textContent: 'Started from' }), el('th', { textContent: 'Time' }))), el('tbody', {}, ...rows.map(([k, v]) => el('tr', {}, el('td', { textContent: k }), el('td', { textContent: time(v) }))))));
}
$('historyClear').onclick = async () => {
  if (!$('historyClear').dataset.sure) { $('historyClear').dataset.sure = '1'; $('historyClear').textContent = 'Delete all playtime?'; return; }
  try { await invoke('clear_history'); toast('History cleared'); } catch (e) { toast(String(e)); } refresh();
};

/* ---------- Look ---------- */
function look() {
  const l = settings.look, shapes = ['starlite', 'swan', 'crown', 'fox'], swatches = el('div', { className: 'swatches', role: 'radiogroup', ariaLabel: 'Star color' });
  Object.entries(COLORS).forEach(([k, [name, rgb]]) => { const s = el('label', { title: name }, el('input', { type: 'radio', name: 'color', ariaLabel: name, checked: l.color === k, onchange() { l.color = k; applyLook(); save(); } })); s.style.setProperty('--c', rgb); swatches.append(s); });
  $('lookControls').replaceChildren(
    field('Star color', 'Used across the whole app.', swatches),
    field('Constellation', 'Drawn while Roblox installs and opens.', segment(['Starlite', 'Swan', 'Crown', 'Fox'], shapes.indexOf(l.shape), i => { l.shape = shapes[i]; applyLook(900); save(); }, 'Constellation')),
    field('Animation speed', 'Quick gets out of your way sooner.', segment(['Full', 'Quick'], l.quick ? 1 : 0, i => { l.quick = !!i; applyLook(); save(); }, 'Animation speed')),
    field('Motion', osReduced.matches ? 'Your system asks for reduced motion, so Starlite uses it.' : 'Reduced replaces movement with short fades.',
      segment(['Full', 'Reduced'], settings.motion === 'reduced' ? 1 : 0, i => { settings.motion = ['full', 'reduced'][i]; applyMotion(); save(); }, 'Motion')));
}

/* ---------- Opening and closing ---------- */
async function leave() {
  if (leaving) return; leaving = true;
  invoke('cancel_launch'); stage(false);
  await Promise.race([Promise.all([saving, shell(false, 200).then(() => sky.collapse())]), wait(1500)]);
  invoke('quit');
}
$('close').onclick = leave; $('min').onclick = () => invoke('minimise'); listen('closing', leave);
osReduced.onchange = applyMotion;

[settings, info] = await Promise.all([invoke('load_settings'), invoke('status')]);
applyMotion(); applyLook(); sky.weigh([.9, .5, .6, .3, .45, .35, .8, .3, .45, .4, .3, .7, .3, .5, .35, .6, .3, .6, .4, .25, .55, .2]);
document.querySelector('nav button').setAttribute('aria-current', ''); home();
await document.fonts.ready;
const linked = await invoke('has_link');
Object.assign(sky.v, linked ? { cx: .5, cy: .4, size: .5, quiet: 0 } : { cx: .765, cy: .5, size: .56, quiet: 1 });
if (linked) { sky.stars.forEach(s => { s.amount = s.lit = 0; }); sky.links.forEach(l => l.on = 0); }
await invoke('show_window');
if (linked) { begin({}, 'boot'); sky.open(); await beat(650); if (running && !leaving) stage(true); preflight(); }
else {
  preflight(); sky.open(); await beat(780);
  if (!leaving && !running) {
    shell(true, 420);
    if (!sky.reduced) document.querySelectorAll('nav button').forEach((b, i) => b.animate([{ opacity: 0, transform: 'translateX(-10px)' }, { opacity: 1, transform: 'none' }], { duration: 480, delay: i * 55, easing: 'cubic-bezier(.16,1,.3,1)', fill: 'backwards' }));
  }
}
