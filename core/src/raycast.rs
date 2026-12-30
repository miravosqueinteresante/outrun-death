//! Raycaster DDA (Digital Differential Analysis) por software a un framebuffer RGBA.
//!
//! Convención: ángulo 0 mira al este (+X); el ángulo crece hacia el sur (+Y).
//! `cast_ray` devuelve distancia perpendicular a la cámara (sin efecto ojo de pez).

use crate::config::{FOV, VIEW_H, VIEW_W};
use crate::map::Map;
use crate::state::GameState;

/// Color de paredes en caras X (este/oeste) y caras Y (norte/sur) antes de sombrear.
const WALL_SIDE_X: [u8; 3] = [214, 64, 48];
const WALL_SIDE_Y: [u8; 3] = [160, 46, 38];
const FLOOR_RGB: [u8; 3] = [38, 38, 44];
const CEILING_RGB: [u8; 3] = [0, 0, 0];

/// Distancia a partir de la cual la niebla deja la pared casi negra.
const MAX_SHADE_DIST: f32 = 16.0;
const MIN_SHADE: f32 = 0.08;

/// Resultado de un rayo DDA.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// Distancia perpendicular al plano de cámara (en celdas).
    pub distance: f32,
    /// 0 = cara X (pared vertical en pantalla), 1 = cara Y.
    pub side: u8,
    pub map_x: i32,
    pub map_y: i32,
    pub hit: bool,
}

/// Lanza un rayo DDA desde (origin_x, origin_y) en dirección (dir_x, dir_y).
///
/// El resultado usa la fórmula estándar de distancia perpendicular de Lodev,
/// por lo que no hace falta corregir el efecto ojo de pez al proyectar la columna.
pub fn cast_ray(
    map: &Map,
    origin_x: f32,
    origin_y: f32,
    dir_x: f32,
    dir_y: f32,
) -> RayHit {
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
                map_x,
                map_y,
                hit: true,
            };
        }
    }

    RayHit {
        distance: MAX_SHADE_DIST,
        side: 0,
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

pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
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
        }
    }

    /// Rellena todo el framebuffer con un color RGBA opaco.
    pub fn clear(&mut self, r: u8, g: u8, b: u8) {
        for px in self.pixels.as_chunks_mut::<4>().0 {
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = 255;
        }
    }

    /// Renderiza el estado actual con DDA, sin asignar memoria en el camino caliente.
    pub fn render(&mut self, state: &GameState) {
        let width = self.width;
        let height = self.height;
        let player = &state.player;

        let dir_x = player.angle.cos();
        let dir_y = player.angle.sin();
        let plane_scale = (FOV * 0.5).tan();
        let plane_x = -dir_y * plane_scale;
        let plane_y = dir_x * plane_scale;
        // Distancia focal en píxeles: coherencia entre FOV horizontal y vertical
        // (píxeles cuadrados, sin estiramiento de la perspectiva).
        let focal = (width as f32 * 0.5) / plane_scale;

        for x in 0..width {
            let camera_x = 2.0 * x as f32 / width as f32 - 1.0;
            let ray_dir_x = dir_x + plane_x * camera_x;
            let ray_dir_y = dir_y + plane_y * camera_x;

            let hit = cast_ray(&state.map, player.x, player.y, ray_dir_x, ray_dir_y);
            let perp = hit.distance.max(1e-4);
            let line_height = focal / perp;

            let start = ((height as f32 - line_height) * 0.5).max(0.0) as u32;
            let end = ((height as f32 + line_height) * 0.5).min(height as f32) as u32;

            let base = if hit.side == 0 { WALL_SIDE_X } else { WALL_SIDE_Y };
            let shade = shade_factor(perp);
            let wall_r = (base[0] as f32 * shade) as u8;
            let wall_g = (base[1] as f32 * shade) as u8;
            let wall_b = (base[2] as f32 * shade) as u8;

            for y in 0..height {
                let idx = ((y * width + x) * 4) as usize;
                let (r, g, b) = if y < start {
                    (CEILING_RGB[0], CEILING_RGB[1], CEILING_RGB[2])
                } else if y >= end {
                    (FLOOR_RGB[0], FLOOR_RGB[1], FLOOR_RGB[2])
                } else {
                    (wall_r, wall_g, wall_b)
                };
                self.pixels[idx] = r;
                self.pixels[idx + 1] = g;
                self.pixels[idx + 2] = b;
                self.pixels[idx + 3] = 255;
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
    use crate::config::{VIEW_H, VIEW_W};
    use crate::state::GameState;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-2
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

    #[test]
    fn cardinal_rays_hit_expected_walls() {
        let map = Map::arena();
        // Desde el centro (7.5, 7.5):
        let east = cast_ray(&map, 7.5, 7.5, 1.0, 0.0);
        assert!(east.hit);
        assert_eq!((east.map_x, east.map_y), (15, 7));
        assert_eq!(east.side, 0);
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
        let map = Map::arena();
        // Dirección normalizada (2, 1)/sqrt(5) desde el centro: golpea la pared este
        // en x=15.0 con y=11.25 (celda 15, 11). Distancia = 7.5 / (2/sqrt(5)).
        let inv = 1.0 / 5.0f32.sqrt();
        let hit = cast_ray(&map, 7.5, 7.5, 2.0 * inv, inv);
        assert!(hit.hit);
        assert_eq!((hit.map_x, hit.map_y), (15, 11));
        assert_eq!(hit.side, 0);
        assert!(approx(hit.distance, 7.5 * 5.0f32.sqrt() / 2.0));
    }

    #[test]
    fn ray_hits_cover_column_before_border() {
        let map = Map::arena();
        // Desde (1.5, 3.5) hacia el este: choca con la columna de cobertura en x=3.
        let hit = cast_ray(&map, 1.5, 3.5, 1.0, 0.0);
        assert_eq!((hit.map_x, hit.map_y), (3, 3));
        assert!(approx(hit.distance, 1.5));
    }

    #[test]
    fn render_fills_ceiling_floor_and_walls() {
        let mut state = GameState::new(1);
        let mut fb = FrameBuffer::new();
        fb.render(&state);

        // Techo negro en la parte superior.
        assert_eq!(fb.pixel(0, 0), [0, 0, 0, 255]);
        // Suelo gris oscuro en la parte inferior.
        assert_eq!(
            fb.pixel(0, VIEW_H - 1),
            [FLOOR_RGB[0], FLOOR_RGB[1], FLOOR_RGB[2], 255]
        );
        // La columna central (mirando al este) muestra pared rojiza en el centro.
        let center = fb.pixel(VIEW_W / 2, VIEW_H / 2);
        assert_eq!(center[3], 255);
        assert!(center[0] > center[1] + 20, "center={center:?}");
        assert!(center[0] > 40, "center={center:?}");

        // La rotación cambia el frame.
        let before = fb.pixels.clone();
        state.player.angle = std::f32::consts::FRAC_PI_2;
        fb.render(&state);
        assert_ne!(fb.pixels, before);
    }

    #[test]
    fn closer_walls_are_brighter() {
        let mut near_state = GameState::new(1);
        near_state.player.x = 13.0; // pared este a 2 celdas
        near_state.player.angle = 0.0;
        let mut far_state = GameState::new(1);
        far_state.player.x = 1.5; // pared este a 13.5 celdas
        far_state.player.angle = 0.0;

        let mut fb_near = FrameBuffer::new();
        let mut fb_far = FrameBuffer::new();
        fb_near.render(&near_state);
        fb_far.render(&far_state);

        let near_px = fb_near.pixel(VIEW_W / 2, VIEW_H / 2);
        let far_px = fb_far.pixel(VIEW_W / 2, VIEW_H / 2);
        assert!(
            near_px[0] > far_px[0],
            "near={near_px:?} far={far_px:?}"
        );
        assert!(far_px[0] <= WALL_SIDE_X[0]);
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

    #[test]
    fn shading_is_monotonic_and_clamped() {
        assert!(shade_factor(0.5) > shade_factor(4.0));
        assert!(shade_factor(4.0) > shade_factor(12.0));
        assert_eq!(shade_factor(100.0), MIN_SHADE);
        assert_eq!(shade_factor(0.0), 1.0);
    }
}
