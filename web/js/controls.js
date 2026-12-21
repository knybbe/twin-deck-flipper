export function bindControls({ wasm, audio, settings, onPauseToggle, onMuteToggle }) {
  const btnL = document.getElementById('btn-flip-l');
  const btnR = document.getElementById('btn-flip-r');
  const zoneL = document.getElementById('zone-nudge-l');
  const zoneR = document.getElementById('zone-nudge-r');
  const zonePlunger = document.getElementById('zone-plunger');

  const activeTouchL = new Set();
  const activeTouchR = new Set();
  const activeKeyL = new Set();
  const activeKeyR = new Set();
  const activeKeyPlunger = new Set();

  const syncFlip = (side, touchSet, keySet, btn) => {
    const down = touchSet.size > 0 || keySet.size > 0;
    btn.classList.toggle('pressed', down);
    wasm.tdf_set_flipper(side, down);
  };

  const releaseAllHeld = () => {
    activeTouchL.clear();
    activeTouchR.clear();
    activeKeyL.clear();
    activeKeyR.clear();
    btnL.classList.remove('pressed');
    btnR.classList.remove('pressed');
    wasm.tdf_set_flipper(0, false);
    wasm.tdf_set_flipper(1, false);
    if (activeKeyPlunger.size > 0) {
      activeKeyPlunger.clear();
      wasm.tdf_plunger_hold(false);
    }
  };

  const attachFlip = (btn, side, touchSet, keySet) => {
    btn.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      audio.unlock();
      btn.setPointerCapture(e.pointerId);
      touchSet.add(e.pointerId);
      syncFlip(side, touchSet, keySet, btn);
    });
    const up = (e) => {
      if (touchSet.delete(e.pointerId)) syncFlip(side, touchSet, keySet, btn);
    };
    btn.addEventListener('pointerup', up);
    btn.addEventListener('pointercancel', up);
  };
  attachFlip(btnL, 0, activeTouchL, activeKeyL);
  attachFlip(btnR, 1, activeTouchR, activeKeyR);

  zoneL.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    audio.unlock();
    wasm.tdf_nudge(0);
  });
  zoneR.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    audio.unlock();
    wasm.tdf_nudge(1);
  });

  // Plunger drag gesture -> 12-segment visual bar
  let dragId = null;
  let dragStartY = 0;
  let dragPower = 0;
  zonePlunger.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    audio.unlock();
    zonePlunger.setPointerCapture(e.pointerId);
    dragId = e.pointerId;
    dragStartY = e.clientY;
    dragPower = 0.08;
    wasm.tdf_plunger_drag(dragPower);
  });
  zonePlunger.addEventListener('pointermove', (e) => {
    if (dragId !== e.pointerId) return;
    const dy = Math.max(0, e.clientY - dragStartY);
    dragPower = Math.min(1, Math.max(0.08, dy / 110));
    wasm.tdf_plunger_drag(dragPower);
  });
  const endDrag = (e) => {
    if (dragId !== e.pointerId) return;
    dragId = null;
    const p = Math.max(0.55, dragPower);
    wasm.tdf_plunger_release(p);
    dragPower = 0;
  };
  zonePlunger.addEventListener('pointerup', endDrag);
  zonePlunger.addEventListener('pointercancel', endDrag);

  // Release held controls if window loses focus
  window.addEventListener('blur', () => releaseAllHeld());
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) releaseAllHeld();
  });

  // Keyboard bindings driven by Newborg Game Labs settings
  window.addEventListener('keydown', (e) => {
    if (settings.isCapturing()) return;
    const target = e.target;
    if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT')) {
      return;
    }

    if (settings.matchesAction(e, 'settings')) {
      if (!e.repeat) {
        e.preventDefault();
        onPauseToggle();
      }
      return;
    }

    // Ignore all gameplay keys while the Settings modal is open
    if (settings.isOpen()) return;

    audio.unlock();

    if (settings.matchesAction(e, 'mute')) {
      if (!e.repeat) {
        e.preventDefault();
        onMuteToggle();
      }
      return;
    }

    if (settings.matchesAction(e, 'flipLeft')) {
      e.preventDefault();
      if (!e.repeat) {
        activeKeyL.add(e.code);
        syncFlip(0, activeTouchL, activeKeyL, btnL);
      }
      return;
    }

    if (settings.matchesAction(e, 'flipRight')) {
      e.preventDefault();
      if (!e.repeat) {
        activeKeyR.add(e.code);
        syncFlip(1, activeTouchR, activeKeyR, btnR);
      }
      return;
    }

    if (settings.matchesAction(e, 'plunger')) {
      e.preventDefault();
      if (!e.repeat) {
        const wasHeld = activeKeyPlunger.size > 0;
        activeKeyPlunger.add(e.code);
        if (!wasHeld) wasm.tdf_plunger_hold(true);
      }
      return;
    }

    if (settings.matchesAction(e, 'nudgeLeft')) {
      if (!e.repeat) wasm.tdf_nudge(0);
      return;
    }

    if (settings.matchesAction(e, 'nudgeRight')) {
      if (!e.repeat) wasm.tdf_nudge(1);
      return;
    }

    if (settings.matchesAction(e, 'nudgeUp')) {
      e.preventDefault();
      if (!e.repeat) wasm.tdf_nudge(2);
    }
  });

  window.addEventListener('keyup', (e) => {
    if (settings.matchesAction(e, 'flipLeft') || activeKeyL.has(e.code)) {
      if (activeKeyL.delete(e.code)) {
        syncFlip(0, activeTouchL, activeKeyL, btnL);
      }
    }
    if (settings.matchesAction(e, 'flipRight') || activeKeyR.has(e.code)) {
      if (activeKeyR.delete(e.code)) {
        syncFlip(1, activeTouchR, activeKeyR, btnR);
      }
    }
    if (settings.matchesAction(e, 'plunger') || activeKeyPlunger.has(e.code)) {
      if (activeKeyPlunger.delete(e.code) && activeKeyPlunger.size === 0) {
        wasm.tdf_plunger_hold(false);
      }
    }
  });

  return { releaseAllHeld };
}
