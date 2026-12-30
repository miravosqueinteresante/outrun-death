// Genera los SVG de la landing (wordmark pixel-art, sprites y favicon).
// Uso: node site/tools/generate-assets.mjs
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const outDir = join(dirname(fileURLToPath(import.meta.url)), "..", "assets");
mkdirSync(outDir, { recursive: true });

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

// --- Sprites fieles a core/src/raycast.rs --------------------------------------
const SPRITE_PALETTES = {
  imp: { R: "#E53935", D: "#8C201E", Y: "#FFD54F" },
  eye: { Y: "#FFD54F", P: "#181010" },
  barrel: { O: "#FF6D00", Y: "#FFB74D" },
  orb: { G: "#50FF78", W: "#FFFFFF" },
};
const SPRITE_PATTERNS = {
  imp: ["R......R", "RR....RR", "RRRRRRRR", "RYYRRYYR", "RRRRRRRR", ".RRRRRR.", ".RD..DR.", ".RR..RR."],
  eye: ["..YYYY..", ".YYYYYY.", "YYYYYYYY", "YYYPPYYY", "YYYPPYYY", "YYYPPYYY", ".YYYYYY.", "..YYYY.."],
  barrel: ["..OOOO..", ".OYYYYO.", ".OOOOOO.", ".OYYYYO.", ".OOOOOO.", ".OYYYYO.", ".OOOOOO.", "..OOOO.."],
  orb: [".GG.", "GWWG", "GWWG", ".GG."],
};
for (const [name, rows] of Object.entries(SPRITE_PATTERNS)) {
  const size = rows.length;
  const palette = SPRITE_PALETTES[name];
  const rects = rows
    .flatMap((row, y) =>
      [...row].map((ch, x) =>
        palette[ch]
          ? `<rect x="${x}" y="${y}" width="1" height="1" fill="${palette[ch]}"/>`
          : "",
      ),
    )
    .join("");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" shape-rendering="crispEdges" role="img" aria-label="${name}">${rects}</svg>\n`;
  writeFileSync(join(outDir, `sprite-${name}.svg`), svg);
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
