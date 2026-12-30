// node scripts/qoa.mjs IN.wav OUT.qoa : packs a 16 bit WAV as QOA (qoaformat.org), which `sound/qoa.rs` reads.
import { readFileSync, writeFileSync } from 'node:fs';

const [, , from, to] = process.argv;
const wav = readFileSync(from);
if (wav.toString('latin1', 0, 4) !== 'RIFF' || wav.readUInt16LE(20) !== 1 || wav.readUInt16LE(34) !== 16) {
  throw new Error('a plain 16 bit WAV is needed');
}
const channels = wav.readUInt16LE(22);
const rate = wav.readUInt32LE(24);
const pcm = new Int16Array(wav.buffer.slice(wav.byteOffset + 44, wav.byteOffset + 44 + wav.readUInt32LE(40)));
const all = pcm.length / channels;

const SLICE = 20;
const FRAME = 256 * SLICE;
const SCALES = [1, 7, 21, 45, 84, 138, 211, 304, 421, 562, 731, 928, 1157, 1419, 1715, 2048];
const STEPS = [0.75, -0.75, 2.5, -2.5, 4.5, -4.5, 7, -7];
const away = (x) => (x < 0 ? Math.ceil(x - 0.5) : Math.floor(x + 0.5));
const BACK = SCALES.map((s) => Int32Array.from(STEPS, (q) => away(s * q)));
const PICK = [7, 7, 7, 5, 5, 3, 3, 1, 0, 0, 2, 2, 4, 4, 6, 6, 6];
const clamp = (x, a, b) => (x < a ? a : x > b ? b : x);

const lms = Array.from({ length: channels }, () => ({
  h: Int32Array.of(0, 0, 0, 0),
  w: Int32Array.of(0, 0, -(1 << 13), 1 << 14),
}));
const before = new Array(channels).fill(0);

function slice(c, start, n) {
  const l = lms[c];
  let best = Infinity;
  let codes;
  let state;
  let scale = 0;
  for (let i = 0; i < 16; i++) {
    // The last one is the likeliest, and the sooner one is good the sooner others are given up.
    const s = (i + before[c]) % 16;
    const back = BACK[s];
    let [h0, h1, h2, h3] = l.h;
    let [w0, w1, w2, w3] = l.w;
    let rank = 0;
    const q = new Uint8Array(SLICE);
    for (let k = 0; k < n; k++) {
      const x = pcm[(start + k) * channels + c];
      const guess = (Math.imul(h0, w0) + Math.imul(h1, w1) + Math.imul(h2, w2) + Math.imul(h3, w3)) >> 13;
      const v = x - guess;
      const r = v / SCALES[s];
      // To the nearest step away from zero.
      const near = clamp(away(r) || Math.sign(v), -8, 8);
      const code = PICK[near + 8];
      const got = back[code];
      const y = clamp(guess + got, -32768, 32767);
      const err = x - y;
      const heavy = Math.max(0, ((w0 * w0 + w1 * w1 + w2 * w2 + w3 * w3) / 262144 - 0x8ff) | 0);
      rank += err * err + heavy * heavy;
      if (rank > best) break;
      const d = got >> 4;
      w0 += h0 < 0 ? -d : d;
      w1 += h1 < 0 ? -d : d;
      w2 += h2 < 0 ? -d : d;
      w3 += h3 < 0 ? -d : d;
      h0 = h1;
      h1 = h2;
      h2 = h3;
      h3 = y;
      q[k] = code;
    }
    if (rank < best) {
      best = rank;
      codes = q;
      scale = s;
      state = [Int32Array.of(h0, h1, h2, h3), Int32Array.of(w0, w1, w2, w3)];
    }
  }
  [l.h, l.w] = state;
  before[c] = scale;
  let bits = BigInt(scale);
  for (const q of codes) bits = (bits << 3n) | BigInt(q);
  return bits;
}

const frames = Math.ceil(all / FRAME);
const slices = Math.ceil(all / SLICE);
const out = Buffer.alloc(8 + frames * (8 + 16 * channels) + slices * channels * 8);
let at = out.write('qoaf', 0, 'latin1');
at = out.writeUInt32BE(all, at);
for (let start = 0; start < all; start += FRAME) {
  const n = Math.min(FRAME, all - start);
  const size = 8 + 16 * channels + Math.ceil(n / SLICE) * channels * 8;
  at = out.writeUInt8(channels, at);
  at = out.writeUIntBE(rate, at, 3);
  at = out.writeUInt16BE(n, at);
  at = out.writeUInt16BE(size, at);
  for (const { h, w } of lms) {
    for (const v of h) at = out.writeInt16BE(v, at);
    for (const v of w) at = out.writeInt16BE(clamp(v, -32768, 32767), at);
  }
  for (let k = 0; k < n; k += SLICE) {
    for (let c = 0; c < channels; c++) at = out.writeBigUInt64BE(slice(c, start + k, Math.min(SLICE, n - k)), at);
  }
}
writeFileSync(to, out);
console.log(`${to}: ${(all / rate).toFixed(1)} s, ${(out.length / 1e6).toFixed(1)} MB`);
