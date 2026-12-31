// Generador de arte pixel-art 24x24 para Outrun Death v0.2.
// Rasteriza formas en una rejilla indexada, añade contorno oscuro automático
// y exporta (1) hoja BMP de previsualización y (2) datos Rust.
import { writeFileSync } from "node:fs";

const PAL = [
  null,       // 0 transparente
  "#120c10",  // 1 K contorno
  "#4a1012",  // 2 d marrón profundo
  "#8c1f1f",  // 3 r rojo oscuro
  "#d9342f",  // 4 R rojo
  "#ff5a45",  // 5 H rojo vivo
  "#e8d6b0",  // 6 b hueso
  "#b89a70",  // 7 s hueso sombra
  "#ffe066",  // 8 y amarillo
  "#ffffff",  // 9 w blanco
  "#1a1014",  // 10 p negro pupila
  "#ff6d00",  // 11 O naranja
  "#ffb020",  // 12 L ámbar
  "#2dff8a",  // 13 G verde extracción
  "#0f5c3a",  // 14 g verde oscuro
  "#3a3a4a",  // 15 M metal
  "#7a7a94",  // 16 m metal claro
  "#5a5560",  // 17 a púrpura gris
  "#8a8494",  // 18 A púrpura claro
  "#f4e6c8",  // 19 c crema
  "#c9b48a",  // 20 C crema sombra
  "#8a4f26",  // 21 W madera
  "#5c2f14",  // 22 N madera oscura
  "#5a0f0c",  // 23 F fuego profundo
  "#a8430a",  // 24 OD naranja oscuro
];

const K = 1, D = 2, r = 3, R = 4, H = 5, BONE = 6, BS = 7, Y = 8, W = 9, P = 10, O = 11,
  L = 12, G = 13, g = 14, M = 15, m = 16, A = 17, AL = 18, C = 19, CS = 20, WOOD = 21,
  WOODD = 22;

function makeGrid(w = 24, h = 24) {
  return { w, h, px: new Uint8Array(w * h) };
}
function setPx(g, x, y, c) {
  x = Math.floor(x); y = Math.floor(y);
  if (x < 0 || y < 0 || x >= g.w || y >= g.h) return;
  g.px[y * g.w + x] = c;
}
function rect(g, x0, y0, x1, y1, c) {
  for (let y = Math.floor(y0); y <= Math.floor(y1); y++)
    for (let x = Math.floor(x0); x <= Math.floor(x1); x++) setPx(g, x, y, c);
}
function ellipse(g, cx, cy, rx, ry, c) {
  for (let y = 0; y < g.h; y++)
    for (let x = 0; x < g.w; x++) {
      const dx = (x + 0.5 - cx) / rx, dy = (y + 0.5 - cy) / ry;
      if (dx * dx + dy * dy <= 1) setPx(g, x, y, c);
    }
}
function poly(g, pts, c) {
  for (let y = 0; y < g.h; y++)
    for (let x = 0; x < g.w; x++) {
      const px = x + 0.5, py = y + 0.5;
      let inside = false;
      for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
        const [xi, yi] = pts[i], [xj, yj] = pts[j];
        if ((yi > py) !== (yj > py) && px < ((xj - xi) * (py - yi)) / (yj - yi) + xi) inside = !inside;
      }
      if (inside) setPx(g, x, y, c);
    }
}
function mirrorX(pts) { return pts.map(([x, y]) => [24 - x, y]); }
function outline(g, c = K) {
  const src = g.px.slice();
  const at = (x, y) => (x < 0 || y < 0 || x >= g.w || y >= g.h ? 0 : src[y * g.w + x]);
  for (let y = 0; y < g.h; y++)
    for (let x = 0; x < g.w; x++) {
      if (src[y * g.w + x] !== 0) continue;
      if (at(x - 1, y) || at(x + 1, y) || at(x, y - 1) || at(x, y + 1)) g.px[y * g.w + x] = c;
    }
}
function mirror(g) {
  const out = makeGrid(g.w, g.h);
  for (let y = 0; y < g.h; y++)
    for (let x = 0; x < g.w; x++) out.px[y * g.w + x] = g.px[y * g.w + (g.w - 1 - x)];
  return out;
}

// ---------------------------------------------------------------- IMP (24x24)
function impFrame(pose) {
  const g = makeGrid();
  const bob = pose === "walkB" ? -1 : 0;
  const attack = pose === "attack";

  // Patas
  if (pose === "walkA") {
    rect(g, 8, 19, 10, 22, r); rect(g, 13, 19, 15, 22, r);
    poly(g, [[7, 22], [9, 22], [8, 23.6]], BONE); poly(g, [[10, 22], [11, 22], [10.5, 23.6]], BONE);
    poly(g, [[13, 22], [15, 22], [14, 23.6]], BONE); poly(g, [[16, 22], [17, 22], [16.5, 23.6]], BONE);
  } else if (pose === "walkB") {
    rect(g, 8, 19, 10, 21, r); rect(g, 13, 19, 15, 22, r);
    poly(g, [[6, 21], [8, 21], [7, 22.6]], BONE); poly(g, [[9, 21], [11, 21], [10, 22.6]], BONE);
    poly(g, [[13, 22], [15, 22], [14, 23.6]], BONE); poly(g, [[16, 22], [18, 22], [17, 23.6]], BONE);
  } else {
    rect(g, 7, 19, 10, 22, r); rect(g, 13, 19, 16, 22, r);
    poly(g, [[6, 22], [8, 22], [7, 23.6]], BONE); poly(g, [[9, 22], [11, 22], [10, 23.6]], BONE);
    poly(g, [[13, 22], [15, 22], [14, 23.6]], BONE); poly(g, [[16, 22], [18, 22], [17, 23.6]], BONE);
  }

  // Torso encorvado
  ellipse(g, 12, 15.5 + bob, 5.4, 5.0, r);
  ellipse(g, 11.6, 15.0 + bob, 3.6, 3.9, R);
  ellipse(g, 10.8, 14.0 + bob, 1.6, 1.9, H); // brillo pectoral
  ellipse(g, 13, 18.4 + bob, 3.6, 1.6, D);   // sombra bajo vientre

  // Brazos
  if (!attack) {
    ellipse(g, 4.6, 14.5 + bob, 3.1, 3.5, r);
    ellipse(g, 19.4, 14.5 + bob, 3.1, 3.5, r);
    ellipse(g, 4.2, 14.0 + bob, 1.8, 2.0, R);
    ellipse(g, 19.8, 14.0 + bob, 1.8, 2.0, R);
    ellipse(g, 3.4, 19.2 + bob, 2.3, 2.8, r);
    ellipse(g, 20.6, 19.2 + bob, 2.3, 2.8, r);
    // garras izquierda
    for (const [x, y] of [[1.2, 21.2], [3.0, 21.8], [4.8, 21.4]]) poly(g, [[x, y], [x + 1.4, y], [x + 0.7, y + 2.4]], BONE);
    for (const [x, y] of [[18.4, 21.4], [20.2, 21.8], [22.0, 21.2]]) poly(g, [[x, y], [x + 1.4, y], [x + 0.7, y + 2.4]], BONE);
  } else {
    // ataque: brazos alzados con garras hacia delante
    ellipse(g, 4.6, 12.4, 3.1, 3.4, r);
    ellipse(g, 19.4, 12.4, 3.1, 3.4, r);
    ellipse(g, 3.8, 11.6, 1.9, 2.0, R);
    ellipse(g, 20.2, 11.6, 1.9, 2.0, R);
    ellipse(g, 2.6, 9.0, 2.3, 2.6, r);
    ellipse(g, 21.4, 9.0, 2.3, 2.6, r);
    for (const [x, y] of [[0.4, 5.8], [2.0, 5.4], [3.6, 5.8]]) poly(g, [[x, y], [x + 1.3, y], [x + 0.6, y + 2.4]], BONE);
    for (const [x, y] of [[18.6, 5.8], [20.2, 5.4], [21.8, 5.8]]) poly(g, [[x, y], [x + 1.3, y], [x + 0.6, y + 2.4]], BONE);
  }

  // Cabeza
  ellipse(g, 12, 9.6 + bob, 4.8, 4.4, R);
  ellipse(g, 12, 11.6 + bob, 4.0, 2.2, r);
  ellipse(g, 11.4, 8.2 + bob, 2.0, 1.4, H); // brillo frente

  // Cuernos (hueso) simétricos
  const hornL = [[8.2, 7.2], [6.0, 6.4], [3.2, 4.6], [1.2, 1.6], [3.4, 0.4], [6.4, 3.2], [9.4, 5.6]];
  poly(g, hornL, BONE);
  poly(g, [[7.6, 6.4], [5.2, 5.4], [3.4, 3.0], [4.4, 2.4], [6.6, 4.6]], BS);
  poly(g, mirrorX(hornL), BONE);
  poly(g, mirrorX([[7.6, 6.4], [5.2, 5.4], [3.4, 3.0], [4.4, 2.4], [6.6, 4.6]]), BS);

  // Ceja fruncida + ojos
  const eyeL = attack ? [[8.0, 8.6], [11.2, 8.2], [11.2, 10.2], [8.8, 10.6]] : [[8.4, 8.8], [11.2, 8.4], [11.2, 10.0], [9.0, 10.4]];
  poly(g, eyeL, Y); poly(g, mirrorX(eyeL), Y);
  setPx(g, 9, 9 + bob, P); setPx(g, 15, 9 + bob, P);
  poly(g, [[7.4, 8.0 + bob], [11.6, 7.6 + bob], [11.6, 8.4 + bob], [7.8, 8.8 + bob]], D);
  poly(g, mirrorX([[7.4, 8.0 + bob], [11.6, 7.6 + bob], [11.6, 8.4 + bob], [7.8, 8.8 + bob]]), D);

  // Boca con colmillos
  if (attack) {
    ellipse(g, 12, 12.4 + bob, 3.4, 2.4, P);
    for (const x of [9.6, 11.2, 12.8, 14.4]) poly(g, [[x, 10.2 + bob], [x + 1.2, 10.2 + bob], [x + 0.6, 12.0 + bob]], BONE);
    for (const x of [10.4, 12.0, 13.6]) poly(g, [[x, 14.4 + bob], [x + 1.2, 14.4 + bob], [x + 0.6, 12.8 + bob]], BONE);
  } else {
    poly(g, [[9.0, 12.2 + bob], [15.0, 12.2 + bob], [14.2, 13.4 + bob], [9.8, 13.4 + bob]], P);
    for (const x of [9.8, 11.4, 13.0, 14.2]) setPx(g, x, Math.round(12.2 + bob), BONE);
    setPx(g, 11, Math.round(13.2 + bob), BONE); setPx(g, 13, Math.round(13.2 + bob), BONE);
  }

  outline(g);
  return g;
}

// ---------------------------------------------------------------- OJO (24x24)
function eyeFrame(charge) {
  const g = makeGrid();
  // Tendones inferiores
  poly(g, [[9, 20], [11, 20], [10.5, 23.5], [8.5, 23.5]], A);
  poly(g, [[12, 20.5], [14, 20.5], [14.8, 23.5], [12.6, 23.5]], A);
  poly(g, [[6.5, 18], [8.5, 20], [6.8, 22.6], [5.2, 21.6]], A);
  // Globo ocular
  ellipse(g, 12, 12.4, 8.6, 8.4, C);
  ellipse(g, 11.4, 11.6, 8.0, 7.9, C + 0); // base crema
  ellipse(g, 11.4, 11.6, 8.0, 7.9, C);
  // Recolorear: usamos C como crema (19) y CS (20) como sombra
  ellipse(g, 12, 12.4, 8.6, 8.4, CS);
  ellipse(g, 11.4, 11.4, 8.1, 8.0, C);
  // Sombra inferior derecha
  ellipse(g, 13.6, 14.6, 6.4, 5.8, CS);
  ellipse(g, 11.4, 11.2, 7.4, 7.4, C);
  // Iris
  const ir = charge ? 5.0 : 4.4;
  ellipse(g, 12, 12.2, ir + 0.6, ir + 0.6, O);
  ellipse(g, 12, 12.2, ir, ir, L);
  ellipse(g, 12, 12.2, ir - 1.3, ir - 1.3, Y);
  // Pupila
  const pr = charge ? 2.1 : 1.5;
  ellipse(g, 12, 12.2, pr, pr, P);
  // Brillo especular
  ellipse(g, 9.4, 9.4, 1.5, 1.2, W);
  setPx(g, 8, 11, W); setPx(g, 8, 12, W);
  if (charge) { ellipse(g, 15.4, 15.6, 1.0, 1.0, W); }
  // Párpado blindado superior
  poly(g, [[3.2, 8.6], [4.2, 5.2], [8.0, 2.8], [12, 2.0], [16.0, 2.8], [19.8, 5.2], [20.8, 8.6],
           [18.4, 7.4], [15.0, 6.6], [12, 6.4], [9.0, 6.6], [5.6, 7.4]], A);
  poly(g, [[5.2, 6.2], [8.4, 3.9], [12, 3.2], [15.6, 3.9], [18.8, 6.2], [15.4, 5.2], [12, 4.9], [8.6, 5.2]], AL);
  ellipse(g, 6.4, 6.6, 1.0, 1.0, AL);
  ellipse(g, 17.6, 6.6, 1.0, 1.0, AL);
  ellipse(g, 6.4, 6.6, 0.5, 0.5, A);
  ellipse(g, 17.6, 6.6, 0.5, 0.5, A);

  outline(g);
  return g;
}

// ---------------------------------------------------------------- BARRIL (24x24)
function barrelFrame(pulse) {
  const g = makeGrid();
  // Cuerpo del bidón
  rect(g, 5, 4, 18, 22, O);
  // Sombra derecha (naranja oscuro) y luz izquierda
  rect(g, 16, 5, 18, 21, 24);
  rect(g, 5, 5, 6, 21, L);
  // Tapas metálicas superior e inferior
  ellipse(g, 12, 4.6, 7.2, 2.0, M);
  ellipse(g, 12, 4.2, 6.4, 1.4, m);
  ellipse(g, 12, 4.6, 4.6, 1.0, M);
  ellipse(g, 12, 21.6, 7.2, 2.0, M);
  ellipse(g, 12, 21.4, 6.2, 1.2, M);
  // Aros metálicos
  rect(g, 5, 7, 18, 8, M); rect(g, 5, 7, 18, 7, m);
  rect(g, 5, 18, 18, 19, M); rect(g, 5, 18, 18, 18, m);
  // Franja de peligro (franjas diagonales amarillo/negro)
  for (let y = 10; y <= 15; y++)
    for (let x = 5; x <= 18; x++) {
      const stripe = (x + y) % 5 < 2 ? (pulse ? Y : L) : P;
      setPx(g, x, y, stripe);
    }
  // Sombra lateral derecha sobre la franja
  for (let y = 10; y <= 15; y++) for (let x = 16; x <= 18; x++) if (g.px[y * 24 + x] !== 0) setPx(g, x, y, 24);
  // Válvula superior con brillo
  rect(g, 10, 1, 13, 3, M);
  ellipse(g, 12, 1.6, 2.2, 1.4, pulse ? Y : L);
  if (pulse) { ellipse(g, 12, 1.6, 1.2, 0.8, W); }
  // Remaches
  for (const x of [6, 17]) { setPx(g, x, 8, m); }
  setPx(g, 6, 19, m); setPx(g, 17, 19, m);

  outline(g);
  return g;
}

// ---------------------------------------------------------------- PROYECTIL (8x8) / ORBE (12x12)
function projectileFrame(f) {
  const g = makeGrid(8, 8);
  ellipse(g, 4, 4, 3.6, 3.6, O);
  ellipse(g, 4, 4, f ? 3.0 : 2.6, f ? 3.0 : 2.6, L);
  ellipse(g, 4, 4, f ? 1.9 : 1.4, f ? 1.9 : 1.4, Y);
  ellipse(g, 4, 4, f ? 1.1 : 0.8, f ? 1.1 : 0.8, W);
  return g;
}
function orbFrame(f) {
  const g = makeGrid(12, 12);
  ellipse(g, 6, 6, 5.2, 5.2, g);
  ellipse(g, 6, 6, 4.2, 4.2, G);
  ellipse(g, 6, 6, 2.6, 2.6, "#7dffb0" === "#7dffb0" ? G : G);
  ellipse(g, 6, 6, 1.6, 1.6, W);
  // Anillo orbitando
  const pts = f ? [[2, 2], [3, 1], [4, 1]] : [[8, 2], [9, 3], [10, 4]];
  for (const [x, y] of pts) setPx(g, x, y, W);
  const pts2 = f ? [[8, 9], [9, 8], [10, 7]] : [[2, 9], [1, 8], [1, 7]];
  for (const [x, y] of pts2) setPx(g, x, y, L);
  return g;
}

// ---------------------------------------------------------------- Export
const frames = {
  imp: [impFrame("walkA"), impFrame("walkB"), impFrame("attack")],
  eye: [eyeFrame(false), eyeFrame(true)],
  barrel: [barrelFrame(false), barrelFrame(true)],
  projectile: [projectileFrame(0), projectileFrame(1)],
  orb: [orbFrame(0), orbFrame(1)],
};

function hexToRgb(h) { return [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)]; }
const PALRGB = PAL.map((h) => (h ? hexToRgb(h) : null));

// Hoja de previsualización BMP (fondo #20232c) escalada 8x
const scale = 8, pad = 8, rows = [["imp", frames.imp], ["eye", frames.eye], ["barrel", frames.barrel], ["projectile", frames.projectile], ["orb", frames.orb]];
const cell = 24 * scale + pad;
const sheetW = 3 * cell + pad, sheetH = 5 * cell + pad;
const img = Buffer.alloc(sheetW * sheetH * 3);
for (let i = 0; i < sheetW * sheetH; i++) { img[i * 3] = 0x2c; img[i * 3 + 1] = 0x23; img[i * 3 + 2] = 0x20; }
rows.forEach(([, list], ri) => {
  list.forEach((g, ci) => {
    for (let y = 0; y < g.h; y++)
      for (let x = 0; x < g.w; x++) {
        const c = g.px[y * g.w + x];
        if (!c) continue;
        const rgb = PALRGB[c];
        for (let sy = 0; sy < scale; sy++)
          for (let sx = 0; sx < scale; sx++) {
            const X = pad + ci * cell + x * scale + sx, Y = pad + ri * cell + y * scale + sy;
            const o = (Y * sheetW + X) * 3;
            img[o] = rgb[2]; img[o + 1] = rgb[1]; img[o + 2] = rgb[0]; // BGR
          }
      }
  });
});
// BMP 24-bit bottom-up
const rowSize = Math.ceil((sheetW * 3) / 4) * 4;
const bmp = Buffer.alloc(54 + rowSize * sheetH);
bmp.write("BM", 0); bmp.writeUInt32LE(54 + rowSize * sheetH, 2); bmp.writeUInt32LE(54, 10);
bmp.writeUInt32LE(40, 14); bmp.writeInt32LE(sheetW, 18); bmp.writeInt32LE(sheetH, 22);
bmp.writeUInt16LE(1, 26); bmp.writeUInt16LE(24, 28); bmp.writeUInt32LE(rowSize * sheetH, 34);
for (let y = 0; y < sheetH; y++) {
  const srcY = sheetH - 1 - y;
  for (let x = 0; x < sheetW; x++) {
    const s = (srcY * sheetW + x) * 3, d = 54 + y * rowSize + x * 3;
    bmp[d] = img[s]; bmp[d + 1] = img[s + 1]; bmp[d + 2] = img[s + 2];
  }
}
writeFileSync(process.argv[2] || "sprites-preview.bmp", bmp);

// Salida Rust
let rs = "// GENERADO por spritegen.mjs — no editar a mano.\n// Sprites pixel-art indexados (0 = transparente).\n\n";
rs += `pub const PALETTE: [[u8; 3]; ${PAL.length}] = [\n`;
for (let i = 0; i < PAL.length; i++) {
  const rgb = PALRGB[i];
  rs += `    [${rgb ? rgb.join(", ") : "0, 0, 0"}], // ${i}\n`;
}
rs += "];\n\n";
rs += "pub struct Sprite {\n    pub size: usize,\n    pub pixels: &'static [u8],\n}\n\n";
for (const [name, list] of Object.entries(frames)) {
  if (name === "projectile" || name === "orb") continue;
  rs += `pub const ${name.toUpperCase()}_FRAMES: [Sprite; ${list.length}] = [\n`;
  for (const g of list) {
    rs += `    Sprite { size: ${g.w}, pixels: &[${Array.from(g.px).join(",")}] },\n`;
  }
  rs += "];\n\n";
}
for (const name of ["projectile", "orb"]) {
  rs += `pub const ${name.toUpperCase()}_PATTERN: Sprite = Sprite { size: ${frames[name][0].w}, pixels: &[${Array.from(frames[name][0].px).join(",")}] };\n`;
  rs += `pub const ${name.toUpperCase()}_PATTERN_B: Sprite = Sprite { size: ${frames[name][1].w}, pixels: &[${Array.from(frames[name][1].px).join(",")}] };\n`;
}
writeFileSync(process.argv[3] || "sprite_data.rs", rs);
console.log("ok", sheetW, sheetH);
