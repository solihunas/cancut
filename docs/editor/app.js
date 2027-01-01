// SPDX-License-Identifier: GPL-3.0-only
import { FILTERS, clamp, clipDuration, totalDuration, locate, normalizeTrim, outputDimensions, frameRect, timecode, exportMime } from './core.js';

const $ = id => document.getElementById(id);
const canvas = $('preview'), ctx = canvas.getContext('2d', { alpha: false });
const state = { clips: [], selected: null, time: 0, playing: false, importing: false, exporting: false, active: null, playId: 0, seekId: 0, raf: null, frameWall: 0, demoWall: 0, demoTime: 0, segments: [], trackWidth: 600, text: '', textPosition: 'bottom', textSize: 5, textColor: '#ffffff', textBackground: true, aspect: '9:16', fit: 'contain', resolution: 720, filter: 'none', background: '#111315', recorder: null, canceled: false, chunks: [], stream: null, download: null, audio: null, audioDestination: null, wakeLock: null };
let toastTimer;
function status(message) { $('statusText').textContent = message; }
function toast(message) { $('toast').textContent = message; $('toast').hidden = false; clearTimeout(toastTimer); toastTimer = setTimeout(() => $('toast').hidden = true, 6500); }
function selectedClip() { return state.clips.find(c => c.id === state.selected); }
function icon(name) { return `<svg aria-hidden="true"><use href="#i-${name}"/></svg>`; }
function setPlayIcon() { $('playBtn').innerHTML = icon(state.playing ? 'pause' : 'play'); $('playBtn').setAttribute('aria-label', state.playing ? 'Jeda video' : 'Putar video'); }
function mediaEvent(video, event, timeout = 15000) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => { cleanup(); reject(new Error('Video terlalu lama merespons. Coba video lain atau format MP4 H.264.')); }, timeout);
    const done = () => { cleanup(); resolve(); };
    const fail = () => { cleanup(); reject(new Error('Video tidak bisa dibaca browser ini. Coba MP4 H.264 atau WebM.')); };
    const cleanup = () => { clearTimeout(timer); video.removeEventListener(event, done); video.removeEventListener('error', fail); };
    video.addEventListener(event, done, { once: true }); video.addEventListener('error', fail, { once: true });
  });
}
async function seekVideo(video, time) {
  const target = clamp(time, 0, Math.max(0, video.duration - 0.025));
  if (Math.abs(video.currentTime - target) < 0.025 && video.readyState >= 2 && !video.seeking) return;
  const ready = mediaEvent(video, 'seeked');
  video.currentTime = target;
  await ready;
}
function updateDimensions() {
  const d = outputDimensions(state.aspect, state.resolution, state.clips[0]);
  if (canvas.width !== d.width || canvas.height !== d.height) { canvas.width = d.width; canvas.height = d.height; }
  $('canvasSize').textContent = `${d.width} × ${d.height}`;
  $('ratioBadge').textContent = state.aspect === 'original' ? 'Asli' : state.aspect;
  draw();
}
function drawDemo(context, width, height, time) {
  const gradient = context.createLinearGradient(0, 0, width, height);
  gradient.addColorStop(0, '#1f244c'); gradient.addColorStop(0.55, '#6b4b85'); gradient.addColorStop(1, '#e7b99e');
  context.fillStyle = gradient; context.fillRect(0, 0, width, height);
  const size = Math.min(width, height), phase = time * 0.4;
  context.save(); context.translate(width * (0.52 + Math.sin(phase) * 0.07), height * 0.42); context.rotate(Math.sin(phase * 0.8) * 0.12);
  context.fillStyle = '#c5f66a'; context.beginPath(); context.ellipse(0, 0, size * 0.31, size * 0.41, Math.sin(phase) * 0.18, 0, Math.PI * 2); context.fill();
  context.strokeStyle = '#19243a'; context.lineWidth = size * 0.012; context.beginPath(); context.ellipse(0, 0, size * 0.19, size * 0.28, -0.35, 0, Math.PI * 2); context.stroke();
  context.fillStyle = '#f5eee0'; context.beginPath(); context.arc(size * 0.22, -size * 0.29, size * 0.12, 0, Math.PI * 2); context.fill();
  context.fillStyle = '#23304d'; context.beginPath(); context.arc(-size * 0.18, size * 0.25, size * 0.09, 0, Math.PI * 2); context.fill(); context.restore();
  context.textAlign = 'left'; context.textBaseline = 'top'; context.fillStyle = '#ffffffb3'; context.font = `500 ${size * 0.024}px sans-serif`; context.fillText('CANCUT WEB  /  IPI', width * 0.09, height * 0.07);
  context.fillStyle = '#fffaf2'; context.font = `600 ${size * 0.09}px sans-serif`; context.fillText('Buat sesuatu', width * 0.09, height * 0.71); context.fillText('yang berarti.', width * 0.09, height * 0.71 + size * 0.105);
  context.fillStyle = '#fffaf2b3'; context.font = `400 ${size * 0.03}px sans-serif`; context.fillText('Satu ide. Banyak kemungkinan.', width * 0.09, height * 0.71 + size * 0.25);
}
function wrapText(text, maxWidth) {
  const lines = [];
  for (const paragraph of text.split('\n')) {
    let line = '';
    for (const word of paragraph.split(/\s+/).filter(Boolean)) {
      if (ctx.measureText(word).width > maxWidth) {
        if (line) { lines.push(line); line = ''; }
        let part = '';
        for (const char of word) { if (part && ctx.measureText(part + char).width > maxWidth) { lines.push(part); part = ''; } part += char; }
        line = part;
      } else if (line && ctx.measureText(`${line} ${word}`).width > maxWidth) { lines.push(line); line = word; }
      else line += (line ? ' ' : '') + word;
    }
    lines.push(line);
  }
  return lines.slice(0, 7);
}
function drawText() {
  if (!state.text.trim()) return;
  const { width: w, height: h } = canvas, base = Math.min(w, h), size = base * state.textSize / 100;
  ctx.save(); ctx.font = `600 ${size}px sans-serif`; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  const lines = wrapText(state.text, w * 0.83), lineHeight = size * 1.4, blockHeight = lines.length * lineHeight;
  let center = state.textPosition === 'top' ? h * 0.15 : state.textPosition === 'center' ? h / 2 : h * 0.82;
  center = clamp(center, blockHeight / 2 + h * 0.04, h - blockHeight / 2 - h * 0.04);
  if (state.textBackground) {
    const max = Math.max(...lines.map(line => ctx.measureText(line).width), size);
    ctx.fillStyle = '#080a10b8'; ctx.beginPath();
    const args = [(w - max) / 2 - size * 0.5, center - blockHeight / 2 - size * 0.13, max + size, blockHeight + size * 0.26];
    if (ctx.roundRect) ctx.roundRect(...args, size * 0.2); else ctx.rect(...args);
    ctx.fill();
  } else { ctx.shadowColor = '#000000cc'; ctx.shadowBlur = size * 0.18; ctx.shadowOffsetY = size * 0.06; }
  ctx.fillStyle = state.textColor;
  lines.forEach((line, i) => ctx.fillText(line, w / 2, center + (i - (lines.length - 1) / 2) * lineHeight)); ctx.restore();
}
function draw() {
  const { width: w, height: h } = canvas;
  ctx.fillStyle = state.background; ctx.fillRect(0, 0, w, h);
  const hit = locate(state.clips, state.time);
  if (!hit) return;
  const clip = hit.clip;
  ctx.save(); ctx.filter = FILTERS[state.filter] || 'none';
  if (clip.kind === 'demo') drawDemo(ctx, w, h, hit.sourceTime);
  else if (clip.video.readyState >= 2) {
    const r = frameRect(clip.width, clip.height, w, h, state.fit);
    ctx.drawImage(clip.video, r.x, r.y, r.width, r.height);
  }
  ctx.restore(); drawText();
}
function updateTime() {
  const duration = totalDuration(state.clips);
  $('timeDisplay').replaceChildren(document.createTextNode(`${timecode(state.time)} `));
  const span = document.createElement('span'); span.textContent = `/ ${timecode(duration)}`; $('timeDisplay').append(span);
  $('scrubber').max = Math.max(duration, 0.01); $('scrubber').value = state.time;
  $('playhead').hidden = !state.clips.length; $('playhead').style.left = `${94 + xForTime(state.time)}px`;
  if (state.exporting && duration) { const progress = clamp(state.time / duration * 100, 0, 100); $('exportProgress').value = progress; $('exportProgressText').textContent = `${Math.floor(progress)}% · ${timecode(state.time)} / ${timecode(duration)}`; }
}
function xForTime(time) {
  if (!state.segments.length) return 0;
  const hit = locate(state.clips, time);
  const segment = state.segments[hit.index];
  return segment.x + segment.width * (hit.local / Math.max(0.001, clipDuration(hit.clip)));
}
function timeForX(x) {
  for (const seg of state.segments) if (x <= seg.x + seg.width) return seg.offset + clamp((x - seg.x) / seg.width, 0, 1) * clipDuration(seg.clip);
  return totalDuration(state.clips);
}
function renderTimeline() {
  const track = $('clipTrack'); track.replaceChildren(); state.segments = [];
  const duration = totalDuration(state.clips), scale = clamp(850 / Math.max(duration, 1), 1, 48);
  let offset = 0, x = 0;
  state.clips.forEach((clip, i) => {
    const width = Math.max(58, clipDuration(clip) * scale);
    state.segments.push({ x, width, offset, clip });
    const button = document.createElement('button'); button.className = `timeline-clip${clip.id === state.selected ? ' active' : ''}`; button.style.width = `${width}px`; button.title = `${clip.name} — ${clipDuration(clip).toFixed(1)} detik`; button.setAttribute('aria-label', `Edit klip ${i + 1}: ${clip.name}`);
    if (clip.thumbnail) { const image = document.createElement('img'); image.src = clip.thumbnail; image.alt = ''; button.append(image); }
    const strong = document.createElement('strong'); strong.textContent = clip.name;
    const small = document.createElement('small'); small.textContent = `${clipDuration(clip).toFixed(1)} dtk · ${clip.speed}×`; button.append(strong, small);
    const startAt = offset;
    button.addEventListener('click', () => { if (!state.exporting) { select(clip.id); seekTo(startAt); } });
    track.append(button); offset += clipDuration(clip); x += width + 3;
  });
  state.trackWidth = Math.max(300, x - 3);
  if (!state.clips.length) { const empty = document.createElement('span'); empty.className = 'timeline-empty'; empty.textContent = 'Klip yang kamu tambahkan akan muncul di sini.'; track.append(empty); }
  $('timeline').style.width = `${94 + state.trackWidth + 20}px`;
  $('ruler').style.width = `${state.trackWidth}px`; $('ruler').replaceChildren();
  const steps = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800];
  const step = steps.find(n => duration / n <= 10) || 3600;
  for (let second = 0; second <= duration; second += step) { const label = document.createElement('span'); label.style.left = `${xForTime(second)}px`; label.textContent = timecode(second).slice(0, 5); $('ruler').append(label); }
  $('timelineDuration').textContent = `${duration.toFixed(1).replace('.', ',')} detik`;
  renderTextTrack(); updateTime();
}
function renderTextTrack() {
  $('textTrack').replaceChildren();
  const span = document.createElement('span'); span.textContent = state.text.trim() || 'Belum ada teks';
  if (state.text.trim()) { span.className = 'text-bar'; span.style.width = `${state.trackWidth}px`; }
  $('textTrack').append(span);
}
function renderLibrary() {
  $('mediaList').replaceChildren();
  state.clips.forEach((clip, i) => {
    const button = document.createElement('button'); button.className = `media-card${clip.id === state.selected ? ' active' : ''}`; button.title = clip.name;
    const thumb = document.createElement('span'); thumb.className = 'thumb';
    if (clip.thumbnail) { const image = document.createElement('img'); image.src = clip.thumbnail; image.alt = ''; thumb.append(image); } else thumb.innerHTML = icon('film');
    const copy = document.createElement('span'); copy.className = 'media-copy';
    const strong = document.createElement('strong'); strong.textContent = clip.name;
    const small = document.createElement('small'); small.textContent = `${clip.width} × ${clip.height} · ${clipDuration(clip).toFixed(1)} dtk`;
    copy.append(strong, small); const number = document.createElement('span'); number.className = 'media-number'; number.textContent = String(i + 1).padStart(2, '0');
    button.append(thumb, copy, number); button.addEventListener('click', () => { if (!state.exporting) select(clip.id, true); }); $('mediaList').append(button);
  });
  $('mediaCount').textContent = state.clips.length; $('libraryEmpty').hidden = !!state.clips.length; $('emptyState').hidden = !!state.clips.length; $('ratioBadge').hidden = !state.clips.length;
  $('dropZone').classList.toggle('has-media', !!state.clips.length);
  updateButtons();
}
function updateButtons() {
  const hasClips = !!state.clips.length;
  $('playBtn').disabled = !hasClips || state.exporting; $('restartBtn').disabled = !hasClips || state.exporting; $('scrubber').disabled = !hasClips || state.exporting; $('exportBtn').disabled = !hasClips || state.importing || state.exporting;
  $('demoBtn').disabled = state.importing || state.exporting;
  const clip = selectedClip(), index = state.clips.indexOf(clip);
  $('clipSettings').disabled = !clip || state.exporting; $('moveLeft').disabled = index <= 0; $('moveRight').disabled = index < 0 || index >= state.clips.length - 1;
}
function select(id, seek = false) {
  state.selected = id; const clip = selectedClip();
  $('selectedName').textContent = clip ? clip.name : 'Pilih klip untuk mengedit';
  if (clip) { $('trimStart').value = clip.start.toFixed(2); $('trimEnd').value = clip.end.toFixed(2); $('trimStart').max = clip.duration; $('trimEnd').max = clip.duration; $('speed').value = String(clip.speed); $('volume').value = clip.volume; $('volumeValue').textContent = `${Math.round(clip.volume * 100)}%`; }
  renderLibrary(); renderTimeline();
  if (seek && clip) { const index = state.clips.indexOf(clip); seekTo(state.clips.slice(0, index).reduce((sum, c) => sum + clipDuration(c), 0)); }
}
function pausePlayback() {
  state.playId++; state.playing = false; cancelAnimationFrame(state.raf); state.clips.forEach(c => c.video?.pause()); setPlayIcon();
}
async function seekTo(time) {
  if (state.exporting) return;
  pausePlayback(); const token = ++state.seekId;
  state.time = clamp(time, 0, totalDuration(state.clips)); const hit = locate(state.clips, state.time);
  updateTime();
  if (hit?.clip.kind === 'video') {
    try { await seekVideo(hit.clip.video, hit.sourceTime); } catch (error) { if (token === state.seekId) toast(error.message); }
  }
  if (token === state.seekId) { draw(); updateTime(); }
}
async function activate(hit) {
  const clip = hit.clip;
  state.clips.forEach(c => { if (c !== clip) c.video?.pause(); });
  state.active = clip.id; state.demoTime = hit.offset + hit.local; state.demoWall = performance.now();
  if (clip.kind === 'video') { await seekVideo(clip.video, hit.sourceTime); clip.video.playbackRate = clip.speed; clip.video.volume = clip.gain ? 1 : clip.volume; if (clip.gain) clip.gain.gain.value = clip.volume; await clip.video.play(); }
  state.demoTime = hit.offset + hit.local; state.demoWall = performance.now();
  state.lastProgressWall = performance.now(); state.lastProgressTime = state.time;
}
async function startPlayback() {
  if (!state.clips.length) return;
  pausePlayback(); state.seekId++;
  const duration = totalDuration(state.clips);
  if (state.time >= duration - 0.02) state.time = 0;
  state.playing = true; const token = ++state.playId; setPlayIcon();
  try {
    if (state.audio?.state === 'suspended') await state.audio.resume();
    await activate(locate(state.clips, state.time));
    if (token !== state.playId) { state.clips.forEach(c => c.video?.pause()); return; }
    draw(); updateTime(); state.raf = requestAnimationFrame(now => tick(now, token));
  } catch (error) { if (token === state.playId) playbackError(error); }
}
function playbackError(error) {
  pausePlayback(); toast(error.message || 'Pemutaran gagal. Coba video lain.'); status('Pemutaran terhenti.');
  if (state.exporting) abortExport(error.message || 'Ekspor terhenti.');
}
async function tick(now, token) {
  if (!state.playing || token !== state.playId) return;
  const hit = locate(state.clips, state.time), clip = hit.clip;
  if (clip.kind === 'demo') state.time = state.demoTime + (now - state.demoWall) / 1000;
  else state.time = hit.offset + clamp((clip.video.currentTime - clip.start) / clip.speed, 0, clipDuration(clip));
  const end = hit.offset + clipDuration(clip), atBoundary = state.time >= end - 0.025 || (clip.video?.ended ?? false);
  if (atBoundary) {
    state.time = end; draw(); updateTime();
    if (hit.index === state.clips.length - 1) { pausePlayback(); state.time = totalDuration(state.clips); updateTime(); if (state.exporting) finishExport(); return; }
    const next = locate(state.clips, end + 0.00001);
    state.time = end;
    try { await activate(next); } catch (error) { if (token === state.playId) playbackError(error); return; }
    if (token !== state.playId) return;
  }
  if (state.time > state.lastProgressTime + 0.02) { state.lastProgressTime = state.time; state.lastProgressWall = now; }
  if (now - state.lastProgressWall > 30000) { playbackError(new Error('Video berhenti merespons. Ekspor dibatalkan agar hasilnya tidak rusak.')); return; }
  if (now - state.frameWall > 1000 / 30) { draw(); updateTime(); state.frameWall = now; }
  state.raf = requestAnimationFrame(nextNow => tick(nextNow, token));
}
async function importFiles(files) {
  if (state.exporting || state.importing) return;
  const videos = Array.from(files).filter(f => f.type.startsWith('video/') || /\.(mp4|webm|mov|m4v|mkv|avi)$/i.test(f.name));
  if (!videos.length) { toast('Pilih berkas video, misalnya MP4, MOV, atau WebM.'); return; }
  if (videos.length > 30 || state.clips.length + videos.length > 30) { toast('Versi awal mendukung maksimal 30 klip dalam satu proyek.'); return; }
  state.importing = true; pausePlayback(); updateButtons(); let added = 0, last;
  for (const file of videos) {
    status(`Membaca ${file.name}…`);
    const url = URL.createObjectURL(file), video = document.createElement('video');
    video.preload = 'auto'; video.playsInline = true; video.setAttribute('playsinline', ''); video.setAttribute('webkit-playsinline', ''); video.style.display = 'none'; document.body.append(video);
    try {
      const metadata = mediaEvent(video, 'loadedmetadata', 25000); video.src = url; video.load(); await metadata;
      if (!Number.isFinite(video.duration) || video.duration <= 0 || !video.videoWidth || !video.videoHeight) throw new Error(`${file.name}: durasi atau gambar video tidak dapat dibaca.`);
      const clip = { id: crypto.randomUUID(), name: file.name, kind: 'video', video, url, duration: video.duration, start: 0, end: video.duration, speed: 1, volume: 1, width: video.videoWidth, height: video.videoHeight, thumbnail: null };
      await seekVideo(video, Math.min(0.1, video.duration / 2));
      const thumb = document.createElement('canvas'); thumb.width = 160; thumb.height = 100;
      const r = frameRect(clip.width, clip.height, 160, 100, 'cover'); thumb.getContext('2d').drawImage(video, r.x, r.y, r.width, r.height); clip.thumbnail = thumb.toDataURL('image/jpeg', 0.6);
      state.clips.push(clip); last = clip; added++;
    } catch (error) { video.pause(); video.removeAttribute('src'); video.load(); video.remove(); URL.revokeObjectURL(url); toast(`${file.name}: ${error.message}`); }
  }
  state.importing = false; updateDimensions();
  if (last) select(last.id, true); else renderLibrary();
  $('fileInput').value = ''; status(added ? `${added} video ditambahkan. Pilih klip untuk mulai mengedit.` : 'Video belum berhasil dibaca. Coba format lain.');
}
function addDemo() {
  if (state.importing || state.exporting) return;
  if (state.clips.length >= 30) { toast('Maksimal 30 klip dalam satu proyek.'); return; }
  const thumb = document.createElement('canvas'); thumb.width = 160; thumb.height = 100; drawDemo(thumb.getContext('2d'), 160, 100, 0);
  const clip = { id: crypto.randomUUID(), name: 'Cerita pertamamu · Contoh', kind: 'demo', duration: 8, start: 0, end: 8, speed: 1, volume: 0, width: 720, height: 1280, thumbnail: thumb.toDataURL('image/jpeg', 0.7) };
  state.clips.push(clip); updateDimensions(); select(clip.id, true); status('Contoh tanpa suara ditambahkan. Coba potong, tambah teks, atau ekspor.');
}
function updateTrim(changed) {
  const clip = selectedClip(); if (!clip) return;
  pausePlayback(); Object.assign(clip, normalizeTrim(Number($('trimStart').value), Number($('trimEnd').value), clip.duration, changed));
  select(clip.id, true); status(`Bagian ${clip.start.toFixed(2)}–${clip.end.toFixed(2)} detik digunakan.`);
}
function removeSelected() {
  const clip = selectedClip(); if (!clip) return;
  pausePlayback(); const index = state.clips.indexOf(clip); state.clips.splice(index, 1);
  if (clip.video) { clip.video.pause(); clip.source?.disconnect(); clip.gain?.disconnect(); clip.video.removeAttribute('src'); clip.video.load(); clip.video.remove(); URL.revokeObjectURL(clip.url); }
  state.time = 0; updateDimensions(); select(state.clips[Math.min(index, state.clips.length - 1)]?.id ?? null, true); draw(); status('Klip dihapus dari proyek. Berkas aslinya tetap tersimpan.');
}
function moveSelected(direction) {
  const index = state.clips.findIndex(c => c.id === state.selected), next = index + direction;
  if (index < 0 || next < 0 || next >= state.clips.length) return;
  pausePlayback(); [state.clips[index], state.clips[next]] = [state.clips[next], state.clips[index]]; updateDimensions(); select(state.selected, true); status('Urutan klip diperbarui.');
}
async function prepareAudio() {
  if (!state.clips.some(c => c.kind === 'video')) return;
  if (!state.audio) { const Audio = window.AudioContext || window.webkitAudioContext; if (!Audio) throw new Error('Browser ini belum mendukung pengolahan audio. Coba Chrome atau Edge terbaru.'); state.audio = new Audio(); state.audioDestination = state.audio.createMediaStreamDestination(); }
  await state.audio.resume();
  for (const clip of state.clips.filter(c => c.kind === 'video')) {
    if (!clip.source) { clip.source = state.audio.createMediaElementSource(clip.video); clip.gain = state.audio.createGain(); clip.source.connect(clip.gain); clip.gain.connect(state.audio.destination); clip.gain.connect(state.audioDestination); }
    clip.video.volume = 1; clip.gain.gain.value = clip.volume;
  }
}
function showExport() {
  if (!state.clips.length || state.importing || state.exporting) return;
  pausePlayback(); const mime = exportMime();
  if (!mime || !canvas.captureStream) { toast('Ekspor video belum didukung browser ini. Buka link di Chrome atau Edge terbaru.'); return; }
  if (state.download) { URL.revokeObjectURL(state.download); state.download = null; }
  $('exportTitle').textContent = 'Siapkan videomu'; $('exportDescription').textContent = 'Hasil edit akan disimpan tanpa watermark.';
  $('exportResolution').textContent = `${canvas.width} × ${canvas.height}`; $('exportDuration').textContent = timecode(totalDuration(state.clips)); $('exportFormat').textContent = mime.startsWith('video/mp4') ? 'MP4' : 'WebM';
  $('startExport').hidden = false; $('startExport').disabled = false; $('cancelExport').hidden = true; $('downloadLink').hidden = true; $('exportProgress').hidden = true; $('exportProgressText').hidden = true; $('exportDialog').showModal();
}
async function beginExport() {
  if (state.exporting) return;
  $('startExport').disabled = true; pausePlayback();
  try {
    await prepareAudio(); state.time = 0;
    const hit = locate(state.clips, 0); if (hit.clip.kind === 'video') await seekVideo(hit.clip.video, hit.sourceTime); draw();
    state.stream = canvas.captureStream(30);
    if (state.audioDestination) state.audioDestination.stream.getAudioTracks().forEach(track => state.stream.addTrack(track.clone()));
    const mime = exportMime(), bitrate = state.resolution === 1080 ? 8000000 : 4500000;
    state.recorder = new MediaRecorder(state.stream, { mimeType: mime, videoBitsPerSecond: bitrate, audioBitsPerSecond: 160000 }); state.chunks = []; state.canceled = false; state.exportError = null;
    state.recorder.ondataavailable = event => { if (event.data.size) state.chunks.push(event.data); };
    state.recorder.onerror = () => abortExport('Browser gagal merekam video. Coba 720p atau video yang lebih pendek.');
    state.recorder.onstop = () => exportStopped(state.recorder.mimeType || mime);
    state.exporting = true; document.body.classList.add('exporting'); document.querySelector('.editor').inert = true; document.querySelector('.topbar').inert = true; updateButtons();
    $('exportTitle').textContent = 'Videomu sedang dibuat'; $('exportDescription').textContent = 'Tetap di tab ini sampai proses selesai.';
    $('exportProgress').hidden = false; $('exportProgress').value = 0; $('exportProgressText').hidden = false; $('exportProgressText').textContent = 'Menyiapkan pemutaran…'; $('startExport').hidden = true; $('cancelExport').hidden = false;
    $('exportDialog').querySelector('.dialog-close-form button').disabled = true;
    if (navigator.wakeLock) { try { state.wakeLock = await navigator.wakeLock.request('screen'); } catch { /* Best effort; the tab must remain visible. */ } }
    state.recorder.start(1000); status('Ekspor berlangsung. Biarkan tab ini tetap terbuka.'); await startPlayback();
  } catch (error) { if (state.exporting) abortExport(error.message); else { cleanupExport(); toast(error.message || 'Ekspor tidak dapat dimulai.'); $('startExport').disabled = false; } }
}
function finishExport() { if (state.recorder?.state !== 'inactive') state.recorder.stop(); }
function abortExport(message = 'Ekspor dibatalkan.') {
  state.canceled = true; state.exportError = message; pausePlayback();
  if (state.recorder && state.recorder.state !== 'inactive') state.recorder.stop(); else { cleanupExport(); $('exportTitle').textContent = 'Ekspor terhenti'; $('exportDescription').textContent = message; $('startExport').hidden = false; $('startExport').disabled = false; }
}
function cleanupExport() {
  state.exporting = false; document.body.classList.remove('exporting'); document.querySelector('.editor').inert = false; document.querySelector('.topbar').inert = false;
  state.stream?.getTracks().forEach(track => track.stop()); state.stream = null;
  state.wakeLock?.release().catch(() => {}); state.wakeLock = null;
  $('exportDialog').querySelector('.dialog-close-form button').disabled = false; $('cancelExport').hidden = true; updateButtons();
}
function exportStopped(mime) {
  cleanupExport();
  if (state.canceled) { state.chunks = []; $('exportTitle').textContent = 'Ekspor terhenti'; $('exportDescription').textContent = state.exportError || 'Ekspor dibatalkan.'; $('startExport').hidden = false; $('startExport').disabled = false; $('exportProgress').hidden = true; $('exportProgressText').hidden = true; status('Ekspor terhenti. Proyek tetap bisa diedit.'); return; }
  const blob = new Blob(state.chunks, { type: mime }); state.chunks = [];
  if (!blob.size) { $('exportTitle').textContent = 'Ekspor belum berhasil'; $('exportDescription').textContent = 'Browser menghasilkan berkas kosong. Coba lagi dengan 720p.'; $('startExport').hidden = false; $('startExport').disabled = false; return; }
  const ext = mime.startsWith('video/mp4') ? 'mp4' : 'webm'; state.download = URL.createObjectURL(blob);
  const filename = ($('projectName').value.trim() || 'CanCut-IPI').replace(/[^\p{L}\p{N}\s_-]/gu, '').slice(0, 70) || 'CanCut-IPI';
  $('downloadLink').href = state.download; $('downloadLink').download = `${filename}.${ext}`; $('downloadLink').hidden = false;
  $('downloadLink').textContent = `Simpan video .${ext} · ${(blob.size / 1048576).toFixed(1)} MB`;
  $('exportTitle').textContent = 'Videomu siap.'; $('exportDescription').textContent = 'Klik Simpan video untuk mengunduh hasilnya.'; $('exportProgress').value = 100; $('exportProgressText').textContent = 'Selesai · Tanpa watermark'; $('exportFormat').textContent = ext.toUpperCase(); status('Ekspor selesai. Simpan video sebelum menutup tab.');
}

$('fileInput').addEventListener('change', event => importFiles(event.target.files));
for (const id of ['emptyImport', 'addMoreBtn']) $(id).addEventListener('click', () => { if (!state.exporting && !state.importing) $('fileInput').click(); });
$('demoBtn').addEventListener('click', addDemo);
$('playBtn').addEventListener('click', () => { if (state.exporting) return; if (state.playing) pausePlayback(); else startPlayback(); });
$('restartBtn').addEventListener('click', () => seekTo(0));
$('scrubber').addEventListener('input', event => seekTo(Number(event.target.value)));
$('ruler').addEventListener('click', event => { if (!state.exporting) seekTo(timeForX(event.clientX - $('ruler').getBoundingClientRect().left)); });
$('trimStart').addEventListener('change', () => updateTrim('start')); $('trimEnd').addEventListener('change', () => updateTrim('end'));
$('speed').addEventListener('change', event => { const clip = selectedClip(); if (!clip) return; pausePlayback(); clip.speed = Number(event.target.value); select(clip.id, true); });
$('volume').addEventListener('input', event => { const clip = selectedClip(); if (!clip) return; clip.volume = Number(event.target.value); if (clip.gain) clip.gain.gain.value = clip.volume; else if (clip.video) clip.video.volume = clip.volume; $('volumeValue').textContent = `${Math.round(clip.volume * 100)}%`; });
$('removeClip').addEventListener('click', removeSelected); $('moveLeft').addEventListener('click', () => moveSelected(-1)); $('moveRight').addEventListener('click', () => moveSelected(1));
for (const button of document.querySelectorAll('[data-tab]')) button.addEventListener('click', () => { for (const tab of document.querySelectorAll('[data-tab]')) { const active = tab === button; tab.classList.toggle('active', active); tab.setAttribute('aria-selected', String(active)); $(`pane-${tab.dataset.tab}`).hidden = !active; } });
$('overlayText').addEventListener('input', event => { state.text = event.target.value; draw(); renderTextTrack(); });
for (const [id, key] of [['textPosition', 'textPosition'], ['textColor', 'textColor'], ['filter', 'filter'], ['backgroundColor', 'background'], ['fit', 'fit']]) $(id).addEventListener('input', event => { state[key] = event.target.value; draw(); });
$('textBackground').addEventListener('change', event => { state.textBackground = event.target.checked; draw(); });
$('textSize').addEventListener('input', event => { state.textSize = Number(event.target.value); $('textSizeValue').textContent = `${state.textSize}%`; draw(); });
for (const id of ['aspect', 'resolution']) $(id).addEventListener('change', event => { pausePlayback(); state[id] = id === 'resolution' ? Number(event.target.value) : event.target.value; updateDimensions(); });
$('exportBtn').addEventListener('click', showExport); $('startExport').addEventListener('click', beginExport); $('cancelExport').addEventListener('click', () => abortExport());
$('exportDialog').addEventListener('cancel', event => { if (state.exporting) { event.preventDefault(); abortExport(); } });
$('aboutBtn').addEventListener('click', () => $('aboutDialog').showModal());
// The footer is also an accessible entry point on narrow screens.
const aboutLink = document.createElement('button'); aboutLink.textContent = 'Tentang'; aboutLink.className = 'footer-about'; aboutLink.addEventListener('click', () => $('aboutDialog').showModal()); $('statusText').parentElement.lastElementChild.append(' · ', aboutLink);
let dragDepth = 0;
document.addEventListener('dragover', event => { if (Array.from(event.dataTransfer?.types || []).includes('Files')) event.preventDefault(); });
document.addEventListener('drop', event => { if (event.dataTransfer?.files.length) { event.preventDefault(); dragDepth = 0; $('dragOverlay').hidden = true; importFiles(event.dataTransfer.files); } });
$('dropZone').addEventListener('dragenter', event => { if (Array.from(event.dataTransfer?.types || []).includes('Files')) { event.preventDefault(); dragDepth++; $('dragOverlay').hidden = false; } });
$('dropZone').addEventListener('dragleave', event => { event.preventDefault(); dragDepth--; if (dragDepth <= 0) { dragDepth = 0; $('dragOverlay').hidden = true; } });
document.addEventListener('keydown', event => { if (event.code === 'Space' && !state.exporting && state.clips.length && !['INPUT', 'TEXTAREA', 'SELECT', 'BUTTON'].includes(document.activeElement.tagName) && !$('exportDialog').open && !$('aboutDialog').open) { event.preventDefault(); state.playing ? pausePlayback() : startPlayback(); } });
document.addEventListener('visibilitychange', () => { if (document.hidden && state.exporting) abortExport('Tab berpindah atau layar terkunci. Ekspor dihentikan agar hasilnya tidak kehilangan gambar. Buka tab ini dan coba lagi.'); else if (document.hidden && state.playing) pausePlayback(); });
window.addEventListener('beforeunload', event => { if (state.clips.length) { event.preventDefault(); event.returnValue = ''; } });
updateDimensions(); renderLibrary(); renderTimeline();
