export function bindControls({ wasm, audio, onPauseToggle, onMuteToggle }) {
  const btnL = document.getElementById('btn-flip-l');
  const btnR = document.getElementById('btn-flip-r');
  const zoneL = document.getElementById('zone-nudge-l');
  const zoneR = document.getElementById('zone-nudge-r');
  const zonePlunger = document.getElementById('zone-plunger');

  const activeL = new Set();
  const activeR = new Set();
  const syncFlip = (side, set, btn) => {
    const down = set.size > 0;
    btn.classList.toggle('pressed', down);
    wasm.tdf_set_flipper(side, down);
  };

  const attachFlip = (btn, side, set) => {
    btn.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      audio.unlock();
      btn.setPointerCapture(e.pointerId);
      set.add(e.pointerId);
      syncFlip(side, set, btn);
    });
    const up = (e) => {
      if (set.delete(e.pointerId)) syncFlip(side, set, btn);
    };
    btn.addEventListener('pointerup', up);
    btn.addEventListener('pointercancel', up);
  };
  attachFlip(btnL, 0, activeL);
  attachFlip(btnR, 1, activeR);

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

  // Keyboard bindings
  window.addEventListener('keydown', (e) => {
    if (e.target && (e.target.tagName === 'INPUT' || e.target.tagName === 'TEXTAREA')) return;
    audio.unlock();
    switch (e.code) {
      case 'ArrowLeft':
      case 'KeyZ':
        if (!e.repeat) {
          btnL.classList.add('pressed');
          wasm.tdf_set_flipper(0, true);
        }
        e.preventDefault();
        break;
      case 'ArrowRight':
      case 'Slash':
        if (!e.repeat) {
          btnR.classList.add('pressed');
          wasm.tdf_set_flipper(1, true);
        }
        e.preventDefault();
        break;
      case 'Space':
      case 'ArrowDown':
        if (!e.repeat) wasm.tdf_plunger_hold(true);
        e.preventDefault();
        break;
      case 'KeyA':
      case 'ShiftLeft':
        if (!e.repeat) wasm.tdf_nudge(0);
        break;
      case 'KeyD':
      case 'ShiftRight':
        if (!e.repeat) wasm.tdf_nudge(1);
        break;
      case 'KeyM':
        if (!e.repeat) onMuteToggle();
        break;
      case 'Escape':
      case 'KeyP':
        if (!e.repeat) onPauseToggle();
        break;
      default:
        break;
    }
  });

  window.addEventListener('keyup', (e) => {
    switch (e.code) {
      case 'ArrowLeft':
      case 'KeyZ':
        btnL.classList.remove('pressed');
        wasm.tdf_set_flipper(0, false);
        break;
      case 'ArrowRight':
      case 'Slash':
        btnR.classList.remove('pressed');
        wasm.tdf_set_flipper(1, false);
        break;
      case 'Space':
      case 'ArrowDown':
        wasm.tdf_plunger_hold(false);
        break;
      default:
        break;
    }
  });
}
