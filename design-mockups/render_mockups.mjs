import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const pwPkg = "/workspace/saaristo/tests/e2e/package.json";
const { chromium } = createRequire(pwPkg)("playwright");

// Phone viewport 412x915. Playfield W=366, H=732 (1:2 aspect), positioned at (23, 66) -> bottom at 798.
// Bottom-left and bottom-right round flipper buttons sit at bottom corners (76px diameter), clear of the lower flippers!
const VW = 412, VH = 915;
const PX = 23, PY = 64, PW = 366, PH = 732;

const nx = (x) => (PX + x * PW).toFixed(1);
const ny = (y) => (PY + y * PH).toFixed(1);
const rw = (r) => (r * PW).toFixed(1);

function flipperSvg(px, py, lenW, baseRW, tipRW, angleDeg, isRight, fill, stroke, glow) {
  const x0 = PX + px * PW;
  const y0 = PY + py * PH;
  const rad = (isRight ? (180 - angleDeg) : angleDeg) * Math.PI / 180;
  const len = lenW * PW;
  const x1 = x0 + Math.cos(rad) * len;
  const y1 = y0 + Math.sin(rad) * len;
  const r0 = baseRW * PW;
  const r1 = tipRW * PW;
  const dx = x1 - x0, dy = y1 - y0;
  const dist = Math.hypot(dx, dy);
  const ux = -dy / dist, uy = dx / dist;
  const p1x = x0 + ux * r0, p1y = y0 + uy * r0;
  const p2x = x1 + ux * r1, p2y = y1 + uy * r1;
  const p3x = x1 - ux * r1, p3y = y1 - uy * r1;
  const p4x = x0 - ux * r0, p4y = y0 - uy * r0;
  return `
    <g filter="${glow ? 'url(#glow)' : ''}">
      <polygon points="${p1x.toFixed(1)},${p1y.toFixed(1)} ${p2x.toFixed(1)},${p2y.toFixed(1)} ${p3x.toFixed(1)},${p3y.toFixed(1)} ${p4x.toFixed(1)},${p4y.toFixed(1)}" fill="${fill}" stroke="${stroke}" stroke-width="1.5"/>
      <circle cx="${x0.toFixed(1)}" cy="${y0.toFixed(1)}" r="${r0.toFixed(1)}" fill="${fill}" stroke="${stroke}" stroke-width="1.5"/>
      <circle cx="${x1.toFixed(1)}" cy="${y1.toFixed(1)}" r="${r1.toFixed(1)}" fill="${fill}" stroke="${stroke}" stroke-width="1.5"/>
      <circle cx="${x0.toFixed(1)}" cy="${y0.toFixed(1)}" r="${(r0 * 0.42).toFixed(1)}" fill="${stroke}"/>
    </g>
  `;
}

function ballSvg(bx, by, deck) {
  const cx = PX + bx * PW;
  const cy = PY + by * PH;
  const r = (deck === "upper" ? 0.022 : 0.020) * PW;
  const shadowDy = deck === "upper" ? 5 : 2.5;
  return `
    <g>
      <circle cx="${(cx + 2).toFixed(1)}" cy="${(cy + shadowDy).toFixed(1)}" r="${r.toFixed(1)}" fill="rgba(0,0,0,0.45)"/>
      <circle cx="${cx.toFixed(1)}" cy="${cy.toFixed(1)}" r="${r.toFixed(1)}" fill="url(#steelBall)" stroke="rgba(255,255,255,0.85)" stroke-width="0.9"/>
      <circle cx="${(cx - r * 0.32).toFixed(1)}" cy="${(cy - r * 0.32).toFixed(1)}" r="${(r * 0.28).toFixed(1)}" fill="#ffffff" opacity="0.9"/>
    </g>
  `;
}

function buildShellSvg(t) {
  // Cabinet outer frame, plunger lane, lower slingshots, inlanes/outlanes, power bar (12 segments, NO % text!)
  const powerSegs = Array.from({ length: 12 }, (_, i) => {
    const segY = PY + PH * 0.945 - (i + 1) * 10.5;
    const lit = i < 8;
    const skill = i >= 6 && i <= 8;
    const fill = lit
      ? (skill ? t.accentHot : t.accentCool)
      : "rgba(255,255,255,0.10)";
    return `<rect x="${(PX + PW * 0.974).toFixed(1)}" y="${segY.toFixed(1)}" width="6.5" height="7.5" rx="1.5" fill="${fill}" stroke="${skill ? '#ffffff' : 'none'}" stroke-width="0.6"/>`;
  }).join("");

  // Plunger spring coils
  const springTop = PY + PH * 0.945;
  const springBot = PY + PH * 0.992;
  const sx = PX + PW * 0.93;
  let springPath = `M ${sx} ${springTop}`;
  for (let i = 0; i < 6; i++) {
    const yA = springTop + (i + 0.5) * ((springBot - springTop) / 6);
    const yB = springTop + (i + 1) * ((springBot - springTop) / 6);
    springPath += ` L ${(sx - 6).toFixed(1)} ${yA.toFixed(1)} L ${(sx + 6).toFixed(1)} ${yB.toFixed(1)}`;
  }

  return `
    <!-- Cabinet outer bezel -->
    <rect x="${PX - 6}" y="${PY - 6}" width="${PW + 12}" height="${PH + 12}" rx="22" fill="${t.cabinetFrame}" stroke="${t.railStroke}" stroke-width="2.5"/>
    <!-- Lower playfield base -->
    <rect x="${PX}" y="${PY}" width="${PW}" height="${PH}" rx="16" fill="url(#lowerBg)" stroke="${t.innerBorder}" stroke-width="1.5"/>
    <!-- Subtle texture overlay -->
    ${t.lowerTexture}

    <!-- Left & Right outer orbits + top lane guides -->
    <path d="M ${nx(0.02)} ${ny(0.55)} L ${nx(0.02)} ${ny(0.10)} Q ${nx(0.02)} ${ny(0.008)} ${nx(0.14)} ${ny(0.008)} L ${nx(0.80)} ${ny(0.008)} Q ${nx(0.97)} ${ny(0.008)} ${nx(0.97)} ${ny(0.12)} L ${nx(0.97)} ${ny(0.98)}" fill="none" stroke="${t.railStroke}" stroke-width="3" opacity="0.85"/>
    <!-- Inner plunger divider wall -->
    <line x1="${nx(0.885)}" y1="${ny(0.10)}" x2="${nx(0.885)}" y2="${ny(0.965)}" stroke="${t.railStroke}" stroke-width="3.5" stroke-linecap="round"/>
    <!-- Plunger lane background -->
    <rect x="${nx(0.89)}" y="${ny(0.105)}" width="${(0.08 * PW).toFixed(1)}" height="${(0.865 * PH).toFixed(1)}" rx="4" fill="rgba(0,0,0,0.22)"/>
    <!-- One-way plunger gate -->
    <line x1="${nx(0.89)}" y1="${ny(0.11)}" x2="${nx(0.965)}" y2="${ny(0.105)}" stroke="${t.accentHot}" stroke-width="2" stroke-dasharray="4 3"/>
    <!-- Plunger spring & knob -->
    <path d="${springPath}" fill="none" stroke="${t.railStroke}" stroke-width="2"/>
    <rect x="${(sx - 9).toFixed(1)}" y="${(springTop - 5).toFixed(1)}" width="18" height="7" rx="3" fill="${t.accentHot}" stroke="#fff" stroke-width="0.8"/>
    <!-- 12-segment power bar (NO % text) -->
    ${powerSegs}

    <!-- Lower apron walls & drain -->
    <polyline points="${nx(0.02)},${ny(0.62)} ${nx(0.04)},${ny(0.70)} ${nx(0.04)},${ny(0.88)} ${nx(0.27)},${ny(0.975)}" fill="none" stroke="${t.railStroke}" stroke-width="3" stroke-linecap="round"/>
    <polyline points="${nx(0.88)},${ny(0.62)} ${nx(0.86)},${ny(0.70)} ${nx(0.86)},${ny(0.88)} ${nx(0.63)},${ny(0.975)}" fill="none" stroke="${t.railStroke}" stroke-width="3" stroke-linecap="round"/>

    <!-- Inlane/outlane dividers & flipper guides -->
    <line x1="${nx(0.11)}" y1="${ny(0.72)}" x2="${nx(0.11)}" y2="${ny(0.86)}" stroke="${t.railStroke}" stroke-width="2.5" stroke-linecap="round"/>
    <line x1="${nx(0.11)}" y1="${ny(0.86)}" x2="${nx(0.27)}" y2="${ny(0.895)}" stroke="${t.railStroke}" stroke-width="2.5" stroke-linecap="round"/>
    <line x1="${nx(0.79)}" y1="${ny(0.72)}" x2="${nx(0.79)}" y2="${ny(0.86)}" stroke="${t.railStroke}" stroke-width="2.5" stroke-linecap="round"/>
    <line x1="${nx(0.79)}" y1="${ny(0.86)}" x2="${nx(0.63)}" y2="${ny(0.895)}" stroke="${t.railStroke}" stroke-width="2.5" stroke-linecap="round"/>

    <!-- Lower Slingshots -->
    <polygon points="${nx(0.20)},${ny(0.74)} ${nx(0.20)},${ny(0.83)} ${nx(0.27)},${ny(0.868)}" fill="${t.slingFill}" stroke="${t.accentCool}" stroke-width="2" stroke-linejoin="round"/>
    <polygon points="${nx(0.70)},${ny(0.74)} ${nx(0.70)},${ny(0.83)} ${nx(0.63)},${ny(0.868)}" fill="${t.slingFill}" stroke="${t.accentCool}" stroke-width="2" stroke-linejoin="round"/>

    <!-- Ball Save glowing insert between flippers -->
    <circle cx="${nx(0.45)}" cy="${ny(0.875)}" r="10" fill="${t.accentHot}" opacity="0.22"/>
    <circle cx="${nx(0.45)}" cy="${ny(0.875)}" r="6" fill="${t.accentHot}" stroke="#fff" stroke-width="1"/>
    <text x="${nx(0.45)}" y="${ny(0.955)}" text-anchor="middle" font-size="8" font-weight="800" fill="${t.accentHot}" letter-spacing="1">BALL SAVE</text>

    <!-- Plate apron wall at ny 0.475 -->
    <line x1="${nx(0.095)}" y1="${ny(0.475)}" x2="${nx(0.805)}" y2="${ny(0.475)}" stroke="${t.railStroke}" stroke-width="3" opacity="0.65"/>
  `;
}

function buildUpperDeckFrame(t, customFlippers) {
  const ux = PX + 0.095 * PW;
  const uy = PY + 0.045 * PH;
  const uw = (0.805 - 0.095) * PW;
  const uh = (0.47 - 0.045) * PH;

  const upperFlippers = customFlippers || (
    flipperSvg(0.335, 0.425, 0.085, 0.018, 0.010, 28, false, t.flipperFill, t.flipperStroke, true) +
    flipperSvg(0.565, 0.425, 0.085, 0.018, 0.010, 28, true, t.flipperFill, t.flipperStroke, true)
  );

  const upperGuides = t.customUpperGuides || `
    <line x1="${nx(0.13)}" y1="${ny(0.34)}" x2="${nx(0.30)}" y2="${ny(0.415)}" stroke="${t.upperRail}" stroke-width="2.5" stroke-linecap="round"/>
    <line x1="${nx(0.77)}" y1="${ny(0.34)}" x2="${nx(0.60)}" y2="${ny(0.415)}" stroke="${t.upperRail}" stroke-width="2.5" stroke-linecap="round"/>
  `;

  return `
    <!-- Elevated Upper Deck drop shadow -->
    <rect x="${(ux + 5).toFixed(1)}" y="${(uy + 10).toFixed(1)}" width="${uw.toFixed(1)}" height="${uh.toFixed(1)}" rx="18" fill="rgba(0,0,0,0.48)" filter="url(#softShadow)"/>
    <!-- Elevated Translucent Upper Deck glass plate -->
    <rect x="${ux.toFixed(1)}" y="${uy.toFixed(1)}" width="${uw.toFixed(1)}" height="${uh.toFixed(1)}" rx="18" fill="url(#upperGlass)" stroke="${t.upperBorder}" stroke-width="2.6"/>
    <!-- Inner glass bevel highlight -->
    <rect x="${(ux + 3).toFixed(1)}" y="${(uy + 3).toFixed(1)}" width="${(uw - 6).toFixed(1)}" height="${(uh - 6).toFixed(1)}" rx="15" fill="none" stroke="rgba(255,255,255,0.28)" stroke-width="1"/>
    <!-- Upper deck label pill -->
    <rect x="${(ux + uw/2 - Math.max(66, t.upperDeckName.length * 3.8 + 12)).toFixed(1)}" y="${(uy + 5).toFixed(1)}" width="${(Math.max(66, t.upperDeckName.length * 3.8 + 12) * 2).toFixed(1)}" height="16" rx="8" fill="rgba(0,0,0,0.58)" stroke="${t.upperBorder}" stroke-width="0.9"/>
    <text x="${(ux + uw/2).toFixed(1)}" y="${(uy + 15.5).toFixed(1)}" text-anchor="middle" font-size="8.5" font-weight="800" fill="${t.upperLabelColor}" letter-spacing="1.2">${t.upperDeckName}</text>

    <!-- Upper inlane guides -->
    ${upperGuides}
    <!-- Upper drain return-rail funnel cue -->
    <path d="M ${nx(0.45)} ${ny(0.458)} L ${nx(0.45)} ${ny(0.485)}" stroke="${t.upperBorder}" stroke-width="2" stroke-dasharray="3 2" opacity="0.7"/>
    <!-- Upper table-specific elements -->
    ${t.upperElements}
    <!-- Upper flippers -->
    ${upperFlippers}
  `;
}

function buildChromeAndControls(t) {
  return `
    <!-- Top Compact HUD Bar -->
    <rect x="0" y="0" width="${VW}" height="54" fill="${t.hudBg}" stroke="rgba(255,255,255,0.08)" stroke-width="1"/>
    <text x="14" y="22" font-size="13.5" font-weight="800" fill="${t.hudTitle}" letter-spacing="0.4">${t.name}</text>
    <rect x="292" y="10" width="54" height="16" rx="8" fill="${t.accentCool}" opacity="0.2" stroke="${t.accentCool}" stroke-width="1"/>
    <text x="319" y="21" text-anchor="middle" font-size="8.5" font-weight="800" fill="${t.accentCool}" letter-spacing="0.8">PREVIEW</text>

    <!-- P1 active chip & P2 inactive chip -->
    <rect x="14" y="30" width="116" height="19" rx="6" fill="${t.accentHot}" opacity="0.22" stroke="${t.accentHot}" stroke-width="1.2"/>
    <text x="21" y="43" font-size="10.5" font-weight="800" fill="${t.hudTitle}">P1  ${t.demoScore}</text>
    <rect x="136" y="30" width="76" height="19" rx="6" fill="rgba(255,255,255,0.07)" stroke="rgba(255,255,255,0.16)" stroke-width="0.9"/>
    <text x="143" y="43" font-size="9.5" font-weight="600" fill="rgba(255,255,255,0.68)">P2  48,200</text>

    <!-- Ball, Multiplier, Tilt pips, Mute/Menu -->
    <text x="224" y="43" font-size="10" font-weight="700" fill="rgba(255,255,255,0.85)">BALL 2/3</text>
    <rect x="278" y="30" width="30" height="19" rx="6" fill="${t.accentCool}" opacity="0.24" stroke="${t.accentCool}" stroke-width="1"/>
    <text x="293" y="43" text-anchor="middle" font-size="10.5" font-weight="800" fill="${t.accentCool}">${t.demoMult}</text>
    <!-- 3 tilt pips -->
    <circle cx="322" cy="39.5" r="3.5" fill="${t.accentHot}"/>
    <circle cx="332" cy="39.5" r="3.5" fill="rgba(255,255,255,0.22)"/>
    <circle cx="342" cy="39.5" r="3.5" fill="rgba(255,255,255,0.22)"/>
    <!-- Mute + Menu buttons -->
    <rect x="356" y="13" width="22" height="22" rx="6" fill="rgba(255,255,255,0.10)"/>
    <text x="367" y="28" text-anchor="middle" font-size="11" fill="#fff">♪</text>
    <rect x="383" y="13" width="22" height="22" rx="6" fill="rgba(255,255,255,0.10)"/>
    <text x="394" y="28" text-anchor="middle" font-size="11" fill="#fff">☰</text>

    <!-- Mid-height side nudge touch zones (Left & Right edges) -->
    <g opacity="0.88">
      <rect x="2" y="380" width="10" height="170" rx="5" fill="${t.accentCool}" opacity="0.32" stroke="${t.accentCool}" stroke-width="1.2"/>
      <text x="7" y="465" text-anchor="middle" font-size="7.5" font-weight="800" fill="${t.accentCool}" transform="rotate(-90 7 465)" letter-spacing="1.6">NUDGE</text>
      <rect x="${VW - 12}" y="380" width="10" height="170" rx="5" fill="${t.accentCool}" opacity="0.32" stroke="${t.accentCool}" stroke-width="1.2"/>
      <text x="${VW - 7}" y="465" text-anchor="middle" font-size="7.5" font-weight="800" fill="${t.accentCool}" transform="rotate(90 ${VW - 7} 465)" letter-spacing="1.6">NUDGE</text>
    </g>

    <!-- Bottom control dock with Round L & R Flipper Buttons -->
    <rect x="0" y="806" width="${VW}" height="109" fill="url(#dockGrad)"/>

    <!-- Center theme tagline & deck legend -->
    <text x="${VW / 2}" y="840" text-anchor="middle" font-size="9.5" font-weight="800" fill="${t.hudTitle}" letter-spacing="0.4">${t.tagline}</text>
    <text x="${VW / 2}" y="857" text-anchor="middle" font-size="8.3" font-weight="600" fill="rgba(255,255,255,0.72)">${t.subCaption}</text>
    <text x="${VW / 2}" y="875" text-anchor="middle" font-size="7.8" font-weight="600" fill="rgba(255,255,255,0.46)">L/R fire both decks · Edges nudge</text>
    <text x="${VW / 2}" y="889" text-anchor="middle" font-size="7.8" font-weight="600" fill="rgba(255,255,255,0.46)">Drag right lane to launch</text>

    <!-- Bottom-Left Round Flipper Button (78px dia) -->
    <g filter="url(#btnShadow)">
      <circle cx="54" cy="860" r="39" fill="url(#btnGrad)" stroke="${t.accentCool}" stroke-width="2.8"/>
      <circle cx="54" cy="860" r="33" fill="none" stroke="rgba(255,255,255,0.22)" stroke-width="1.2"/>
      <text x="54" y="857" text-anchor="middle" font-size="20" font-weight="900" fill="#ffffff">L</text>
      <text x="54" y="873" text-anchor="middle" font-size="7.5" font-weight="800" fill="${t.accentCool}" letter-spacing="0.8">2× FLIP</text>
    </g>

    <!-- Bottom-Right Round Flipper Button (78px dia) -->
    <g filter="url(#btnShadow)">
      <circle cx="${VW - 54}" cy="860" r="39" fill="url(#btnGrad)" stroke="${t.accentCool}" stroke-width="2.8"/>
      <circle cx="${VW - 54}" cy="860" r="33" fill="none" stroke="rgba(255,255,255,0.22)" stroke-width="1.2"/>
      <text x="${VW - 54}" y="857" text-anchor="middle" font-size="20" font-weight="900" fill="#ffffff">R</text>
      <text x="${VW - 54}" y="873" text-anchor="middle" font-size="7.5" font-weight="800" fill="${t.accentCool}" letter-spacing="0.8">2× FLIP</text>
    </g>
  `;
}

// ============================================================================
// THE FOUR UNIQUE TABLES
// ============================================================================

const TABLES = [
  {
    file: "01-sauna-frost.png",
    name: "SAUNA & FROST",
    tagline: "NORDIC NEON · 3-BALL LÖYLY",
    subCaption: "Birch targets → Steam Ramp → Ice Deck & Lock",
    upperDeckName: "ICE DECK (UPPER)",
    demoScore: "184,500",
    demoMult: "4×",
    pageBg: "#0A1018",
    hudBg: "#0E1620",
    hudTitle: "#EAF8FF",
    cabinetFrame: "#2B1B10",
    lowerBgTop: "#5E3A1E",
    lowerBgBot: "#3A2210",
    innerBorder: "#C68B59",
    railStroke: "#6FE7FF",
    upperGlassTop: "rgba(111, 231, 255, 0.24)",
    upperGlassBot: "rgba(18, 48, 72, 0.68)",
    upperBorder: "#6FE7FF",
    upperRail: "#EAF8FF",
    upperLabelColor: "#6FE7FF",
    accentCool: "#6FE7FF",
    accentHot: "#FF7A3D",
    slingFill: "rgba(255, 122, 61, 0.28)",
    flipperFill: "#EAF8FF",
    flipperStroke: "#FF7A3D",
    lowerTexture: Array.from({ length: 10 }, (_, i) =>
      `<line x1="${(PX + i * 38).toFixed(1)}" y1="${PY}" x2="${(PX + i * 38).toFixed(1)}" y2="${PY + PH}" stroke="rgba(198,139,89,0.16)" stroke-width="1.2"/>`
    ).join(""),
    lowerElements: `
      <!-- Steam Ramp (Lower -> Upper Left) -->
      <path d="M ${nx(0.215)} ${ny(0.495)} Q ${nx(0.19)} ${ny(0.42)} ${nx(0.14)} ${ny(0.33)}" fill="none" stroke="#6FE7FF" stroke-width="18" stroke-linecap="round" opacity="0.22"/>
      <path d="M ${nx(0.215)} ${ny(0.495)} Q ${nx(0.19)} ${ny(0.42)} ${nx(0.14)} ${ny(0.33)}" fill="none" stroke="#6FE7FF" stroke-width="3" stroke-dasharray="6 4"/>
      <polygon points="${nx(0.18)},${ny(0.515)} ${nx(0.215)},${ny(0.485)} ${nx(0.25)},${ny(0.515)}" fill="#6FE7FF" opacity="0.9"/>
      <text x="${nx(0.215)}" y="${ny(0.533)}" text-anchor="middle" font-size="8" font-weight="800" fill="#6FE7FF">STEAM RAMP</text>

      <!-- 3 Ember Stove Pop Bumpers -->
      ${[[0.50, 0.555], [0.64, 0.555], [0.57, 0.630]].map(([bx, by]) => `
        <g filter="url(#glow)">
          <circle cx="${nx(bx)}" cy="${ny(by)}" r="${rw(0.052)}" fill="rgba(255,122,61,0.28)"/>
          <circle cx="${nx(bx)}" cy="${ny(by)}" r="${rw(0.044)}" fill="#FF7A3D" stroke="#FFE2B8" stroke-width="2.2"/>
          <circle cx="${nx(bx)}" cy="${ny(by)}" r="${rw(0.022)}" fill="#4A1A08" stroke="#FFB870" stroke-width="1.2"/>
        </g>
      `).join("")}
      <text x="${nx(0.57)}" y="${ny(0.680)}" text-anchor="middle" font-size="7.5" font-weight="800" fill="#FFB870" letter-spacing="0.8">STOVE BUMPERS</text>

      <!-- 3 Birch Drop Targets -->
      ${[[0.745, 0.66], [0.715, 0.69], [0.685, 0.72]].map(([tx, ty], i) => `
        <g transform="translate(${nx(tx)},${ny(ty)}) rotate(-45)">
          <rect x="-9" y="-3.5" width="18" height="7" rx="2" fill="${i < 2 ? '#EAF8FF' : '#6FE7FF'}" stroke="#8B5A2B" stroke-width="1.4"/>
        </g>
      `).join("")}
      <text x="${nx(0.755)}" y="${ny(0.742)}" text-anchor="middle" font-size="7" font-weight="800" fill="#EAF8FF">BIRCH</text>

      <!-- Sauna glow banner insert -->
      <circle cx="${nx(0.45)}" cy="${ny(0.74)}" r="22" fill="rgba(111,231,255,0.12)" stroke="#6FE7FF" stroke-width="1.2" stroke-dasharray="3 3"/>
      <text x="${nx(0.45)}" y="${ny(0.737)}" text-anchor="middle" font-size="8" font-weight="800" fill="#6FE7FF">LÖYLY</text>
      <text x="${nx(0.45)}" y="${ny(0.751)}" text-anchor="middle" font-size="7" font-weight="700" fill="#FFB870">LOCK 2/3</text>
    `,
    upperElements: `
      <!-- 3 Birch-leaf multiplier rollover lanes -->
      ${[0.27, 0.39, 0.51, 0.63].map(lx =>
        `<line x1="${nx(lx)}" y1="${ny(0.085)}" x2="${nx(lx)}" y2="${ny(0.145)}" stroke="#EAF8FF" stroke-width="3" stroke-linecap="round"/>`
      ).join("")}
      ${[[0.33, "2×", true], [0.45, "4×", true], [0.57, "8×", false]].map(([lx, lbl, lit]) => `
        <circle cx="${nx(lx)}" cy="${ny(0.115)}" r="10" fill="${lit ? '#6FE7FF' : 'rgba(255,255,255,0.12)'}" stroke="#EAF8FF" stroke-width="1.2"/>
        <text x="${nx(lx)}" y="${ny(0.119)}" text-anchor="middle" font-size="8.5" font-weight="900" fill="${lit ? '#0E1620' : '#EAF8FF'}">${lbl}</text>
      `).join("")}

      <!-- Ice Hole Lock (top-right) -->
      <circle cx="${nx(0.70)}" cy="${ny(0.14)}" r="${rw(0.036)}" fill="#071824" stroke="#6FE7FF" stroke-width="2.5" filter="url(#glow)"/>
      <text x="${nx(0.70)}" y="${ny(0.188)}" text-anchor="middle" font-size="7" font-weight="800" fill="#6FE7FF">ICE LOCK</text>

      <!-- Snow Chute drop-hole (upper-left) -->
      <circle cx="${nx(0.18)}" cy="${ny(0.165)}" r="${rw(0.030)}" fill="#0A1B2A" stroke="#EAF8FF" stroke-width="2"/>
      <text x="${nx(0.18)}" y="${ny(0.205)}" text-anchor="middle" font-size="6.8" font-weight="800" fill="#EAF8FF">CHUTE</text>

      <!-- Frost mini-slings -->
      <polygon points="${nx(0.16)},${ny(0.29)} ${nx(0.16)},${ny(0.35)} ${nx(0.22)},${ny(0.36)}" fill="rgba(111,231,255,0.3)" stroke="#6FE7FF" stroke-width="1.5"/>
      <polygon points="${nx(0.74)},${ny(0.29)} ${nx(0.74)},${ny(0.35)} ${nx(0.68)},${ny(0.36)}" fill="rgba(111,231,255,0.3)" stroke="#6FE7FF" stroke-width="1.5"/>
    `,
    balls: [[0.46, 0.27, "upper"], [0.43, 0.69, "lower"]]
  },
  {
    file: "02-orbital-foundry.png",
    name: "ORBITAL FOUNDRY",
    tagline: "SCI-FI · 3-BALL REACTOR",
    subCaption: "Spinner + X-Ramps → Shielded Core",
    upperDeckName: "REACTOR DECK (UPPER)",
    demoScore: "312,000",
    demoMult: "3×",
    pageBg: "#07090D",
    hudBg: "#0B0D12",
    hudTitle: "#E9ECEF",
    cabinetFrame: "#2A3038",
    lowerBgTop: "#3A424C",
    lowerBgBot: "#1F242B",
    innerBorder: "#9AA3AD",
    railStroke: "#FFB000",
    upperGlassTop: "rgba(0, 229, 255, 0.20)",
    upperGlassBot: "rgba(14, 22, 34, 0.72)",
    upperBorder: "#00E5FF",
    upperRail: "#FFB000",
    upperLabelColor: "#00E5FF",
    accentCool: "#00E5FF",
    accentHot: "#FFB000",
    slingFill: "rgba(255, 176, 0, 0.28)",
    flipperFill: "#FFB000",
    flipperStroke: "#11161D",
    lowerTexture: Array.from({ length: 14 }, (_, i) =>
      `<line x1="${PX}" y1="${(PY + i * 56).toFixed(1)}" x2="${PX + PW}" y2="${(PY + i * 56 - 90).toFixed(1)}" stroke="rgba(255,255,255,0.05)" stroke-width="2"/>`
    ).join(""),
    lowerElements: `
      <!-- Dual Cross-Ramps visibly forming an X over the apron -->
      <path d="M ${nx(0.695)} ${ny(0.495)} Q ${nx(0.48)} ${ny(0.40)} ${nx(0.14)} ${ny(0.33)}" fill="none" stroke="#FFB000" stroke-width="14" opacity="0.22" stroke-linecap="round"/>
      <path d="M ${nx(0.695)} ${ny(0.495)} Q ${nx(0.48)} ${ny(0.40)} ${nx(0.14)} ${ny(0.33)}" fill="none" stroke="#FFB000" stroke-width="2.5" stroke-dasharray="5 4"/>
      <path d="M ${nx(0.205)} ${ny(0.495)} Q ${nx(0.42)} ${ny(0.40)} ${nx(0.76)} ${ny(0.33)}" fill="none" stroke="#00E5FF" stroke-width="14" opacity="0.24" stroke-linecap="round"/>
      <path d="M ${nx(0.205)} ${ny(0.495)} Q ${nx(0.42)} ${ny(0.40)} ${nx(0.76)} ${ny(0.33)}" fill="none" stroke="#00E5FF" stroke-width="2.5" stroke-dasharray="5 4"/>
      <text x="${nx(0.205)}" y="${ny(0.518)}" text-anchor="middle" font-size="7.5" font-weight="800" fill="#00E5FF">L-X RAMP</text>
      <text x="${nx(0.695)}" y="${ny(0.518)}" text-anchor="middle" font-size="7.5" font-weight="800" fill="#FFB000">R-X RAMP</text>

      <!-- Wide Center High-RPM Plasma Spinner + Coil Kicker -->
      <line x1="${nx(0.39)}" y1="${ny(0.51)}" x2="${nx(0.39)}" y2="${ny(0.585)}" stroke="#9AA3AD" stroke-width="3"/>
      <line x1="${nx(0.51)}" y1="${ny(0.51)}" x2="${nx(0.51)}" y2="${ny(0.585)}" stroke="#9AA3AD" stroke-width="3"/>
      <circle cx="${nx(0.45)}" cy="${ny(0.495)}" r="${rw(0.030)}" fill="#FFB000" stroke="#fff" stroke-width="1.5"/>
      <rect x="${nx(0.395)}" y="${ny(0.542)}" width="${(0.11 * PW).toFixed(1)}" height="6" rx="3" fill="#00E5FF" filter="url(#glow)"/>
      <text x="${nx(0.45)}" y="${ny(0.608)}" text-anchor="middle" font-size="7.8" font-weight="800" fill="#00E5FF" letter-spacing="0.8">PLASMA SPINNER</text>

      <!-- Hazard Standups x2 -->
      <rect x="${nx(0.125)}" y="${ny(0.58)}" width="7" height="26" rx="2" fill="#FFB000" stroke="#000" stroke-width="1.5"/>
      <rect x="${nx(0.76)}" y="${ny(0.58)}" width="7" height="26" rx="2" fill="#FFB000" stroke="#000" stroke-width="1.5"/>
      <text x="${nx(0.15)}" y="${ny(0.635)}" font-size="7" font-weight="800" fill="#FFB000">HZD</text>
      <text x="${nx(0.72)}" y="${ny(0.635)}" font-size="7" font-weight="800" fill="#FFB000">HZD</text>

      <!-- Overdrive HUD inlay -->
      <polygon points="${nx(0.45)},${ny(0.68)} ${nx(0.52)},${ny(0.72)} ${nx(0.45)},${ny(0.76)} ${nx(0.38)},${ny(0.72)}" fill="rgba(255,176,0,0.16)" stroke="#FFB000" stroke-width="1.4"/>
      <text x="${nx(0.45)}" y="${ny(0.722)}" text-anchor="middle" font-size="7.2" font-weight="900" fill="#FFB000">3× OVRDRV</text>
    `,
    upperElements: `
      <!-- Reactor Core Target -->
      <g filter="url(#glow)">
        <circle cx="${nx(0.45)}" cy="${ny(0.14)}" r="${rw(0.056)}" fill="rgba(0,229,255,0.22)"/>
        <circle cx="${nx(0.45)}" cy="${ny(0.14)}" r="${rw(0.042)}" fill="#00E5FF" stroke="#ffffff" stroke-width="2.2"/>
        <circle cx="${nx(0.45)}" cy="${ny(0.14)}" r="${rw(0.020)}" fill="#FFB000"/>
      </g>
      <text x="${nx(0.45)}" y="${ny(0.095)}" text-anchor="middle" font-size="7.5" font-weight="900" fill="#00E5FF">REACTOR CORE</text>

      <!-- Oscillating Moving Shield in front of Core -->
      <line x1="${nx(0.30)}" y1="${ny(0.215)}" x2="${nx(0.60)}" y2="${ny(0.215)}" stroke="rgba(255,176,0,0.25)" stroke-width="2" stroke-dasharray="4 4"/>
      <rect x="${nx(0.44)}" y="${ny(0.210)}" width="${(0.10 * PW).toFixed(1)}" height="7" rx="3.5" fill="#FFB000" stroke="#fff" stroke-width="1.2"/>
      <text x="${nx(0.49)}" y="${ny(0.238)}" text-anchor="middle" font-size="6.8" font-weight="800" fill="#FFB000">MOVING SHIELD ⇄</text>

      <!-- Plasma Conduit rollovers -->
      <circle cx="${nx(0.17)}" cy="${ny(0.26)}" r="8" fill="rgba(0,229,255,0.28)" stroke="#00E5FF" stroke-width="1.5"/>
      <circle cx="${nx(0.73)}" cy="${ny(0.26)}" r="8" fill="rgba(0,229,255,0.28)" stroke="#00E5FF" stroke-width="1.5"/>

      <!-- Vent drop-hole -->
      <circle cx="${nx(0.74)}" cy="${ny(0.11)}" r="${rw(0.030)}" fill="#070A10" stroke="#FFB000" stroke-width="2"/>
      <text x="${nx(0.74)}" y="${ny(0.148)}" text-anchor="middle" font-size="6.8" font-weight="800" fill="#FFB000">VENT</text>
    `,
    balls: [[0.38, 0.30, "upper"], [0.45, 0.63, "lower"]]
  },
  {
    file: "03-archipelago-express.png",
    name: "ARCHIPELAGO EXPRESS",
    tagline: "1970s RETRO EM · BELL CHIMES",
    subCaption: "Lighthouse + Kickback → Harbor Deck",
    upperDeckName: "HARBOR DECK (STEEP)",
    demoScore: "96,400",
    demoMult: "2×",
    pageBg: "#16100C",
    hudBg: "#1A1410",
    hudTitle: "#FBF5E6",
    cabinetFrame: "#6B3418",
    lowerBgTop: "#2E6F8E",
    lowerBgBot: "#1B465C",
    innerBorder: "#C9A227",
    railStroke: "#C9A227",
    upperGlassTop: "rgba(244, 233, 208, 0.30)",
    upperGlassBot: "rgba(27, 70, 92, 0.72)",
    upperBorder: "#C9A227",
    upperRail: "#F4E9D0",
    upperLabelColor: "#FBF5E6",
    accentCool: "#F4E9D0",
    accentHot: "#C8342B",
    slingFill: "rgba(200, 52, 43, 0.35)",
    flipperFill: "#F4E9D0",
    flipperStroke: "#C8342B",
    lowerTexture: `
      <!-- Cream retro deck border pinstripe & wave lines -->
      <rect x="${PX + 10}" y="${PY + 356}" width="${PW - 52}" height="${PH - 372}" rx="12" fill="none" stroke="#F4E9D0" stroke-width="1.2" opacity="0.28"/>
      <path d="M ${nx(0.08)} ${ny(0.71)} Q ${nx(0.25)} ${ny(0.69)} ${nx(0.45)} ${ny(0.71)} T ${nx(0.80)} ${ny(0.71)}" fill="none" stroke="rgba(244,233,208,0.18)" stroke-width="2"/>
    `,
    lowerElements: `
      <!-- Steep Harbor Ramp -->
      <path d="M ${nx(0.235)} ${ny(0.495)} Q ${nx(0.21)} ${ny(0.41)} ${nx(0.14)} ${ny(0.33)}" fill="none" stroke="#C9A227" stroke-width="16" opacity="0.28" stroke-linecap="round"/>
      <path d="M ${nx(0.235)} ${ny(0.495)} Q ${nx(0.21)} ${ny(0.41)} ${nx(0.14)} ${ny(0.33)}" fill="none" stroke="#F4E9D0" stroke-width="2.5" stroke-dasharray="5 3"/>
      <text x="${nx(0.235)}" y="${ny(0.522)}" text-anchor="middle" font-size="7.5" font-weight="800" fill="#F4E9D0">HARBOR RAMP</text>

      <!-- 4-bank Lighthouse Drop Targets -->
      ${[0.36, 0.42, 0.48, 0.54].map((tx, i) => `
        <rect x="${(PX + tx * PW - 9).toFixed(1)}" y="${(PY + 0.615 * PH - 4).toFixed(1)}" width="18" height="8" rx="2" fill="${i % 2 === 0 ? '#C8342B' : '#F4E9D0'}" stroke="#C9A227" stroke-width="1.3"/>
      `).join("")}
      <text x="${nx(0.45)}" y="${ny(0.642)}" text-anchor="middle" font-size="7.5" font-weight="800" fill="#F4E9D0" letter-spacing="0.8">LIGHTHOUSE ×4</text>

      <!-- 2 Buoy Pop Bumpers -->
      ${[[0.62, 0.535], [0.72, 0.575]].map(([bx, by]) => `
        <circle cx="${nx(bx)}" cy="${ny(by)}" r="${rw(0.042)}" fill="#C8342B" stroke="#F4E9D0" stroke-width="2.5"/>
        <circle cx="${nx(bx)}" cy="${ny(by)}" r="${rw(0.020)}" fill="#C9A227"/>
      `).join("")}

      <!-- Right Outlane Kickback Saver -->
      <rect x="${nx(0.80)}" y="${ny(0.845)}" width="18" height="10" rx="3" fill="#C8342B" stroke="#F4E9D0" stroke-width="1.2"/>
      <text x="${nx(0.825)}" y="${ny(0.835)}" text-anchor="middle" font-size="6.8" font-weight="900" fill="#F4E9D0">KICK</text>

      <!-- Retro Compass Rose emblem -->
      <circle cx="${nx(0.45)}" cy="${ny(0.75)}" r="20" fill="rgba(244,233,208,0.12)" stroke="#C9A227" stroke-width="1.4"/>
      <text x="${nx(0.45)}" y="${ny(0.753)}" text-anchor="middle" font-size="7.5" font-weight="800" fill="#F4E9D0">FERRY</text>
    `,
    upperElements: `
      <!-- Top Bell Tower Scoop -->
      <circle cx="${nx(0.45)}" cy="${ny(0.105)}" r="${rw(0.036)}" fill="#1A1410" stroke="#C9A227" stroke-width="2.8"/>
      <text x="${nx(0.45)}" y="${ny(0.109)}" text-anchor="middle" font-size="9" fill="#C9A227">🔔</text>
      <text x="${nx(0.45)}" y="${ny(0.145)}" text-anchor="middle" font-size="7" font-weight="800" fill="#F4E9D0">BELL TOWER</text>

      <!-- 5 Island Rollover Gates in an arc -->
      ${[[0.21, 0.24, true], [0.32, 0.19, true], [0.45, 0.175, true], [0.58, 0.19, false], [0.69, 0.24, false]].map(([gx, gy, lit], i) => `
        <circle cx="${nx(gx)}" cy="${ny(gy)}" r="9" fill="${lit ? '#C8342B' : 'rgba(244,233,208,0.18)'}" stroke="#C9A227" stroke-width="1.5"/>
        <text x="${nx(gx)}" y="${ny(gy + 0.004)}" text-anchor="middle" font-size="8" font-weight="900" fill="#F4E9D0">${i + 1}</text>
      `).join("")}
      <text x="${nx(0.45)}" y="${ny(0.245)}" text-anchor="middle" font-size="7" font-weight="800" fill="#C9A227" letter-spacing="0.8">5 ISLAND GATES</text>

      <!-- Harbor Channel drop-hole -->
      <circle cx="${nx(0.155)}" cy="${ny(0.135)}" r="${rw(0.030)}" fill="#12100E" stroke="#F4E9D0" stroke-width="2"/>
    `,
    balls: [[0.52, 0.31, "upper"], [0.40, 0.72, "lower"]]
  },
  {
    file: "04-canyon-vault.png",
    name: "CANYON VAULT",
    tagline: "GOLD-RUSH · 4-BALL VAULT",
    subCaption: "Spiral Orbit → Asymmetric Mine Deck",
    upperDeckName: "MINE-SHAFT (ASYMMETRIC)",
    demoScore: "420,000",
    demoMult: "6×",
    pageBg: "#120B07",
    hudBg: "#160F0B",
    hudTitle: "#FFD34D",
    cabinetFrame: "#5C2C16",
    lowerBgTop: "#1F6B4F",
    lowerBgBot: "#144734",
    innerBorder: "#B8892B",
    railStroke: "#FFD34D",
    upperGlassTop: "rgba(193, 102, 60, 0.32)",
    upperGlassBot: "rgba(26, 18, 12, 0.74)",
    upperBorder: "#FFD34D",
    upperRail: "#E8C9A0",
    upperLabelColor: "#FFD34D",
    accentCool: "#FFD34D",
    accentHot: "#C1663C",
    slingFill: "rgba(193, 102, 60, 0.38)",
    flipperFill: "#FFD34D",
    flipperStroke: "#4A2A08",
    lowerTexture: `
      <!-- Canyon strata bands -->
      <path d="M ${PX} ${ny(0.56)} Q ${nx(0.45)} ${ny(0.53)} ${nx(0.88)} ${ny(0.57)}" fill="none" stroke="rgba(193,102,60,0.35)" stroke-width="8"/>
      <path d="M ${PX} ${ny(0.66)} Q ${nx(0.45)} ${ny(0.63)} ${nx(0.88)} ${ny(0.67)}" fill="none" stroke="rgba(232,201,160,0.14)" stroke-width="5"/>
    `,
    lowerElements: `
      <!-- Brass Spiral Left Orbit (wire-form helix outside left edge of upper plate) -->
      <path d="M ${nx(0.055)} ${ny(0.49)} C ${nx(0.02)} ${ny(0.42)} ${nx(0.095)} ${ny(0.36)} ${nx(0.055)} ${ny(0.28)} C ${nx(0.02)} ${ny(0.20)} ${nx(0.095)} ${ny(0.14)} ${nx(0.19)} ${ny(0.19)}" fill="none" stroke="#FFD34D" stroke-width="4" opacity="0.88"/>
      <text x="${nx(0.055)}" y="${ny(0.52)}" text-anchor="middle" font-size="6.8" font-weight="900" fill="#FFD34D">SPIRAL</text>

      <!-- Narrow Mine-Shaft Ramp (Right) -->
      <path d="M ${nx(0.66)} ${ny(0.495)} Q ${nx(0.71)} ${ny(0.40)} ${nx(0.76)} ${ny(0.33)}" fill="none" stroke="#FFD34D" stroke-width="11" opacity="0.28" stroke-linecap="round"/>
      <path d="M ${nx(0.66)} ${ny(0.495)} Q ${nx(0.71)} ${ny(0.40)} ${nx(0.76)} ${ny(0.33)}" fill="none" stroke="#FFD34D" stroke-width="2.2" stroke-dasharray="4 3"/>
      <text x="${nx(0.66)}" y="${ny(0.522)}" text-anchor="middle" font-size="7.2" font-weight="800" fill="#FFD34D">MINE RAMP</text>

      <!-- 4 Dynamite Standups T-N-T-! -->
      ${[[0.125, 0.56, "T"], [0.125, 0.62, "N"], [0.765, 0.56, "T"], [0.765, 0.62, "!"]].map(([dx, dy, ch]) => `
        <rect x="${(PX + dx * PW - 5).toFixed(1)}" y="${(PY + dy * PH - 11).toFixed(1)}" width="10" height="22" rx="2.5" fill="#C8342B" stroke="#FFD34D" stroke-width="1.3"/>
        <text x="${nx(dx)}" y="${(PY + dy * PH + 3).toFixed(1)}" text-anchor="middle" font-size="8.5" font-weight="900" fill="#FFD34D">${ch}</text>
      `).join("")}

      <!-- Cross-shot Vault Crack progress medallion -->
      <circle cx="${nx(0.45)}" cy="${ny(0.67)}" r="26" fill="rgba(184,137,43,0.18)" stroke="#FFD34D" stroke-width="1.8"/>
      <text x="${nx(0.45)}" y="${ny(0.665)}" text-anchor="middle" font-size="7.5" font-weight="900" fill="#FFD34D">VAULT</text>
      <text x="${nx(0.45)}" y="${ny(0.680)}" text-anchor="middle" font-size="7" font-weight="800" fill="#E8C9A0">CRACKS 3/4</text>
    `,
    customUpperGuides: `
      <line x1="${nx(0.12)}" y1="${ny(0.31)}" x2="${nx(0.255)}" y2="${ny(0.385)}" stroke="#E8C9A0" stroke-width="2.5" stroke-linecap="round"/>
      <line x1="${nx(0.78)}" y1="${ny(0.36)}" x2="${nx(0.62)}" y2="${ny(0.425)}" stroke="#E8C9A0" stroke-width="2.5" stroke-linecap="round"/>
    `,
    customUpperFlippers:
      flipperSvg(0.28, 0.395, 0.080, 0.018, 0.010, 28, false, "#FFD34D", "#4A2A08", true) +
      flipperSvg(0.585, 0.435, 0.095, 0.018, 0.010, 30, true, "#FFD34D", "#4A2A08", true),
    upperElements: `
      <!-- Vault Scoop + Vault Door (top-left) -->
      <circle cx="${nx(0.27)}" cy="${ny(0.10)}" r="${rw(0.034)}" fill="#120B07" stroke="#FFD34D" stroke-width="2.5"/>
      <line x1="${nx(0.22)}" y1="${ny(0.138)}" x2="${nx(0.32)}" y2="${ny(0.138)}" stroke="#C1663C" stroke-width="4" stroke-linecap="round"/>
      <text x="${nx(0.27)}" y="${ny(0.162)}" text-anchor="middle" font-size="7" font-weight="900" fill="#FFD34D">VAULT</text>

      <!-- Cart Lane cross-shot target -->
      <line x1="${nx(0.14)}" y1="${ny(0.19)}" x2="${nx(0.20)}" y2="${ny(0.19)}" stroke="#FFD34D" stroke-width="3"/>
      <text x="${nx(0.17)}" y="${ny(0.215)}" text-anchor="middle" font-size="6.5" font-weight="800" fill="#E8C9A0">CART</text>

      <!-- 3 Bouncing Gold-Nugget Bumpers -->
      ${[[0.42, 0.22], [0.53, 0.17], [0.60, 0.27]].map(([gx, gy]) => `
        <g filter="url(#glow)">
          <polygon points="${nx(gx)},${(PY + gy * PH - 13).toFixed(1)} ${(PX + gx * PW + 12).toFixed(1)},${(PY + gy * PH - 4).toFixed(1)} ${(PX + gx * PW + 9).toFixed(1)},${(PY + gy * PH + 11).toFixed(1)} ${(PX + gx * PW - 10).toFixed(1)},${(PY + gy * PH + 10).toFixed(1)} ${(PX + gx * PW - 13).toFixed(1)},${(PY + gy * PH - 3).toFixed(1)}" fill="#FFD34D" stroke="#FFF4C2" stroke-width="1.8"/>
        </g>
      `).join("")}
      <text x="${nx(0.52)}" y="${ny(0.32)}" text-anchor="middle" font-size="7" font-weight="800" fill="#FFD34D">GOLD NUGGETS</text>

      <!-- Dynamite Shaft drop-hole -->
      <circle cx="${nx(0.74)}" cy="${ny(0.115)}" r="${rw(0.030)}" fill="#120B07" stroke="#C1663C" stroke-width="2.2"/>
      <text x="${nx(0.74)}" y="${ny(0.155)}" text-anchor="middle" font-size="6.6" font-weight="800" fill="#E8C9A0">SHAFT</text>
    `,
    balls: [[0.35, 0.29, "upper"], [0.55, 0.72, "lower"], [0.36, 0.78, "lower"]]
  }
];

function renderHtml(t) {
  const lowerFlippers =
    flipperSvg(0.305, 0.905, 0.115, 0.022, 0.012, 30, false, t.flipperFill, t.flipperStroke, true) +
    flipperSvg(0.595, 0.905, 0.115, 0.022, 0.012, 30, true, t.flipperFill, t.flipperStroke, true);

  const lowerBalls = t.balls.filter((b) => b[2] === "lower").map((b) => ballSvg(b[0], b[1], "lower")).join("");
  const upperBalls = t.balls.filter((b) => b[2] === "upper").map((b) => ballSvg(b[0], b[1], "upper")).join("");

  return `<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
  html, body { margin: 0; padding: 0; width: ${VW}px; height: ${VH}px; background: ${t.pageBg}; overflow: hidden; font-family: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; }
</style>
</head>
<body>
<svg xmlns="http://www.w3.org/2000/svg" width="${VW}" height="${VH}" viewBox="0 0 ${VW} ${VH}">
  <defs>
    <linearGradient id="lowerBg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="${t.lowerBgTop}"/>
      <stop offset="100%" stop-color="${t.lowerBgBot}"/>
    </linearGradient>
    <linearGradient id="upperGlass" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="${t.upperGlassTop}"/>
      <stop offset="100%" stop-color="${t.upperGlassBot}"/>
    </linearGradient>
    <linearGradient id="dockGrad" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="rgba(10,14,20,0.92)"/>
      <stop offset="100%" stop-color="rgba(6,8,12,1)"/>
    </linearGradient>
    <radialGradient id="btnGrad" cx="35%" cy="30%" r="70%">
      <stop offset="0%" stop-color="#364152"/>
      <stop offset="100%" stop-color="#141923"/>
    </radialGradient>
    <radialGradient id="steelBall" cx="35%" cy="30%" r="65%">
      <stop offset="0%" stop-color="#ffffff"/>
      <stop offset="45%" stop-color="#c8d4e0"/>
      <stop offset="100%" stop-color="#586473"/>
    </radialGradient>
    <filter id="glow" x="-30%" y="-30%" width="160%" height="160%">
      <feGaussianBlur stdDeviation="2.5" result="blur"/>
      <feMerge><feMergeNode in="blur"/><feMergeNode in="SourceGraphic"/></feMerge>
    </filter>
    <filter id="softShadow" x="-15%" y="-15%" width="130%" height="130%">
      <feGaussianBlur stdDeviation="5"/>
    </filter>
    <filter id="btnShadow" x="-25%" y="-25%" width="150%" height="150%">
      <feDropShadow dx="0" dy="3" stdDeviation="4" flood-color="#000" flood-opacity="0.65"/>
    </filter>
  </defs>

  ${buildShellSvg(t)}
  ${t.lowerElements}
  ${lowerFlippers}
  ${lowerBalls}
  ${buildUpperDeckFrame(t, t.customUpperFlippers)}
  ${upperBalls}
  ${buildChromeAndControls(t)}
</svg>
</body>
</html>`;
}

const browser = await chromium.launch({ headless: true });
const page = await browser.newPage({ viewport: { width: VW, height: VH }, deviceScaleFactor: 2 });

for (const t of TABLES) {
  await page.setContent(renderHtml(t), { waitUntil: "load" });
  const outPath = path.join(__dirname, t.file);
  await page.screenshot({ path: outPath });
  console.log("Rendered:", outPath);
}

await browser.close();
