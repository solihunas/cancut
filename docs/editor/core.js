// SPDX-License-Identifier: GPL-3.0-only
export const FILTERS = {
  none: 'none', vivid: 'saturate(1.4) contrast(1.12)',
  warm: 'sepia(0.23) saturate(1.2) contrast(1.04)',
  mono: 'grayscale(1) contrast(1.08)', soft: 'saturate(0.8) contrast(0.9) brightness(1.08)',
};
export function clamp(n, min, max) { return Math.min(max, Math.max(min, Number.isFinite(n) ? n : min)); }
export function clipDuration(c) { return Math.max(0, c.end - c.start) / c.speed; }
export function totalDuration(clips) { return clips.reduce((s, c) => s + clipDuration(c), 0); }
export function locate(clips, seconds) {
  if (!clips.length) return null;
  let offset = 0;
  for (let i = 0; i < clips.length; i++) {
    const duration = clipDuration(clips[i]);
    if (seconds < offset + duration || i === clips.length - 1) {
      const local = clamp(seconds - offset, 0, duration);
      return { clip: clips[i], index: i, offset, local, sourceTime: clips[i].start + local * clips[i].speed };
    }
    offset += duration;
  }
  return null;
}
export function normalizeTrim(start, end, duration, changed) {
  const gap = Math.min(0.1, duration);
  let a = clamp(start, 0, Math.max(0, duration - gap));
  let b = clamp(end, gap, duration);
  if (b - a < gap) {
    if (changed === 'start') a = Math.max(0, b - gap);
    else b = Math.min(duration, a + gap);
  }
  return { start: a, end: b };
}
export function outputDimensions(aspect, resolution, firstClip) {
  let ratio;
  if (aspect === 'original') ratio = firstClip?.width > 0 && firstClip?.height > 0 ? firstClip.width / firstClip.height : 9 / 16;
  else { const [a, b] = aspect.split(':').map(Number); ratio = a > 0 && b > 0 ? a / b : 9 / 16; }
  const short = resolution === 1080 ? 1080 : 720;
  const long = Math.round(Math.min(short * (ratio >= 1 ? ratio : 1 / ratio), 3840) / 2) * 2;
  return ratio >= 1 ? { width: long, height: short } : { width: short, height: long };
}
export function frameRect(sourceWidth, sourceHeight, width, height, fit) {
  const scale = fit === 'cover' ? Math.max(width / sourceWidth, height / sourceHeight) : Math.min(width / sourceWidth, height / sourceHeight);
  const w = sourceWidth * scale, h = sourceHeight * scale;
  return { x: (width - w) / 2, y: (height - h) / 2, width: w, height: h };
}
export function timecode(n) {
  const t = Math.max(0, Number.isFinite(n) ? n : 0);
  const cents = Math.floor(t * 100 + 0.00001);
  return `${String(Math.floor(cents / 6000)).padStart(2, '0')}:${String(Math.floor(cents / 100) % 60).padStart(2, '0')}.${String(cents % 100).padStart(2, '0')}`;
}
export function exportMime(Recorder = globalThis.MediaRecorder) {
  if (!Recorder?.isTypeSupported) return null;
  return ['video/mp4;codecs=avc1.42E01E,mp4a.40.2', 'video/mp4', 'video/webm;codecs=vp9,opus', 'video/webm;codecs=vp8,opus', 'video/webm'].find(type => Recorder.isTypeSupported(type)) || null;
}
