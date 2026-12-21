import { storage } from './storage.js';

function clampVol(v, fallback = 0.8) {
  const n = Number(v);
  if (!Number.isFinite(n)) return fallback;
  return Math.max(0, Math.min(1, n));
}

export class PinballAudio {
  constructor() {
    this.ctx = null;
    this.masterGain = null;
    this.muted = storage.get('muted', false) === true;
    this.volume = clampVol(storage.get('volume', 0.8), 0.8);
  }

  unlock() {
    if (this.ctx) {
      if (this.ctx.state === 'suspended') this.ctx.resume().catch(() => {});
      return;
    }
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return;
    try {
      this.ctx = new AC();
      this.masterGain = this.ctx.createGain();
      this.masterGain.gain.value = this.muted ? 0 : this.volume;
      this.masterGain.connect(this.ctx.destination);
    } catch (_) {}
  }

  _syncGain() {
    if (!this.ctx || !this.masterGain) return;
    const target = this.muted ? 0 : this.volume;
    this.masterGain.gain.setTargetAtTime(target, this.ctx.currentTime, 0.015);
  }

  setMuted(m) {
    this.muted = !!m;
    storage.set('muted', this.muted);
    this._syncGain();
  }

  setVolume(v) {
    this.volume = clampVol(v, this.volume);
    storage.set('volume', this.volume);
    this._syncGain();
  }

  playBatch(list) {
    if (this.muted || this.volume <= 0 || !this.ctx || !list || !list.length) return;
    for (const ev of list) {
      this._trigger(ev.k, ev.p || 0, ev.g || 1);
    }
  }

  _tone(freq, freqEnd, dur, type, gainVal, pan) {
    const ctx = this.ctx;
    const out = this.masterGain || ctx.destination;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, now);
    if (freqEnd !== freq) {
      osc.frequency.exponentialRampToValueAtTime(Math.max(25, freqEnd), now + dur);
    }
    g.gain.setValueAtTime(Math.max(0.0001, gainVal), now);
    g.gain.exponentialRampToValueAtTime(0.0001, now + dur);

    if (ctx.createStereoPanner) {
      const sp = ctx.createStereoPanner();
      sp.pan.value = Math.max(-1, Math.min(1, pan));
      osc.connect(g).connect(sp).connect(out);
    } else {
      osc.connect(g).connect(out);
    }
    osc.start(now);
    osc.stop(now + dur + 0.01);
  }

  _noise(dur, gainVal, filterFreq, pan) {
    const ctx = this.ctx;
    const out = this.masterGain || ctx.destination;
    const now = ctx.currentTime;
    const len = Math.max(1, Math.floor(ctx.sampleRate * dur));
    const buf = ctx.createBuffer(1, len, ctx.sampleRate);
    const data = buf.getChannelData(0);
    for (let i = 0; i < len; i++) data[i] = Math.random() * 2 - 1;
    const src = ctx.createBufferSource();
    src.buffer = buf;
    const flt = ctx.createBiquadFilter();
    flt.type = 'bandpass';
    flt.frequency.value = filterFreq;
    const g = ctx.createGain();
    g.gain.setValueAtTime(gainVal, now);
    g.gain.exponentialRampToValueAtTime(0.0001, now + dur);
    if (ctx.createStereoPanner) {
      const sp = ctx.createStereoPanner();
      sp.pan.value = pan;
      src.connect(flt).connect(g).connect(sp).connect(out);
    } else {
      src.connect(flt).connect(g).connect(out);
    }
    src.start(now);
  }

  _trigger(kind, pan, gain) {
    const gv = 0.14 * gain;
    switch (kind) {
      case 'FlipperUp': this._tone(210, 95, 0.055, 'triangle', gv * 0.9, pan); this._noise(0.025, gv * 0.4, 900, pan); break;
      case 'FlipperDown': this._tone(120, 60, 0.04, 'triangle', gv * 0.45, pan); break;
      case 'BumperPop': this._tone(340, 120, 0.09, 'square', gv * 0.75, pan); this._noise(0.04, gv * 0.55, 1600, pan); break;
      case 'SlingKick': this._tone(260, 100, 0.075, 'sawtooth', gv * 0.65, pan); break;
      case 'TargetHit': this._tone(680, 420, 0.07, 'triangle', gv * 0.7, pan); break;
      case 'BankComplete': this._tone(523, 784, 0.24, 'triangle', gv, 0); break;
      case 'ChimeLow': this._tone(440, 440, 0.26, 'sine', gv * 0.85, pan); break;
      case 'ChimeMid': this._tone(659, 659, 0.28, 'sine', gv * 0.9, pan); break;
      case 'ChimeHigh': this._tone(880, 880, 0.30, 'sine', gv, pan); break;
      case 'SpinnerTick': this._tone(1450, 900, 0.022, 'square', gv * 0.28, pan); break;
      case 'RampWhoosh': this._noise(0.32, gv * 0.75, 1200, pan); break;
      case 'RampReject': this._tone(190, 90, 0.12, 'sawtooth', gv * 0.5, pan); break;
      case 'LockChime': this._tone(587, 880, 0.35, 'sine', gv, pan); break;
      case 'MultiballFanfare':
        this._tone(523, 523, 0.18, 'sawtooth', gv * 0.7, -0.3);
        setTimeout(() => this._tone(659, 659, 0.18, 'sawtooth', gv * 0.7, 0), 110);
        setTimeout(() => this._tone(784, 1046, 0.42, 'triangle', gv, 0.3), 220);
        break;
      case 'Jackpot': this._tone(784, 1175, 0.32, 'triangle', gv * 1.1, 0); break;
      case 'SuperJackpot': this._tone(1046, 1568, 0.48, 'triangle', gv * 1.2, 0); break;
      case 'ExtraBall': this._tone(659, 1318, 0.42, 'sine', gv * 1.1, 0); break;
      case 'BallSaved': this._tone(392, 784, 0.22, 'sine', gv, 0); break;
      case 'Drain': this._tone(240, 75, 0.35, 'sawtooth', gv * 0.6, 0); break;
      case 'NudgeThump': this._tone(95, 38, 0.12, 'sine', gv * 1.2, 0); this._noise(0.06, gv * 0.7, 260, 0); break;
      case 'TiltWarn': this._tone(220, 180, 0.14, 'square', gv * 0.7, 0); break;
      case 'TiltBuzz': this._tone(110, 92, 0.38, 'sawtooth', gv * 0.9, 0); break;
      case 'PlungerRelease': this._tone(180, 520, 0.14, 'triangle', gv * 0.8, 0.7); break;
      case 'BonusTick': this._tone(980, 980, 0.04, 'sine', gv * 0.45, 0); break;
      case 'Kickback': this._tone(160, 540, 0.16, 'square', gv, 0.7); break;
      case 'BellToll': this._tone(520, 512, 0.65, 'sine', gv * 1.1, pan); break;
      case 'VaultCrack': this._noise(0.18, gv * 0.9, 420, 0); break;
      case 'VaultOpen': this._tone(180, 440, 0.55, 'sawtooth', gv * 0.9, 0); break;
      case 'Rollover': this._tone(1040, 1280, 0.06, 'sine', gv * 0.5, pan); break;
      default: break;
    }
  }
}
