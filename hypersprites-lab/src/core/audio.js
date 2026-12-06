/**
 * 100% Free Pure-Node 16-bit PCM WAV Synthesizer for Game SFX & Looping BGM.
 * Zero external dependencies — generates deterministic game-ready .wav Buffers.
 */

const SAMPLE_RATE = 44100;

function seededNoise(i) {
  let x = Math.imul(i ^ 0x9e3779b9, 0x85ebca6b);
  x = Math.imul(x ^ (x >>> 13), 0xc2b2ae35);
  return (((x ^ (x >>> 16)) >>> 0) / 4294967296) * 2 - 1;
}

export function encodeWAV(samples, sampleRate = SAMPLE_RATE) {
  const numSamples = samples.length;
  const dataSize = numSamples * 2;
  const buf = Buffer.alloc(44 + dataSize);

  buf.write('RIFF', 0);
  buf.writeUInt32LE(36 + dataSize, 4);
  buf.write('WAVE', 8);
  buf.write('fmt ', 12);
  buf.writeUInt32LE(16, 16); // PCM chunk size
  buf.writeUInt16LE(1, 20);  // PCM format
  buf.writeUInt16LE(1, 22);  // Mono
  buf.writeUInt32LE(sampleRate, 24);
  buf.writeUInt32LE(sampleRate * 2, 28);
  buf.writeUInt16LE(2, 32);  // Block align
  buf.writeUInt16LE(16, 34); // Bits per sample
  buf.write('data', 36);
  buf.writeUInt32LE(dataSize, 40);

  for (let i = 0; i < numSamples; i++) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    buf.writeInt16LE(Math.round(s * 32767), 44 + i * 2);
  }
  return buf;
}

function osc(wave, phase) {
  const p = phase - Math.floor(phase);
  if (wave === 'square') return p < 0.5 ? 1 : -1;
  if (wave === 'pulse25') return p < 0.25 ? 1 : -1;
  if (wave === 'saw') return 2 * p - 1;
  if (wave === 'triangle') return 1 - 4 * Math.abs(p - 0.5);
  return Math.sin(p * Math.PI * 2);
}

/**
 * Generate a classic game SFX preset ('jump', 'coin', 'sword_slash', 'hit', 'explosion', 'level_up').
 */
export function generateSFX(preset = 'coin') {
  const configs = {
    coin: { dur: 0.35 },
    jump: { dur: 0.24 },
    sword_slash: { dur: 0.22 },
    hit: { dur: 0.18 },
    explosion: { dur: 0.55 },
    level_up: { dur: 0.65 },
  };
  const cfg = configs[preset] || configs.coin;
  const n = Math.floor(SAMPLE_RATE * cfg.dur);
  const out = new Float32Array(n);
  let phase = 0;

  for (let i = 0; i < n; i++) {
    const t = i / SAMPLE_RATE;
    const u = i / n;
    let val = 0;

    if (preset === 'coin') {
      const freq = t < 0.08 ? 987.77 : 1318.51; // B5 -> E6
      phase += freq / SAMPLE_RATE;
      const env = Math.exp(-u * 5.5);
      val = (osc('pulse25', phase) * 0.65 + osc('triangle', phase * 2) * 0.35) * env * 0.6;
    } else if (preset === 'jump') {
      const freq = 220 + 520 * Math.pow(u, 0.7);
      phase += freq / SAMPLE_RATE;
      const env = (1 - u) * Math.min(1, u * 25);
      val = osc('square', phase) * env * 0.45;
    } else if (preset === 'sword_slash') {
      const freq = 900 * Math.exp(-u * 6) + 120;
      phase += freq / SAMPLE_RATE;
      const env = Math.sin(Math.min(1, u * 4) * Math.PI * 0.5) * Math.exp(-u * 7);
      val = (seededNoise(i) * 0.55 + osc('saw', phase) * 0.45) * env * 0.7;
    } else if (preset === 'hit') {
      const freq = 180 * Math.exp(-u * 10) + 45;
      phase += freq / SAMPLE_RATE;
      const env = Math.exp(-u * 11);
      val = (osc('triangle', phase) * 0.6 + seededNoise(i) * 0.5) * env * 0.8;
    } else if (preset === 'explosion') {
      const freq = 95 * Math.exp(-u * 4.5) + 28;
      phase += freq / SAMPLE_RATE;
      const env = Math.exp(-u * 4.2);
      // Simple low-pass roughness via stepped noise
      const nIdx = Math.floor(i / 6);
      val = (seededNoise(nIdx) * 0.7 + osc('saw', phase) * 0.3) * env * 0.85;
    } else if (preset === 'level_up') {
      const notes = [523.25, 659.25, 783.99, 1046.5]; // C5 E5 G5 C6
      const idx = Math.min(notes.length - 1, Math.floor(u * notes.length));
      phase += notes[idx] / SAMPLE_RATE;
      const env = Math.exp(-(u * notes.length - idx) * 2.5) * (1 - u * 0.3);
      val = (osc('pulse25', phase) * 0.55 + osc('triangle', phase * 0.5) * 0.45) * env * 0.55;
    }

    out[i] = val;
  }

  return { preset, sampleRate: SAMPLE_RATE, durationSec: cfg.dur, samples: out, wav: encodeWAV(out) };
}

/**
 * Generate a looping 16-bit Adventure Chiptune BGM track (melody + bass + percussion).
 */
export function generateChiptuneLoop({ bpm = 128, bars = 2 } = {}) {
  const stepSec = 60 / bpm / 4; // 16th note
  const totalSteps = bars * 16;
  const totalSamples = Math.floor(totalSteps * stepSec * SAMPLE_RATE);
  const out = new Float32Array(totalSamples);

  const midiToHz = (m) => 440 * Math.pow(2, (m - 69) / 12);
  // Upbeat C-major / A-minor RPG overworld riff (MIDI notes, 0 = rest)
  const melody = [
    72, 0, 76, 79, 84, 0, 79, 76, 74, 0, 77, 81, 79, 0, 76, 0,
    72, 0, 76, 79, 86, 0, 84, 79, 81, 0, 79, 76, 72, 0, 0,  0,
  ];
  const bass = [
    48, 0, 48, 0, 55, 0, 55, 0, 53, 0, 53, 0, 55, 0, 43, 0,
    45, 0, 45, 0, 52, 0, 52, 0, 53, 0, 55, 0, 48, 0, 48, 0,
  ];

  let mPhase = 0;
  let bPhase = 0;

  for (let i = 0; i < totalSamples; i++) {
    const t = i / SAMPLE_RATE;
    const stepIdx = Math.floor(t / stepSec) % totalSteps;
    const stepPos = (t / stepSec) - Math.floor(t / stepSec);

    let mix = 0;

    // Lead melody (25% pulse wave)
    const mNote = melody[stepIdx % melody.length];
    if (mNote > 0) {
      mPhase += midiToHz(mNote) / SAMPLE_RATE;
      const env = Math.exp(-stepPos * 3.8);
      mix += osc('pulse25', mPhase) * env * 0.24;
    }

    // Bassline (triangle wave)
    const bNote = bass[stepIdx % bass.length];
    if (bNote > 0) {
      bPhase += midiToHz(bNote) / SAMPLE_RATE;
      const env = Math.exp(-stepPos * 2.5);
      mix += osc('triangle', bPhase) * env * 0.34;
    }

    // Kick on steps 0, 8; Snare on 4, 12; Hi-hat on odd steps
    const beat16 = stepIdx % 16;
    if (beat16 === 0 || beat16 === 8) {
      const kEnv = Math.exp(-stepPos * 18);
      mix += Math.sin(stepPos * 95 * Math.exp(-stepPos * 6)) * kEnv * 0.32;
    } else if (beat16 === 4 || beat16 === 12) {
      const sEnv = Math.exp(-stepPos * 16);
      mix += seededNoise(i) * sEnv * 0.22;
    } else if (beat16 % 2 === 1) {
      const hEnv = Math.exp(-stepPos * 30);
      mix += seededNoise(i) * hEnv * 0.08;
    }

    out[i] = Math.max(-0.95, Math.min(0.95, mix));
  }

  return { bpm, bars, sampleRate: SAMPLE_RATE, durationSec: totalSamples / SAMPLE_RATE, samples: out, wav: encodeWAV(out) };
}
