export function fmtScore(n) {
  const s = String(Math.floor(Math.max(0, Number(n) || 0)));
  return s.replace(/\B(?=(\d{3})+(?!\d))/g, '\u2009');
}

export class HudView {
  constructor() {
    this.hud = document.getElementById('hud');
    this.score = document.getElementById('hud-score');
    this.playerDot = document.getElementById('hud-player-dot');
    this.playerName = document.getElementById('hud-player-name');
    this.mult = document.getElementById('hud-mult');
    this.save = document.getElementById('hud-ball-save');
    this.combo = document.getElementById('hud-combo');
    this.overdrive = document.getElementById('hud-overdrive');
    this.mb = document.getElementById('hud-multiball');
    this.ballLabel = document.getElementById('hud-ball-label');
    this.pips = [
      document.getElementById('tilt-pip-1'),
      document.getElementById('tilt-pip-2'),
      document.getElementById('tilt-pip-3'),
    ];
    this.banner = document.getElementById('banner');
    this.edgeL = document.getElementById('edge-left');
    this.edgeR = document.getElementById('edge-right');
    this.picker = document.getElementById('picker-overlay');
    this.flipperControls = document.getElementById('flipper-controls');
    this.zoneL = document.getElementById('zone-nudge-l');
    this.zoneR = document.getElementById('zone-nudge-r');
    this.plungerUi = document.getElementById('plunger-ui');
    this.plungerBar = document.getElementById('plunger-bar');
    this.psegs = Array.from(document.querySelectorAll('.pseg'));
    this.passCard = document.getElementById('pass-card');
    this.passDot = document.getElementById('pass-dot');
    this.passTitle = document.getElementById('pass-title');
    this.passScore = document.getElementById('pass-score');
    this.bonusCard = document.getElementById('bonus-card');
    this.bonusTitle = document.getElementById('bonus-title');
    this.bonusLines = document.getElementById('bonus-lines');
    this.bonusTotal = document.getElementById('bonus-total');
    this.gameoverCard = document.getElementById('gameover-card');
    this.gameoverScore = document.getElementById('gameover-score');
    this.lastPhase = '';
    this.onInitialsOpen = null;
  }

  update(h) {
    if (!h) return;
    document.documentElement.style.setProperty('--accent', h.accent || '#6FE7FF');

    const inPicker = h.phase === 'picker';
    this.picker.classList.toggle('hidden', !inPicker);
    this.hud.classList.toggle('hidden', inPicker);
    const activePlay = h.phase === 'ready' || h.phase === 'live';
    this.flipperControls.classList.toggle('hidden', !activePlay && h.phase !== 'bonus' && h.phase !== 'pass');
    this.zoneL.classList.toggle('hidden', !activePlay);
    this.zoneR.classList.toggle('hidden', !activePlay);
    this.plungerUi.classList.toggle('hidden', !h.inPlunger || !activePlay);

    this.score.textContent = fmtScore(h.score);
    this.playerDot.style.background = h.playerColor || h.accent;
    this.playerName.textContent = h.playerName || 'P1';
    this.mult.textContent = `${h.mult}X`;
    this.save.classList.toggle('hidden', !h.ballSave);
    this.save.classList.toggle('blink', !!h.ballSaveBlink);
    this.combo.classList.toggle('hidden', !h.comboShow);
    this.combo.textContent = `COMBO x${h.combo}`;
    this.overdrive.classList.toggle('hidden', !h.overdrive);
    this.mb.classList.toggle('hidden', !h.multiball);
    this.ballLabel.textContent = `BALL ${h.ball}/${h.ballsPerGame}`;

    this.pips.forEach((pip, i) => {
      pip.classList.remove('warn', 'danger');
      if (i < h.tiltBumps) {
        pip.classList.add(h.tiltBumps >= 2 || h.tilted ? 'danger' : 'warn');
      }
    });

    this.banner.classList.toggle('hidden', !h.banner);
    this.banner.textContent = h.banner || '';
    this.edgeL.style.opacity = String(Math.min(1, h.nudgeL || 0));
    this.edgeR.style.opacity = String(Math.min(1, h.nudgeR || 0));

    // 12-segment plunger power bar (zero percentage text)
    this.plungerBar.setAttribute('aria-valuenow', String(h.plungerSegs || 0));
    for (const seg of this.psegs) {
      const idx = Number(seg.dataset.seg);
      seg.classList.toggle('lit', idx < (h.plungerSegs || 0));
      seg.classList.toggle('skill', idx >= h.skillStart && idx < h.skillStart + 2);
    }

    // Pass-and-play card
    this.passCard.classList.toggle('hidden', h.phase !== 'pass');
    if (h.phase === 'pass') {
      this.passDot.style.background = h.playerColor || h.accent;
      this.passTitle.textContent = `PASS TO PLAYER ${h.player}`;
      this.passScore.textContent = fmtScore(h.score);
    }

    // Bonus tally card
    this.bonusCard.classList.toggle('hidden', h.phase !== 'bonus');
    if (h.phase === 'bonus') {
      this.bonusTitle.textContent = h.bonusTilted ? 'TILTED' : `BONUS ${h.bonusMult}X`;
      this.bonusLines.innerHTML = '';
      for (const line of h.bonusLines || []) {
        const row = document.createElement('div');
        row.className = 'bonus-line';
        const lSpan = document.createElement('span');
        lSpan.textContent = `${line.label} (${line.count})`;
        const rSpan = document.createElement('span');
        rSpan.textContent = fmtScore(line.total);
        row.append(lSpan, rSpan);
        this.bonusLines.append(row);
      }
      this.bonusTotal.textContent = fmtScore(h.bonusTotal);
    }

    // Game over card
    this.gameoverCard.classList.toggle('hidden', h.phase !== 'gameover');
    if (h.phase === 'gameover') {
      this.gameoverScore.textContent = fmtScore(h.score);
    }

    if (h.phase === 'initials' && this.lastPhase !== 'initials' && this.onInitialsOpen) {
      this.onInitialsOpen(h.score);
    }
    this.lastPhase = h.phase;
  }
}
