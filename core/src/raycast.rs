//! Raycaster DDA por software (v0.2): texturas procedurales 32×32, sprites
//! pixel-art indexados y animados, muro de muerte ardiente y fondo con gradientes.
//!
//! Convención: ángulo 0 mira al este (+X); el ángulo crece hacia el sur (+Y).
//! `cast_ray` devuelve distancia perpendicular a la cámara (sin efecto ojo de pez).

use crate::config::{
    EYE_CHARGE_MS, FOV, IMP_ATTACK_COOLDOWN_MS, ORB_WORLD_SIZE, PARTICLE_WORLD_SIZE, PK_BLOOD,
    PK_EMBER, PK_PLASMA, TILE_COUNT, VIEW_H, VIEW_W,
};
use crate::entities::EntityKind;
use crate::map::Map;
use crate::sprite_data::{
    Sprite, BARREL_FRAMES, EYE_FRAMES, IMP_FRAMES, ORB_PATTERN, ORB_PATTERN_B, PALETTE,
    PROJECTILE_PATTERN, PROJECTILE_PATTERN_B,
};
use crate::state::GameState;

const TEXTURE_SIZE: usize = 32;

/// Distancia a partir de la cual la niebla deja la pared casi negra.
const MAX_SHADE_DIST: f32 = 16.0;
const MIN_SHADE: f32 = 0.08;

/// Altura/ancho en celdas del sprite de una entidad (piso a techo = 1.0).
const SPRITE_WORLD_SIZE: f32 = 0.85;
/// Tamaño en celdas de los proyectiles.
const PROJECTILE_WORLD_SIZE: f32 = 0.24;
/// Ventana tras golpear en la que el Imp muestra la pose de ataque.
const IMP_ATTACK_POSE_MS: u32 = IMP_ATTACK_COOLDOWN_MS - 220;

/// Patrones 2×2 de partículas (índices de `PALETTE`).
const PARTICLE_SPARK: Sprite = Sprite { size: 2, pixels: &[8, 8, 8, 8] };
const PARTICLE_BLOOD: Sprite = Sprite { size: 2, pixels: &[5, 5, 5, 5] };
const PARTICLE_EMBER: Sprite = Sprite { size: 2, pixels: &[11, 11, 11, 11] };
const PARTICLE_PLASMA: Sprite = Sprite { size: 2, pixels: &[12, 12, 12, 12] };

/// Paleta del muro de muerte (brasa oscura → rojo → naranja → ámbar).
/// Sin blanco/crema de base: la crema aparece solo como chispas dispersas
/// (`FIRE_CREAM`), para que el muro se lea rojo/naranja y no como una pared
/// amarilla clara.
const FIRE_PALETTE: [[u8; 3]; 5] = [
    [58, 10, 10],
    [120, 18, 12],
    [188, 34, 14],
    [242, 78, 16],
    [255, 150, 34],
];
/// Chispa clara ocasional (≤ ~10 % de la superficie del muro).
const FIRE_CREAM: [u8; 3] = [255, 234, 180];

/// Resultado de un rayo DDA.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// Distancia perpendicular al plano de cámara (en celdas).
    pub distance: f32,
    /// 0 = cara X (pared vertical en pantalla), 1 = cara Y.
    pub side: u8,
    /// Tile de la celda impactada (`TILE_*`).
    pub tile: u8,
    pub map_x: i32,
    pub map_y: i32,
    pub hit: bool,
}

/// Lanza un rayo DDA desde (origin_x, origin_y) en dirección (dir_x, dir_y).
pub fn cast_ray(map: &Map, origin_x: f32, origin_y: f32, dir_x: f32, dir_y: f32) -> RayHit {
    let mut map_x = origin_x.floor() as i32;
    let mut map_y = origin_y.floor() as i32;

    let delta_x = if dir_x.abs() < 1e-9 {
        f32::INFINITY
    } else {
        (1.0 / dir_x).abs()
    };
    let delta_y = if dir_y.abs() < 1e-9 {
        f32::INFINITY
    } else {
        (1.0 / dir_y).abs()
    };

    let (step_x, mut side_dist_x) = if dir_x < 0.0 {
        (-1, (origin_x - map_x as f32) * delta_x)
    } else {
        (1, (map_x as f32 + 1.0 - origin_x) * delta_x)
    };
    let (step_y, mut side_dist_y) = if dir_y < 0.0 {
        (-1, (origin_y - map_y as f32) * delta_y)
    } else {
        (1, (map_y as f32 + 1.0 - origin_y) * delta_y)
    };

    // Límite de seguridad: la arena está amurallada y siempre hay impacto.
    for _ in 0..256 {
        let side = if side_dist_x < side_dist_y {
            side_dist_x += delta_x;
            map_x += step_x;
            0u8
        } else {
            side_dist_y += delta_y;
            map_y += step_y;
            1u8
        };

        if map.is_wall(map_x, map_y) {
            let distance = if side == 0 {
                side_dist_x - delta_x
            } else {
                side_dist_y - delta_y
            };
            return RayHit {
                distance: distance.max(0.0),
                side,
                tile: map.tile(map_x, map_y),
                map_x,
                map_y,
                hit: true,
            };
        }
    }

    RayHit {
        distance: MAX_SHADE_DIST,
        side: 0,
        tile: crate::config::TILE_PANEL,
        map_x,
        map_y,
        hit: false,
    }
}

/// Factor de sombreado por distancia (1 = cerca, MIN_SHADE = lejos).
#[inline]
fn shade_factor(distance: f32) -> f32 {
    (1.0 - distance / MAX_SHADE_DIST).clamp(MIN_SHADE, 1.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn hash2(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

/// Genera las texturas procedurales 32×32 de los tiles 1..=4 (tabla indexada por tile).
fn build_textures() -> Vec<[u8; 3]> {
    let n = TEXTURE_SIZE * TEXTURE_SIZE;
    let mut tex = vec![[0u8; 3]; TILE_COUNT * n];
    let mut put = |tile: usize, x: usize, y: usize, c: [u8; 3]| {
        tex[tile * n + y * TEXTURE_SIZE + x] = c;
    };

    // Tile 1 — panel metálico: placas 16×16 con juntas, remaches y franja roja.
    for y in 0..32 {
        for x in 0..32 {
            let h = hash2(x as u32, y as u32);
            let mut c = [58, 58, 74];
            if x % 16 == 0 || y % 16 == 0 {
                c = [22, 22, 30];
            } else if (x % 16 == 2 || x % 16 == 13) && (y % 16 == 2 || y % 16 == 13) {
                c = [122, 122, 148]; // remache
            } else if (x % 16 == 3 || x % 16 == 14) && (y % 16 == 3 || y % 16 == 14) {
                c = [34, 34, 46]; // sombra del remache
            }
            if y == 30 || y == 31 {
                c = [122, 29, 29];
            } else if h % 19 == 0 {
                c = [46, 46, 60]; // desgaste
            }
            put(1, x, y, c);
        }
    }

    // Tile 2 — ladrillo carmesí con mortero, luz superior y variación por ladrillo.
    for y in 0..32 {
        for x in 0..32 {
            let row = y / 4;
            let offset = if row % 2 == 0 { 0 } else { 4 };
            let bx = (x + offset) % 8;
            let by = y % 4;
            let c = if by == 3 || bx == 7 {
                [30, 12, 15] // mortero
            } else {
                let h = hash2(((x + offset) / 8) as u32, row as u32);
                let mut b = if h % 5 == 0 { [104, 26, 26] } else { [122, 29, 29] };
                if by == 0 {
                    b = [168, 40, 31];
                } else if by == 2 {
                    b = [90, 21, 23];
                } else if bx == 0 {
                    b = [148, 34, 30];
                }
                b
            };
            put(2, x, y, c);
        }
    }

    // Tile 3 — pilar de peligro: franjas diagonales naranja/negro con biseles.
    for y in 0..32 {
        for x in 0..32 {
            let stripe = ((x + y) / 6) % 2 == 0;
            let mut c = if stripe { [255, 109, 0] } else { [26, 20, 24] };
            if !(2..=29).contains(&y) {
                c = [58, 58, 74];
            } else if y == 2 || y == 29 {
                c = [22, 22, 30];
            } else if x < 2 && stripe {
                c = [255, 176, 32];
            }
            put(3, x, y, c);
        }
    }

    // Tile 4 — compuerta de extracción: marco metálico + chevrones verdes hacia el este.
    for y in 0..32 {
        for x in 0..32 {
            let frame = !(3..=28).contains(&x) || !(3..=28).contains(&y);
            let c = if frame {
                if x == 0 || y == 0 || x == 31 || y == 31 {
                    [16, 16, 22]
                } else if (x == 3 || x == 28) && (y == 3 || y == 28) {
                    [255, 176, 32] // remache ámbar
                } else if x == 1 || y == 1 {
                    [122, 122, 148]
                } else {
                    [30, 30, 40]
                }
            } else if y == 5 || y == 6 || y == 25 || y == 26 {
                [255, 176, 32] // bandas de peligro ámbar
            } else {
                let dy = (y as i32 - 16).abs();
                let v = (x as i32 + dy) % 8;
                if v < 3 {
                    [45, 255, 138]
                } else if v < 4 {
                    [15, 138, 82]
                } else {
                    [12, 42, 28]
                }
            };
            put(4, x, y, c);
        }
    }
    tex
}

pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    /// Distancia perpendicular de la pared (o sprite más cercano) por columna.
    zbuf: [f32; VIEW_W as usize],
    /// Texturas 32×32 por tile (`TILE_COUNT` bloques).
    textures: Vec<[u8; 3]>,
}

impl Default for FrameBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameBuffer {
    pub fn new() -> Self {
        Self {
            width: VIEW_W,
            height: VIEW_H,
            pixels: vec![0u8; (VIEW_W * VIEW_H * 4) as usize],
            zbuf: [f32::MAX; VIEW_W as usize],
            textures: build_textures(),
        }
    }

    /// Rellena todo el framebuffer con un color RGBA opaco.
    pub fn clear(&mut self, r: u8, g: u8, b: u8) {
        let p = [r, g, b, 255];
        for px in self.pixels.as_chunks_mut::<4>().0 {
            *px = p;
        }
    }

    /// Renderiza el estado actual: fondo, paredes con textura, muro de muerte,
    /// entidades animadas, proyectiles, orbes y partículas. Sin alocaciones.
    pub fn render(&mut self, state: &GameState) {
        let width = self.width;
        let height = self.height;
        let player = &state.player;

        let dir_x = player.angle.cos();
        let dir_y = player.angle.sin();
        let plane_scale = (FOV * 0.5).tan();
        let plane_x = -dir_y * plane_scale;
        let plane_y = dir_x * plane_scale;
        // Distancia focal en píxeles: coherencia entre FOV horizontal y vertical.
        let focal = (width as f32 * 0.5) / plane_scale;
        let inv_det = 1.0 / (plane_x * dir_y - dir_x * plane_y);

        // 1) Fondo: techo y suelo con gradientes (relleno por filas).
        self.fill_background();

        // 2) Paredes: DDA + textura 32×32 + sombreado por cara y niebla.
        let tex_n = TEXTURE_SIZE as f32;
        for x in 0..width {
            let camera_x = 2.0 * x as f32 / width as f32 - 1.0;
            let ray_dir_x = dir_x + plane_x * camera_x;
            let ray_dir_y = dir_y + plane_y * camera_x;
            let hit = cast_ray(&state.map, player.x, player.y, ray_dir_x, ray_dir_y);
            let perp = hit.distance.max(1e-4);
            let line_height = focal / perp;
            let raw_top = (height as f32 - line_height) * 0.5;
            let top = raw_top.max(0.0) as u32;
            let bottom = ((height as f32 + line_height) * 0.5).min(height as f32) as u32;

            let hit_x = player.x + ray_dir_x * perp;
            let hit_y = player.y + ray_dir_y * perp;
            let u = if hit.side == 0 {
                (hit_y.rem_euclid(1.0) * tex_n) as usize
            } else {
                (hit_x.rem_euclid(1.0) * tex_n) as usize
            }
            .min(TEXTURE_SIZE - 1);

            let tile = (hit.tile as usize).min(TILE_COUNT - 1);
            let tex_base = tile * TEXTURE_SIZE * TEXTURE_SIZE;
            let shade = shade_factor(perp) * if hit.side == 0 { 1.0 } else { 0.80 };
            let step_v = tex_n / line_height.max(1e-3);

            for y in top..bottom {
                let v = (((y as f32 - raw_top) * step_v) as usize).min(TEXTURE_SIZE - 1);
                let rgb = self.textures[tex_base + v * TEXTURE_SIZE + u];
                let idx = ((y * width + x) * 4) as usize;
                self.pixels[idx] = (rgb[0] as f32 * shade) as u8;
                self.pixels[idx + 1] = (rgb[1] as f32 * shade) as u8;
                self.pixels[idx + 2] = (rgb[2] as f32 * shade) as u8;
                self.pixels[idx + 3] = 255;
            }
            self.zbuf[x as usize] = perp;
        }

        // 3) Muro de muerte: plano ardiente en x = wall_x con z-buffer.
        self.render_death_wall(state, dir_x, dir_y, plane_x, plane_y);

        // 4) Billboards: entidades animadas, proyectiles, orbes y partículas.
        self.render_sprites(state, dir_x, dir_y, plane_x, plane_y, inv_det, focal);
    }

    /// Techo (oscuro hacia el horizonte) y suelo (más claro hacia la cámara).
    fn fill_background(&mut self) {
        let w = self.width as usize;
        let h = self.height as usize;
        let half = h / 2;
        for y in 0..h {
            let px = if y < half {
                let t = y as f32 / half as f32; // 0 arriba .. 1 horizonte
                [
                    lerp(13.0, 2.0, t) as u8,
                    lerp(13.0, 2.0, t) as u8,
                    lerp(18.0, 4.0, t) as u8,
                    255,
                ]
            } else {
                let t = (y - half) as f32 / (h - half) as f32; // 0 horizonte .. 1 abajo
                [
                    lerp(22.0, 52.0, t) as u8,
                    lerp(22.0, 52.0, t) as u8,
                    lerp(28.0, 62.0, t) as u8,
                    255,
                ]
            };
            let row = &mut self.pixels[y * w * 4..(y + 1) * w * 4];
            for cell in row.as_chunks_mut::<4>().0 {
                *cell = px;
            }
        }
    }

    /// Cortina de fuego animada en el plano `x = wall_x` (una columna por píxel).
    fn render_death_wall(
        &mut self,
        state: &GameState,
        dir_x: f32,
        dir_y: f32,
        plane_x: f32,
        plane_y: f32,
    ) {
        let px = state.player.x;
        let py = state.player.y;
        let wx = state.wall_x;
        let w = self.width as f32;
        let h = self.height;
        let phase = (state.tick as f32) * 0.11;
        for x in 0..self.width {
            let camera_x = 2.0 * x as f32 / w - 1.0;
            let rdx = dir_x + plane_x * camera_x;
            if rdx.abs() < 1e-4 {
                continue;
            }
            let t = (wx - px) / rdx;
            if t <= 0.12 || t >= self.zbuf[x as usize] {
                continue;
            }
            let rdy = dir_y + plane_y * camera_x;
            let hy = py + rdy * t;
            if !(0.5..15.5).contains(&hy) {
                continue;
            }
            let shade = (1.0 - t / 18.0).clamp(0.55, 1.0);
            for y in 0..h {
                let v = y as f32 / h as f32; // 0 arriba .. 1 abajo
                let n1 = ((hy * 7.3 + y as f32 * 0.11 - phase).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
                let n2 = ((hy * 3.1 + y as f32 * 0.21 - phase * 1.7).sin() * 0.5 + 0.5)
                    .clamp(0.0, 1.0);
                let fire = (v * 2.1 + n1 * 0.9 + n2 * 1.1 - 0.45).clamp(0.0, 0.999);
                let ember = ((hy * 9.0 + y as f32 * 0.35 - phase * 2.3).sin() * 0.5 + 0.5)
                    .clamp(0.0, 1.0);
                let c = if ember > 0.95 {
                    FIRE_CREAM
                } else {
                    FIRE_PALETTE[(fire * 5.0) as usize]
                };
                let idx = ((y * self.width + x) * 4) as usize;
                self.pixels[idx] = (c[0] as f32 * shade) as u8;
                self.pixels[idx + 1] = (c[1] as f32 * shade) as u8;
                self.pixels[idx + 2] = (c[2] as f32 * shade) as u8;
                self.pixels[idx + 3] = 255;
            }
            self.zbuf[x as usize] = t;
        }
    }

    /// Proyecta entidades, proyectiles, orbes y partículas con el z-buffer actual.
    #[allow(clippy::too_many_arguments)]
    fn render_sprites(
        &mut self,
        state: &GameState,
        dir_x: f32,
        dir_y: f32,
        plane_x: f32,
        plane_y: f32,
        inv_det: f32,
        focal: f32,
    ) {
        let px = state.player.x;
        let py = state.player.y;
        let tick = state.tick;
        for e in &state.entities {
            if !e.alive {
                continue;
            }
            let frame: &Sprite = match e.kind {
                EntityKind::Imp => {
                    let dx = e.x - px;
                    let dy = e.y - py;
                    let in_range =
                        dx * dx + dy * dy <= crate::config::IMP_ATTACK_RANGE * crate::config::IMP_ATTACK_RANGE;
                    let telegraphing = e.acquire_ms > 0 && in_range;
                    if e.attack_cooldown_ms > IMP_ATTACK_POSE_MS || telegraphing {
                        &IMP_FRAMES[2]
                    } else if (e.anim_ms / 170) % 2 == 0 {
                        &IMP_FRAMES[0]
                    } else {
                        &IMP_FRAMES[1]
                    }
                }
                EntityKind::Eye => {
                    if e.fire_cooldown_ms < EYE_CHARGE_MS {
                        &EYE_FRAMES[1]
                    } else {
                        &EYE_FRAMES[0]
                    }
                }
                EntityKind::Barrel => {
                    if (e.anim_ms / 380) % 2 == 0 {
                        &BARREL_FRAMES[0]
                    } else {
                        &BARREL_FRAMES[1]
                    }
                }
            };
            self.draw_sprite(
                px,
                py,
                dir_x,
                dir_y,
                plane_x,
                plane_y,
                inv_det,
                focal,
                e.x,
                e.y,
                frame,
                SPRITE_WORLD_SIZE,
                e.hit_flash_ms > 0,
                false,
            );
        }
        for projectile in &state.projectiles {
            if !projectile.alive {
                continue;
            }
            let frame = if (tick / 3) % 2 == 0 {
                &PROJECTILE_PATTERN
            } else {
                &PROJECTILE_PATTERN_B
            };
            self.draw_sprite(
                px,
                py,
                dir_x,
                dir_y,
                plane_x,
                plane_y,
                inv_det,
                focal,
                projectile.x,
                projectile.y,
                frame,
                PROJECTILE_WORLD_SIZE,
                false,
                true,
            );
        }
        for orb in &state.orbs {
            let frame = if (tick / 6) % 2 == 0 {
                &ORB_PATTERN
            } else {
                &ORB_PATTERN_B
            };
            self.draw_sprite(
                px,
                py,
                dir_x,
                dir_y,
                plane_x,
                plane_y,
                inv_det,
                focal,
                orb.x,
                orb.y,
                frame,
                ORB_WORLD_SIZE,
                false,
                true,
            );
        }
        for particle in &state.particles {
            let frame = match particle.kind {
                PK_BLOOD => &PARTICLE_BLOOD,
                PK_EMBER => &PARTICLE_EMBER,
                PK_PLASMA => &PARTICLE_PLASMA,
                _ => &PARTICLE_SPARK,
            };
            self.draw_sprite(
                px,
                py,
                dir_x,
                dir_y,
                plane_x,
                plane_y,
                inv_det,
                focal,
                particle.x,
                particle.y,
                frame,
                PARTICLE_WORLD_SIZE,
                false,
                true,
            );
        }
    }

    /// Proyecta y dibuja un billboard indexado con oclusión por z-buffer y niebla.
    #[allow(clippy::too_many_arguments)]
    fn draw_sprite(
        &mut self,
        cam_x: f32,
        cam_y: f32,
        dir_x: f32,
        dir_y: f32,
        plane_x: f32,
        plane_y: f32,
        inv_det: f32,
        focal: f32,
        world_x: f32,
        world_y: f32,
        sprite: &Sprite,
        world_size: f32,
        flash: bool,
        floating: bool,
    ) {
        let rel_x = world_x - cam_x;
        let rel_y = world_y - cam_y;
        // Transformación cámara: X lateral, profundidad perpendicular al plano.
        let transform_x = inv_det * (dir_y * rel_x - dir_x * rel_y);
        let depth = inv_det * (-plane_y * rel_x + plane_x * rel_y);
        if depth <= 0.12 {
            return;
        }

        let w = self.width as f32;
        let h = self.height as f32;
        let screen_x = w * 0.5 * (1.0 + transform_x / depth);
        let size_px = focal * world_size / depth;
        if size_px < 1.0 {
            return;
        }
        let left = screen_x - size_px * 0.5;
        if left + size_px <= 0.0 || left >= w {
            return;
        }
        // Entidades: el sprite se apoya en el piso (misma proyección que las
        // paredes). Proyectiles/orbes/partículas: flotan a la altura de los ojos.
        let top = if floating {
            h * 0.5 - size_px * 0.5
        } else {
            h * 0.5 + focal * 0.5 / depth - size_px
        };
        let shade = shade_factor(depth);

        let x0 = (left.floor() as i32).max(0);
        let x1 = ((left + size_px).ceil() as i32).min(self.width as i32);
        let y0 = (top.floor() as i32).max(0);
        let y1 = ((top + size_px).ceil() as i32).min(self.height as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }

        // Cada texel del sprite cubre un rectángulo de `texel_px`; se rellenan
        // runs verticales por columna (clave para sprites grandes vistos de cerca).
        let size = sprite.size;
        let texel_px = size_px / size as f32;
        let inv_texel_px = 1.0 / texel_px;
        let stride = (self.width * 4) as usize;
        let max_y = y1;

        for x in x0..x1 {
            let cx = x as usize;
            if depth >= self.zbuf[cx] {
                continue;
            }
            let u = (((x as f32 - left) * inv_texel_px) as usize).min(size - 1);
            let mut drew = false;
            for v in 0..size {
                let texel = sprite.pixels[v * size + u] as usize;
                if texel == 0 {
                    continue;
                }
                let base = PALETTE[texel];
                let mut rgb = [base[0] as f32, base[1] as f32, base[2] as f32];
                if flash {
                    // Flash de impacto: mezcla hacia blanco.
                    for c in &mut rgb {
                        *c += (255.0 - *c) * 0.7;
                    }
                }
                let ya = ((top + v as f32 * texel_px).floor() as i32).max(y0);
                let yb = ((top + (v + 1) as f32 * texel_px).floor() as i32).min(max_y);
                if ya >= yb {
                    continue;
                }
                let pr = (rgb[0] * shade) as u8;
                let pg = (rgb[1] * shade) as u8;
                let pb = (rgb[2] * shade) as u8;
                let mut idx = ((ya as u32 * self.width + x as u32) * 4) as usize;
                for _ in ya..yb {
                    self.pixels[idx] = pr;
                    self.pixels[idx + 1] = pg;
                    self.pixels[idx + 2] = pb;
                    self.pixels[idx + 3] = 255;
                    idx += stride;
                }
                drew = true;
            }
            if drew {
                self.zbuf[cx] = depth;
            }
        }
    }

    #[inline]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let idx = ((y * self.width + x) * 4) as usize;
        [
            self.pixels[idx],
            self.pixels[idx + 1],
            self.pixels[idx + 2],
            self.pixels[idx + 3],
        ]
    }

    pub fn bytes(&self) -> &[u8] {
        &self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        IMP_ATTACK_COOLDOWN_MS, MAP_SIZE, PK_SPARK, VIEW_H, VIEW_W,
    };
    use crate::entities::{EntityKind, Projectile};
    use crate::map::Map;
    use crate::sectors::Orb;
    use crate::state::GameState;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-2
    }

    fn open_map() -> Map {
        let mut rows = ["#..............#"; MAP_SIZE];
        rows[0] = "################";
        rows[MAP_SIZE - 1] = "################";
        rows[15] = "################";
        Map::from_rows(&rows)
    }

    /// Estado con la plantilla del sector 1 vacía (sin enemigos de plantilla).
    /// Los tests de render usan la fila 8.0 como eje de cámara.
    fn blank_state() -> GameState {
        let mut s = GameState::new(1);
        s.entities.clear();
        s.player.y = 8.0;
        s
    }

    #[test]
    fn framebuffer_has_expected_size() {
        let fb = FrameBuffer::new();
        assert_eq!(fb.width, 320);
        assert_eq!(fb.height, 180);
        assert_eq!(fb.pixels.len(), 320 * 180 * 4);
    }

    #[test]
    fn clear_sets_rgb_and_alpha() {
        let mut fb = FrameBuffer::new();
        fb.clear(10, 20, 30);
        assert_eq!(&fb.pixels[0..4], &[10, 20, 30, 255]);
        assert_eq!(&fb.pixels[fb.pixels.len() - 4..], &[10, 20, 30, 255]);
    }

    // ------------------------------------------------------------ DDA

    #[test]
    fn cardinal_rays_hit_expected_walls() {
        let map = open_map();
        let east = cast_ray(&map, 7.5, 7.5, 1.0, 0.0);
        assert!(east.hit);
        assert_eq!((east.map_x, east.map_y), (15, 7));
        assert_eq!(east.side, 0);
        assert_eq!(east.tile, crate::config::TILE_PANEL);
        assert!(approx(east.distance, 7.5));

        let west = cast_ray(&map, 7.5, 7.5, -1.0, 0.0);
        assert_eq!((west.map_x, west.map_y), (0, 7));
        assert_eq!(west.side, 0);
        assert!(approx(west.distance, 6.5));

        let north = cast_ray(&map, 7.5, 7.5, 0.0, -1.0);
        assert_eq!((north.map_x, north.map_y), (7, 0));
        assert_eq!(north.side, 1);
        assert!(approx(north.distance, 6.5));

        let south = cast_ray(&map, 7.5, 7.5, 0.0, 1.0);
        assert_eq!((south.map_x, south.map_y), (7, 15));
        assert_eq!(south.side, 1);
        assert!(approx(south.distance, 7.5));
    }

    #[test]
    fn diagonal_ray_hits_expected_cell_and_distance() {
        let map = open_map();
        let inv = 1.0 / 5.0f32.sqrt();
        let hit = cast_ray(&map, 7.5, 7.5, 2.0 * inv, inv);
        assert!(hit.hit);
        assert_eq!((hit.map_x, hit.map_y), (15, 11));
        assert_eq!(hit.side, 0);
        assert!(approx(hit.distance, 7.5 * 5.0f32.sqrt() / 2.0));
    }

    #[test]
    fn ray_hits_hazard_pillar_before_border_and_reports_tile() {
        let mut rows = ["#..............#"; MAP_SIZE];
        rows[0] = "################";
        rows[MAP_SIZE - 1] = "################";
        rows[3] = "#..=...........#";
        let map = Map::from_rows(&rows);
        let hit = cast_ray(&map, 1.5, 3.5, 1.0, 0.0);
        assert_eq!((hit.map_x, hit.map_y), (3, 3));
        assert_eq!(hit.tile, crate::config::TILE_HAZARD);
        assert!(approx(hit.distance, 1.5));
    }

    // ------------------------------------------------------------ render

    #[test]
    fn background_has_ceiling_and_floor_gradients() {
        let state = GameState::new(1);
        let mut fb = FrameBuffer::new();
        fb.render(&state);
        // Columna central (la pared lejana ocupa ~80..100): techo arriba del todo
        // y suelo abajo del todo son fondo con gradiente.
        let top = fb.pixel(VIEW_W / 2, 0);
        let near_horizon_ceiling = fb.pixel(VIEW_W / 2, 75);
        assert_eq!(top[3], 255);
        assert!(top[0] > near_horizon_ceiling[0], "top={top:?} cerca_horizonte={near_horizon_ceiling:?}");
        assert!(near_horizon_ceiling[0] <= 6);
        // Suelo: más oscuro cerca del horizonte, más claro abajo.
        let floor_high = fb.pixel(VIEW_W / 2, 105);
        let bottom = fb.pixel(VIEW_W / 2, VIEW_H - 1);
        assert!(bottom[0] > floor_high[0] + 20, "bottom={bottom:?} high={floor_high:?}");
        assert!(bottom[2] > bottom[0], "suelo ligeramente azulado: {bottom:?}");
    }

    #[test]
    fn gate_tile_renders_bright_green_chevrons() {
        let mut s = blank_state();
        // Jugador frente a la compuerta del sector 1 (pared este, celda 15,8).
        s.player.x = 12.5;
        s.player.y = 8.27;
        let mut fb = FrameBuffer::new();
        fb.render(&s);
        // Columna central: el rayo golpea la compuerta a ~2.5 celdas; a media altura
        // cae en un chevrón verde brillante.
        let px = fb.pixel(VIEW_W / 2, VIEW_H / 2);
        assert!(px[1] > 150, "debe ser verde: {px:?}");
        assert!(px[1] > px[0] + 80, "verde dominante: {px:?}");
    }

    #[test]
    fn wall_textures_differ_between_panel_and_brick() {
        let mut s = blank_state();
        s.player.x = 12.5;
        s.player.y = 8.3;
        let mut fb_panel = FrameBuffer::new();
        fb_panel.render(&s); // sector 1: borde este de paneles

        // Borde este de ladrillo (% en la columna 15).
        let mut brick_rows = ["#..............%"; MAP_SIZE];
        brick_rows[0] = "################";
        brick_rows[MAP_SIZE - 1] = "################";
        s.map = Map::from_rows(&brick_rows);
        let mut fb_brick = FrameBuffer::new();
        fb_brick.render(&s);
        assert_ne!(fb_panel.pixels, fb_brick.pixels);
        // El ladrillo es rojo dominante en la pared (columna central, centro).
        let px = fb_brick.pixel(VIEW_W / 2, VIEW_H / 2);
        assert!(px[0] > px[2] + 15, "ladrillo rojizo: {px:?}");
    }

    #[test]
    fn imp_billboard_is_drawn_in_front_of_wall() {
        let mut s = blank_state();
        let mut baseline = FrameBuffer::new();
        baseline.render(&s);

        s.spawn_entity(EntityKind::Imp, 4.5, 8.0);
        let mut fb = FrameBuffer::new();
        fb.render(&s);
        assert_ne!(fb.pixels, baseline.pixels);
        let base_px = baseline.pixel(VIEW_W / 2, 110);
        let imp_px = fb.pixel(VIEW_W / 2, 110);
        assert!(imp_px[0] > base_px[0] + 60, "imp={imp_px:?} base={base_px:?}");
        assert!(imp_px[0] > imp_px[1] + 60, "debe ser rojo: {imp_px:?}");
    }

    #[test]
    fn billboard_is_occluded_by_wall() {
        let mut s = blank_state();
        let mut rows = ["#..............#"; MAP_SIZE];
        rows[0] = "################";
        rows[MAP_SIZE - 1] = "################";
        rows[7] = "#...#..........#";
        rows[8] = "#...#..........E";
        rows[9] = "#...#..........#";
        s.map = Map::from_rows(&rows);
        s.player.x = 1.5;
        s.player.y = 8.0;
        let mut baseline = FrameBuffer::new();
        baseline.render(&s);
        // Imp detrás del muro de la columna 4: no debe verse.
        s.spawn_entity(EntityKind::Imp, 6.5, 8.0);
        let mut fb = FrameBuffer::new();
        fb.render(&s);
        assert_eq!(fb.pixels, baseline.pixels);
    }

    #[test]
    fn billboard_behind_camera_is_not_drawn() {
        let mut s = blank_state();
        s.player.x = 8.0;
        s.player.y = 8.0;
        let mut baseline = FrameBuffer::new();
        baseline.render(&s);
        s.spawn_entity(EntityKind::Barrel, 5.5, 8.0); // detrás (mira al este)
        let mut fb = FrameBuffer::new();
        fb.render(&s);
        assert_eq!(fb.pixels, baseline.pixels);
    }

    #[test]
    fn nearer_billboard_wins_regardless_of_order() {
        let mut s = blank_state();
        s.spawn_entity(EntityKind::Barrel, 7.5, 8.0); // más lejos
        s.spawn_entity(EntityKind::Imp, 4.5, 8.0); // más cerca, mismo eje
        let mut fb = FrameBuffer::new();
        fb.render(&s);
        // En el centro debe ganar el Imp (rojo), no el Barril (naranja).
        let px = fb.pixel(VIEW_W / 2, 118);
        assert!(px[0] > px[2], "px={px:?}");
        assert!(px[1] < 90, "el rojo del Imp tiene poco verde: px={px:?}");
    }

    #[test]
    fn animated_frames_follow_entity_state() {
        let mut s = blank_state();
        let imp = s.spawn_entity(EntityKind::Imp, 4.5, 8.0);
        let mut walk = FrameBuffer::new();
        walk.render(&s);
        s.entities[imp].attack_cooldown_ms = IMP_ATTACK_COOLDOWN_MS; // pose de ataque
        let mut attack = FrameBuffer::new();
        attack.render(&s);
        assert_ne!(walk.pixels, attack.pixels, "el Imp cambia de frame al atacar");
        s.entities[imp].anim_ms = 170; // otro frame de trote
        s.entities[imp].attack_cooldown_ms = 0;
        let mut walk_b = FrameBuffer::new();
        walk_b.render(&s);
        assert_ne!(walk.pixels, walk_b.pixels, "el trote alterna frames");

        let mut s2 = blank_state();
        let eye = s2.spawn_entity(EntityKind::Eye, 4.5, 8.0);
        s2.entities[eye].fire_cooldown_ms = 2000;
        let mut idle = FrameBuffer::new();
        idle.render(&s2);
        s2.entities[eye].fire_cooldown_ms = 100; // < EYE_CHARGE_MS → frame de carga
        let mut charging = FrameBuffer::new();
        charging.render(&s2);
        assert_ne!(idle.pixels, charging.pixels, "el Ojo cambia a pose de carga");

        let mut s3 = blank_state();
        let barrel = s3.spawn_entity(EntityKind::Barrel, 4.5, 8.0);
        s3.entities[barrel].anim_ms = 0;
        let mut b0 = FrameBuffer::new();
        b0.render(&s3);
        s3.entities[barrel].anim_ms = 400;
        let mut b1 = FrameBuffer::new();
        b1.render(&s3);
        assert_ne!(b0.pixels, b1.pixels, "el Barril pulsa");
    }

    #[test]
    fn imp_shows_attack_pose_while_telegraphing_in_range() {
        let mut s = blank_state();
        s.player.x = 6.0;
        let imp = s.spawn_entity(EntityKind::Imp, 6.55, 8.0);
        let mut telegraph = FrameBuffer::new();
        telegraph.render(&s);
        // Sin telegrafía y con el mismo anim_ms=0 se dibuja el frame de trote.
        s.entities[imp].acquire_ms = 0;
        let mut walk = FrameBuffer::new();
        walk.render(&s);
        assert!(telegraph.pixels != walk.pixels, "el Imp telegrafía con pose de ataque");

        // Fuera de rango, la telegrafía pendiente no cambia la pose.
        let mut far = blank_state();
        far.player.x = 6.0;
        let far_imp = far.spawn_entity(EntityKind::Imp, 9.5, 8.0);
        let mut far_telegraph = FrameBuffer::new();
        far_telegraph.render(&far);
        far.entities[far_imp].acquire_ms = 0;
        let mut far_walk = FrameBuffer::new();
        far_walk.render(&far);
        assert_eq!(far_telegraph.pixels, far_walk.pixels, "lejos no telegrafía");
    }

    #[test]
    fn hit_flash_brightens_entity() {
        let mut s = blank_state();
        s.spawn_entity(EntityKind::Imp, 4.5, 8.0);
        let mut normal = FrameBuffer::new();
        normal.render(&s);
        s.entities[0].hit_flash_ms = 100;
        let mut flashed = FrameBuffer::new();
        flashed.render(&s);
        let a = normal.pixel(VIEW_W / 2, 110);
        let b = flashed.pixel(VIEW_W / 2, 110);
        // El canal rojo ya puede estar saturado; G y B suben claramente hacia blanco.
        assert!(b[1] > a[1] + 40 && b[2] > a[2] + 40 && b[0] >= a[0], "normal={a:?} flash={b:?}");
    }

    #[test]
    fn projectile_orbs_and_particles_are_visible() {
        let mut s = blank_state();
        let mut baseline = FrameBuffer::new();
        baseline.render(&s);

        s.projectiles.push(Projectile {
            x: 4.5,
            y: 8.0,
            vx: 0.0,
            vy: 0.0,
            damage: 8,
            ttl_ms: 1000,
            alive: true,
        });
        let mut fb = FrameBuffer::new();
        fb.render(&s);
        assert_ne!(fb.pixels, baseline.pixels, "proyectil visible");
        let mut glow = false;
        for y in 70..110 {
            for x in 150..170 {
                let p = fb.pixel(x, y);
                if p[0] > 180 && p[1] > 150 {
                    glow = true;
                }
            }
        }
        assert!(glow, "núcleo brillante del proyectil");

        let mut s2 = blank_state();
        s2.orbs.push(Orb { x: 4.5, y: 8.0, heal: 8 });
        let mut orb_fb = FrameBuffer::new();
        orb_fb.render(&s2);
        assert_ne!(orb_fb.pixels, baseline.pixels, "orbe visible");
        let mut green = false;
        for y in 70..110 {
            for x in 150..170 {
                let p = orb_fb.pixel(x, y);
                if p[1] > 150 && u16::from(p[1]) > u16::from(p[0]) + 40 {
                    green = true;
                }
            }
        }
        assert!(green, "orbe verde");

        let mut s3 = blank_state();
        s3.spawn_sparks(4.5, 8.0, 12, PK_SPARK);
        let mut part_fb = FrameBuffer::new();
        part_fb.render(&s3);
        assert_ne!(part_fb.pixels, baseline.pixels, "partículas visibles");
    }

    // ------------------------------------------------------------ muro de muerte

    #[test]
    fn death_wall_palette_is_red_orange_with_little_cream() {
        let mut s = blank_state();
        s.player.x = 5.5;
        s.player.y = 8.0;
        s.player.angle = std::f32::consts::PI; // mirando al oeste: el muro viene de frente
        // Máscara del muro: píxeles que cambian respecto a la misma vista con el muro detrás.
        s.wall_x = 8.0;
        let mut behind = FrameBuffer::new();
        behind.render(&s);
        s.wall_x = 4.5; // a 1 celda por delante
        let mut fb = FrameBuffer::new();
        fb.render(&s);
        let mut wall_px = 0u32;
        let mut fire = 0u32;
        let mut cream = 0u32;
        for y in 0..VIEW_H {
            for x in 0..VIEW_W {
                if fb.pixel(x, y) == behind.pixel(x, y) {
                    continue;
                }
                wall_px += 1;
                let p = fb.pixel(x, y);
                let (r, g, b) = (u32::from(p[0]), u32::from(p[1]), u32::from(p[2]));
                if r > g + 20 && g >= b {
                    fire += 1;
                }
                if r > 210 && g > 185 && b > 120 {
                    cream += 1;
                }
            }
        }
        assert!(wall_px > 2000, "el muro debe llenar buena parte de la vista: {wall_px}");
        assert!(
            fire * 100 >= wall_px * 70,
            "paleta rojo/naranja: {fire}/{wall_px} píxeles calientes"
        );
        assert!(
            cream * 100 <= wall_px * 15,
            "crema escasa: {cream}/{wall_px} píxeles calientes"
        );
    }

    #[test]
    fn death_wall_is_visible_when_in_front() {
        let mut s = blank_state();
        s.player.x = 5.5;
        s.player.y = 8.0;
        s.wall_x = 0.4; // detrás del jugador: no se pinta
        let mut baseline = FrameBuffer::new();
        baseline.render(&s);

        s.wall_x = 6.5; // 1 celda delante
        let mut fb = FrameBuffer::new();
        fb.render(&s);
        assert_ne!(fb.pixels, baseline.pixels);
        let px = fb.pixel(VIEW_W / 2, VIEW_H / 2);
        assert!(px[0] > 80 && px[0] >= px[1] && px[1] >= px[2], "fuego: {px:?}");
        // Cerca del jugador el fuego es más brillante que lejos.
        let c1 = fb.pixel(VIEW_W / 2, VIEW_H - 30);
        s.wall_x = 12.5;
        let mut far = FrameBuffer::new();
        far.render(&s);
        let c2 = far.pixel(VIEW_W / 2, VIEW_H - 30);
        assert!(c1[0] > c2[0], "cerca={c1:?} lejos={c2:?}");
    }

    #[test]
    fn death_wall_is_occluded_by_wall_and_skipped_when_behind() {
        let mut s = blank_state();
        // Pared continua en la columna 3: tapa todo el plano del muro en x=3.4.
        let mut rows = ["#..............#"; MAP_SIZE];
        rows[0] = "################";
        rows[MAP_SIZE - 1] = "################";
        for row in rows.iter_mut().take(MAP_SIZE - 1).skip(1) {
            *row = "#..=...........#";
        }
        s.map = Map::from_rows(&rows);
        s.player.x = 1.5;
        s.player.y = 8.0;
        s.wall_x = 0.4; // detrás del jugador
        let mut baseline = FrameBuffer::new();
        baseline.render(&s);

        // Muro dentro de la pared (x=3.4 > 3.0): la pared lo tapa en todas las columnas.
        s.wall_x = 3.4;
        let mut occluded = FrameBuffer::new();
        occluded.render(&s);
        assert_eq!(occluded.pixels, baseline.pixels);
    }

    #[test]
    fn render_is_deterministic() {
        let state = GameState::new(9);
        let mut a = FrameBuffer::new();
        let mut b = FrameBuffer::new();
        a.render(&state);
        b.render(&state);
        assert_eq!(a.pixels, b.pixels);
        assert_eq!(a.pixels.len(), (VIEW_W * VIEW_H * 4) as usize);
    }
}
