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
    this.bedGain = null;
    this.bedNodes = [];
    this.gullTimer = null;
    this.table = 'sauna-frost';
    this.muted = storage.get('muted', false) === true;
    this.volume = clampVol(storage.get('volume', 0.8), 0.8);
  }

  unlock() {
    if (this.ctx) {
      if (this.ctx.state === 'suspended') this.ctx.resume().catch(() => {});
      this._ensureBed();
      return;
    }
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return;
    try {
      this.ctx = new AC();
      this.masterGain = this.ctx.createGain();
      this.masterGain.gain.value = this.muted ? 0 : this.volume;
      this.masterGain.connect(this.ctx.destination);
      this._ensureBed();
    } catch (_) {}
  }

  setTable(slug) {
    if (this.table === slug) return;
    this.table = slug || 'sauna-frost';
    if (this.ctx) {
      this._stopBed();
      this._ensureBed();
    }
  }

  _stopBed() {
    for (const n of this.bedNodes) {
      try {
        if (n.stop) n.stop();
        if (n.disconnect) n.disconnect();
      } catch (_) {}
    }
    this.bedNodes = [];
    if (this.gullTimer) {
      clearTimeout(this.gullTimer);
      this.gullTimer = null;
    }
    this.bedGain = null;
  }

  _ensureBed() {
    if (!this.ctx || !this.masterGain || this.bedGain) return;
    const ctx = this.ctx;
    const bg = ctx.createGain();
    bg.gain.value = 0.045;
    bg.connect(this.masterGain);
    this.bedGain = bg;
    this.bedNodes.push(bg);

    const makeNoiseLoop = (filterType, freq, q, gainVal) => {
      const len = ctx.sampleRate * 2;
      const buf = ctx.createBuffer(1, len, ctx.sampleRate);
      const data = buf.getChannelData(0);
      for (let i = 0; i < len; i++) data[i] = Math.random() * 2 - 1;
      const src = ctx.createBufferSource();
      src.buffer = buf;
      src.loop = true;
      const flt = ctx.createBiquadFilter();
      flt.type = filterType;
      flt.frequency.value = freq;
      flt.Q.value = q;
      const g = ctx.createGain();
      g.gain.value = gainVal;
      src.connect(flt).connect(g).connect(bg);
      src.start();
      this.bedNodes.push(src, flt, g);
      return { src, flt, g };
    };

    if (this.table === 'sauna-frost') {
      // Low wind + crackling stove bed
      makeNoiseLoop('lowpass', 260, 1.2, 0.7);
      makeNoiseLoop('highpass', 2400, 1.8, 0.14);
    } else if (this.table === 'orbital-foundry') {
      // 55 Hz reactor hum + slow pulse
      const osc = ctx.createOscillator();
      osc.type = 'sawtooth';
      osc.frequency.value = 55;
      const lp = ctx.createBiquadFilter();
      lp.type = 'lowpass';
      lp.frequency.value = 140;
      const lfo = ctx.createOscillator();
      lfo.frequency.value = 0.35;
      const lfoG = ctx.createGain();
      lfoG.gain.value = 0.25;
      const g = ctx.createGain();
      g.gain.value = 0.65;
      lfo.connect(lfoG).connect(g.gain);
      osc.connect(lp).connect(g).connect(bg);
      osc.start();
      lfo.start();
      this.bedNodes.push(osc, lp, lfo, lfoG, g);
    } else if (this.table === 'archipelago-express') {
      // Soft harbour waves + occasional gull-like FM chirp every 20-40 s
      makeNoiseLoop('bandpass', 420, 0.6, 0.65);
      const scheduleGull = () => {
        const delay = (20 + Math.random() * 20) * 1000;
        this.gullTimer = setTimeout(() => {
          if (this.table === 'archipelago-express' && !this.muted && this.ctx) {
            this._tone(1680, 1280, 0.28, 'sine', 0.025, 0.45);
          }
          scheduleGull();
        }, delay);
      };
      scheduleGull();
    } else {
      // Canyon Vault: desert wind + distant mine-cart rumble
      makeNoiseLoop('bandpass', 320, 1.4, 0.6);
      makeNoiseLoop('lowpass', 95, 2.0, 0.5);
    }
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

  _chimeTriad(pan, gv) {
    // Authentic EM C5 / E5 / G5 bell chime triad
    this._tone(523.25, 520, 0.34, 'sine', gv * 0.72, pan);
    this._tone(659.25, 656, 0.30, 'sine', gv * 0.56, pan);
    this._tone(783.99, 780, 0.26, 'sine', gv * 0.45, pan);
  }

  _trigger(kind, pan, gain) {
    const gv = 0.14 * gain;
    const t = this.table;
    switch (kind) {
      case 'FlipperUp':
        this._tone(210, 95, 0.055, 'triangle', gv * 0.9, pan);
        this._noise(0.025, gv * 0.4, 900, pan);
        break;
      case 'FlipperDown':
        this._tone(120, 60, 0.04, 'triangle', gv * 0.45, pan);
        break;
      case 'BumperPop':
        if (t === 'sauna-frost') {
          this._tone(180, 68, 0.11, 'sine', gv * 1.0, pan);
          this._noise(0.045, gv * 0.45, 700, pan);
        } else if (t === 'orbital-foundry') {
          this._tone(620, 140, 0.09, 'sawtooth', gv * 0.75, pan);
        } else if (t === 'archipelago-express') {
          this._chimeTriad(pan, gv);
        } else {
          this._tone(1480, 820, 0.08, 'triangle', gv * 0.85, pan);
          this._tone(280, 120, 0.06, 'sine', gv * 0.6, pan);
        }
        break;
      case 'SlingKick':
        this._tone(260, 100, 0.075, 'sawtooth', gv * 0.65, pan);
        break;
      case 'TargetHit':
        if (t === 'sauna-frost') {
          this._tone(2100, 1450, 0.08, 'sine', gv * 0.65, pan);
        } else if (t === 'orbital-foundry') {
          this._tone(920, 280, 0.085, 'sawtooth', gv * 0.65, pan);
        } else if (t === 'archipelago-express') {
          this._noise(0.03, gv * 0.8, 1800, pan);
          this._tone(340, 180, 0.035, 'square', gv * 0.4, pan);
        } else {
          this._tone(420, 160, 0.09, 'square', gv * 0.65, pan);
        }
        break;
      case 'BankComplete':
        this._tone(523, 784, 0.24, 'triangle', gv, 0);
        break;
      case 'ChimeLow':
        this._tone(523.25, 520, 0.28, 'sine', gv * 0.85, pan);
        break;
      case 'ChimeMid':
        this._tone(659.25, 656, 0.28, 'sine', gv * 0.9, pan);
        break;
      case 'ChimeHigh':
        this._tone(783.99, 780, 0.30, 'sine', gv, pan);
        break;
      case 'SpinnerTick':
        if (t === 'orbital-foundry') {
          this._tone(1100, 1680, 0.03, 'sawtooth', gv * 0.28, pan);
        } else {
          this._tone(1450, 900, 0.022, 'square', gv * 0.28, pan);
        }
        break;
      case 'RampWhoosh':
        if (t === 'sauna-frost') {
          this._noise(0.36, gv * 0.85, 2200, pan);
        } else {
          this._noise(0.32, gv * 0.75, 1200, pan);
        }
        break;
      case 'RampReject':
        this._tone(190, 90, 0.12, 'sawtooth', gv * 0.5, pan);
        break;
      case 'LockChime':
        if (t === 'canyon-vault') {
          this._noise(0.16, gv * 0.7, 900, pan);
          this._tone(240, 140, 0.16, 'triangle', gv * 0.8, pan);
        } else {
          this._tone(587, 880, 0.35, 'sine', gv, pan);
        }
        break;
      case 'MultiballFanfare':
        this._tone(523, 523, 0.18, 'sawtooth', gv * 0.7, -0.3);
        setTimeout(() => this._tone(659, 659, 0.18, 'sawtooth', gv * 0.7, 0), 110);
        setTimeout(() => this._tone(784, 1046, 0.42, 'triangle', gv, 0.3), 220);
        break;
      case 'Jackpot':
        this._tone(784, 1175, 0.32, 'triangle', gv * 1.1, 0);
        break;
      case 'SuperJackpot':
        this._tone(1046, 1568, 0.48, 'triangle', gv * 1.2, 0);
        break;
      case 'ExtraBall':
        this._tone(659, 1318, 0.42, 'sine', gv * 1.1, 0);
        break;
      case 'BallSaved':
        this._tone(392, 784, 0.22, 'sine', gv, 0);
        break;
      case 'Drain':
        this._tone(240, 75, 0.35, 'sawtooth', gv * 0.6, 0);
        break;
      case 'NudgeThump':
        this._tone(95, 38, 0.12, 'sine', gv * 1.2, 0);
        this._noise(0.06, gv * 0.7, 260, 0);
        break;
      case 'TiltWarn':
        this._tone(220, 180, 0.14, 'square', gv * 0.7, 0);
        break;
      case 'TiltBuzz':
        this._tone(110, 92, 0.38, 'sawtooth', gv * 0.9, 0);
        break;
      case 'PlungerRelease':
        this._tone(180, 520, 0.14, 'triangle', gv * 0.8, 0.7);
        break;
      case 'BonusTick':
        this._tone(980, 980, 0.04, 'sine', gv * 0.45, 0);
        break;
      case 'Kickback':
        this._tone(160, 540, 0.16, 'square', gv, 0.7);
        break;
      case 'BellToll':
        this._tone(520, 512, 0.65, 'sine', gv * 1.1, pan);
        this._tone(1040, 1024, 0.4, 'sine', gv * 0.4, pan);
        break;
      case 'VaultCrack':
        this._tone(150, 70, 0.22, 'square', gv * 0.85, 0);
        this._noise(0.18, gv * 0.9, 420, 0);
        break;
      case 'VaultOpen':
        this._tone(180, 440, 0.55, 'sawtooth', gv * 0.9, 0);
        break;
      case 'Rollover':
        this._tone(1040, 1280, 0.06, 'sine', gv * 0.5, pan);
        break;
      case 'GateClink':
        // Crisp metallic hinged wire-gate clink
        this._tone(3180, 2420, 0.038, 'triangle', gv * 0.34, pan);
        this._tone(4720, 3960, 0.026, 'sine', gv * 0.22, pan);
        this._noise(0.014, gv * 0.26, 3800, pan);
        break;
      case 'BonusPing':
        // Sparkling upper-playfield bonus chime ping
        this._tone(987.77, 1318.51, 0.14, 'sine', gv * 0.62, pan);
        this._tone(1975.53, 1975.53, 0.11, 'triangle', gv * 0.22, pan);
        break;
      default:
        break;
    }
  }
}
