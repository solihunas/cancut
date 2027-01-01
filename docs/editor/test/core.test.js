import test from 'node:test';
import assert from 'node:assert/strict';
import { totalDuration, locate, normalizeTrim, outputDimensions, frameRect, exportMime, timecode } from '../core.js';
const clips = [{ start: 2, end: 8, speed: 2 }, { start: 5, end: 9, speed: 0.5 }];
test('Trimmed and speed-adjusted clips map onto one continuous output timeline', () => {
  assert.equal(totalDuration(clips), 11);
  assert.equal(locate(clips, 0).sourceTime, 2);
  assert.equal(locate(clips, 2.5).sourceTime, 7);
  assert.equal(locate(clips, 3).index, 1);
  assert.equal(locate(clips, 3).sourceTime, 5);
  assert.equal(locate(clips, 5).sourceTime, 6);
  assert.equal(locate(clips, 100).sourceTime, 9);
  assert.equal(locate([], 0), null);
});
test('Trimming cannot produce negative, inverted, or out-of-bounds source ranges', () => {
  for (const duration of [0.04, 0.1, 1, 8, 100]) for (const changed of ['start', 'end']) for (const a of [-1, 0, 0.5, 10, NaN]) for (const b of [-1, 0, 0.5, 10, NaN]) {
    const r = normalizeTrim(a, b, duration, changed);
    assert.ok(r.start >= 0); assert.ok(r.end <= duration); assert.ok(r.end > r.start);
  }
});
test('Output dimensions preserve aspect ratios and even encoder dimensions', () => {
  assert.deepEqual(outputDimensions('9:16', 720), { width: 720, height: 1280 });
  assert.deepEqual(outputDimensions('16:9', 1080), { width: 1920, height: 1080 });
  assert.deepEqual(outputDimensions('1:1', 720), { width: 720, height: 720 });
  assert.deepEqual(outputDimensions('4:5', 1080), { width: 1080, height: 1350 });
  assert.deepEqual(outputDimensions('original', 720, { width: 1920, height: 1080 }), { width: 1280, height: 720 });
});
test('Contain preserves the full image while cover fills the frame', () => {
  const contain = frameRect(1920, 1080, 720, 1280, 'contain');
  assert.equal(contain.width, 720); assert.equal(contain.height, 405); assert.equal(contain.x, 0);
  const cover = frameRect(1920, 1080, 720, 1280, 'cover');
  assert.equal(cover.height, 1280); assert.ok(cover.x < 0);
});
test('Recording format is chosen from actual browser support', () => {
  assert.equal(exportMime({ isTypeSupported: t => t === 'video/webm' }), 'video/webm');
  assert.equal(exportMime({ isTypeSupported: t => t === 'video/mp4' }), 'video/mp4');
  assert.equal(exportMime({ isTypeSupported: () => false }), null);
  assert.equal(exportMime(null), null);
});
test('Time formatting handles minute boundaries without rounded seconds overflow', () => {
  assert.equal(timecode(0), '00:00.00'); assert.equal(timecode(59.999), '00:59.99'); assert.equal(timecode(60), '01:00.00'); assert.equal(timecode(NaN), '00:00.00');
});
