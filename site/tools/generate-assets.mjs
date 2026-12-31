// Genera los SVG de la landing (wordmark pixel-art, sprites y favicon) y
// sincroniza las capturas reales de docs/captures/v0.3 con site/assets.
// Uso: node site/tools/generate-assets.mjs
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const siteDir = join(dirname(fileURLToPath(import.meta.url)), "..");
const outDir = join(siteDir, "assets");
mkdirSync(outDir, { recursive: true });

// --- Capturas reales v0.3 (1650×720) → assets de la landing -------------------
const CAPTURES = {
  "screenshot-play.png": "spawn.png",
  "screenshot-action.png": "shot.png",
  "screenshot-wall.png": "wall.png",
  "screenshot-critical.png": "critical.png",
  "screenshot-over.png": "gameover.png",
};
const captureDir = join(siteDir, "..", "docs", "captures", "v0.3");
for (const [asset, source] of Object.entries(CAPTURES)) {
  const src = join(captureDir, source);
  if (!existsSync(src)) {
    console.warn(`captura ausente, se conserva la existente: ${src}`);
    continue;
  }
  copyFileSync(src, join(outDir, asset));
}

// --- Fuente pixel 5x7 (solo las letras necesarias) ---------------------------
const GLYPHS = {
  O: [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
  U: ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
  T: ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
  R: ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
  N: ["#...#", "##..#", "#.#.#", "#.#.#", "#..##", "#...#", "#...#"],
  D: ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
  E: ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
  A: [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
  H: ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
};

/** Devuelve los rects SVG de una palabra en pixel-art. */
function wordRects(word, { x0 = 0, y0 = 0, px = 12, color }) {
  const advance = px * 6;
  const rects = [];
  [...word].forEach((ch, i) => {
    const glyph = GLYPHS[ch];
    if (!glyph) return;
    glyph.forEach((row, gy) => {
      [...row].forEach((cell, gx) => {
        if (cell === "#") {
          const x = x0 + i * advance + gx * px;
          const y = y0 + gy * px;
          rects.push(`<rect x="${x}" y="${y}" width="${px}" height="${px}" fill="${color}"/>`);
        }
      });
    });
  });
  return rects.join("");
}

// --- Wordmark: OUTRUN (crema) / DEATH (rojo) apilados -------------------------
const wordmark = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 420 208" role="img" aria-label="Outrun Death">
<rect x="0" y="0" width="420" height="208" fill="none"/>
${wordRects("OUTRUN", { x0: 4, y0: 6, px: 12, color: "#F2EFE9" })}
${wordRects("DEATH", { x0: 40, y0: 110, px: 12, color: "#E53935" })}
<rect x="40" y="196" width="340" height="8" fill="#FF6D00"/>
</svg>
`;
writeFileSync(join(outDir, "wordmark.svg"), wordmark);

// --- Sprites fieles al pixel-art 24×24 de core/src/sprite_data.rs ---------------
// Se leen los datos Rust generados por core/tools/spritegen.mjs (misma fuente que
// usa el render) y se emiten como SVG con rects fusionados por fila.
const spriteData = readFileSync(
  join(dirname(fileURLToPath(import.meta.url)), "..", "..", "core", "src", "sprite_data.rs"),
  "utf8",
);

const palette = [...spriteData.matchAll(/\[(\d+), (\d+), (\d+)\], \/\/ \d+/g)].map(
  ([, r, g, b]) => `#${[r, g, b].map((n) => Number(n).toString(16).padStart(2, "0")).join("")}`,
);

/** Extrae el primer `Sprite { size, pixels }` de una constante de sprite_data.rs. */
function readSprite(constName) {
  const decl = spriteData.match(new RegExp(`pub const ${constName}[^=]*=([^;]+);`));
  if (!decl) throw new Error(`sprite no encontrado: ${constName}`);
  const size = Number(decl[1].match(/size: (\d+)/)[1]);
  const pixels = decl[1]
    .match(/pixels: &\[([^\]]+)\]/)[1]
    .split(",")
    .filter((s) => s.trim() !== "")
    .map(Number);
  return { size, pixels };
}

function spriteSvg(size, pixels) {
  const rects = [];
  for (let y = 0; y < size; y++) {
    let x = 0;
    while (x < size) {
      const c = pixels[y * size + x];
      if (c === 0) {
        x++;
        continue;
      }
      let len = 1;
      while (x + len < size && pixels[y * size + x + len] === c) len++;
      rects.push(`<rect x="${x}" y="${y}" width="${len}" height="1" fill="${palette[c]}"/>`);
      x += len;
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" shape-rendering="crispEdges" role="img" aria-label="sprite">${rects.join("")}</svg>\n`;
}

const SPRITES = {
  imp: "IMP_FRAMES",
  eye: "EYE_FRAMES",
  barrel: "BARREL_FRAMES",
  orb: "ORB_PATTERN",
};
for (const [name, constName] of Object.entries(SPRITES)) {
  const { size, pixels } = readSprite(constName);
  writeFileSync(join(outDir, `sprite-${name}.svg`), spriteSvg(size, pixels));
}

// --- Favicon: tres cuchilladas rojas/naranjas sobre negro -----------------------
const favicon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" shape-rendering="crispEdges">
<rect width="64" height="64" fill="#0B0B0F"/>
<rect x="12" y="14" width="6" height="30" fill="#E53935" transform="skewX(-18) translate(9 0)"/>
<rect x="26" y="10" width="6" height="36" fill="#FF6D00" transform="skewX(-18) translate(9 0)"/>
<rect x="40" y="8" width="6" height="38" fill="#E53935" transform="skewX(-18) translate(9 0)"/>
<rect x="14" y="52" width="36" height="4" fill="#F2EFE9"/>
</svg>
`;
writeFileSync(join(outDir, "favicon.svg"), favicon);

console.log("assets generados en", outDir);
