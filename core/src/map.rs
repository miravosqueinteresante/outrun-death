//! Mapa de sector 16×16 con tiles: piso, panel metálico, ladrillo, pilar de
//! peligro y compuerta de extracción. Cualquier tile distinto de piso bloquea.

use crate::config::{MAP_SIZE, TILE_BRICK, TILE_FLOOR, TILE_GATE, TILE_HAZARD, TILE_PANEL};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Map {
    tiles: [u8; MAP_SIZE * MAP_SIZE],
}

impl Map {
    /// Construye un mapa a partir de 16 filas de 16 caracteres:
    /// `#` panel, `%` ladrillo, `=` pilar de peligro, `E` compuerta;
    /// cualquier otro carácter (`.`, `i`, `o`, `b`) es piso.
    pub fn from_rows(rows: &[&str; MAP_SIZE]) -> Self {
        let mut tiles = [TILE_FLOOR; MAP_SIZE * MAP_SIZE];
        for (y, row) in rows.iter().enumerate() {
            debug_assert_eq!(row.len(), MAP_SIZE, "fila {y} debe medir {MAP_SIZE}");
            for (x, ch) in row.bytes().enumerate() {
                tiles[y * MAP_SIZE + x] = match ch {
                    b'#' => TILE_PANEL,
                    b'%' => TILE_BRICK,
                    b'=' => TILE_HAZARD,
                    b'E' => TILE_GATE,
                    _ => TILE_FLOOR,
                };
            }
        }
        Self { tiles }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> u8 {
        if x >= MAP_SIZE || y >= MAP_SIZE {
            return TILE_PANEL;
        }
        self.tiles[y * MAP_SIZE + x]
    }

    /// Tile en coordenadas de celda; fuera del mapa = panel (bloquea).
    #[inline]
    pub fn tile(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= MAP_SIZE as i32 || y >= MAP_SIZE as i32 {
            return TILE_PANEL;
        }
        self.get(x as usize, y as usize)
    }

    /// `true` si la celda es pared/compuerta o está fuera del mapa.
    #[inline]
    pub fn is_wall(&self, x: i32, y: i32) -> bool {
        self.tile(x, y) != TILE_FLOOR
    }

    #[inline]
    pub fn is_gate(&self, x: i32, y: i32) -> bool {
        self.tile(x, y) == TILE_GATE
    }

    pub fn count_tile(&self, tile: u8) -> usize {
        self.tiles.iter().filter(|&&t| t == tile).count()
    }
}

/// `true` si un círculo de radio `radius` centrado en (x, y) no toca ninguna pared.
///
/// El épsilon evita que un círculo tangente a una cara (p. ej. `x + radius == 6.0`
/// exacto) cuente como penetración y quede encajado sin poder deslizar por el eje libre.
pub fn can_stand(map: &Map, x: f32, y: f32, radius: f32) -> bool {
    const EPS: f32 = 1e-4;
    let min_x = (x - radius + EPS).floor() as i32;
    let max_x = (x + radius - EPS).floor() as i32;
    let min_y = (y - radius + EPS).floor() as i32;
    let max_y = (y + radius - EPS).floor() as i32;
    for cy in min_y..=max_y {
        for cx in min_x..=max_x {
            if map.is_wall(cx, cy) {
                return false;
            }
        }
    }
    true
}

/// Mueve un círculo con colisión eje a eje (permite deslizar por paredes).
/// Devuelve la nueva posición sin modificar el estado.
pub fn move_with_slide(map: &Map, x: f32, y: f32, radius: f32, dx: f32, dy: f32) -> (f32, f32) {
    let mut nx = x;
    let mut ny = y;
    let tx = x + dx;
    if can_stand(map, tx, y, radius) {
        nx = tx;
    }
    let ty = y + dy;
    if can_stand(map, nx, ty, radius) {
        ny = ty;
    }
    (nx, ny)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_map() -> Map {
        let mut rows = ["#..............#"; MAP_SIZE];
        rows[0] = "################";
        rows[MAP_SIZE - 1] = "################";
        Map::from_rows(&rows)
    }

    #[test]
    fn parses_tiles_and_out_of_bounds_is_wall() {
        let mut rows = ["#..............#"; MAP_SIZE];
        rows[0] = "################";
        rows[1] = "#%%==E.........#";
        rows[MAP_SIZE - 1] = "################";
        let map = Map::from_rows(&rows);
        assert_eq!(map.tile(0, 0), TILE_PANEL);
        assert_eq!(map.tile(1, 1), TILE_BRICK);
        assert_eq!(map.tile(3, 1), TILE_HAZARD);
        assert!(map.is_gate(5, 1));
        assert_eq!(map.tile(6, 1), TILE_FLOOR);
        assert!(!map.is_wall(6, 1));
        assert!(map.is_wall(-1, 5));
        assert!(map.is_wall(5, -1));
        assert!(map.is_wall(MAP_SIZE as i32, 5));
        assert!(map.is_wall(5, MAP_SIZE as i32));
    }

    #[test]
    fn floor_cells_are_markers_or_dots() {
        // 'i', 'o', 'b' son marcadores de spawn y cuentan como piso.
        let mut rows = ["#..............#"; MAP_SIZE];
        rows[0] = "################";
        rows[2] = "#..i..o..b.....#";
        rows[MAP_SIZE - 1] = "################";
        let map = Map::from_rows(&rows);
        assert!(!map.is_wall(3, 2));
        assert!(!map.is_wall(6, 2));
        assert!(!map.is_wall(9, 2));
    }

    #[test]
    fn walls_block_movement_and_allow_sliding() {
        let map = open_map();
        // Contra la pared norte (fila 0), avanzando hacia arriba desde y=1.25.
        let (nx, ny) = move_with_slide(&map, 3.0, 1.25, 0.25, 0.0, -0.5);
        assert!((ny - 1.25).abs() < 1e-3, "ny={ny}");
        // Movimiento diagonal contra la pared: se desliza en X.
        let (nx2, _) = move_with_slide(&map, nx, ny, 0.25, 0.4, -0.3);
        assert!((nx2 - (nx + 0.4)).abs() < 1e-3, "nx2={nx2}");
        // Sin obstáculos se mueve libre.
        let (mx, my) = move_with_slide(&map, 8.0, 8.0, 0.25, 0.5, 0.25);
        assert!((mx - 8.5).abs() < 1e-4 && (my - 8.25).abs() < 1e-4);
    }

    #[test]
    fn tangent_circle_can_slide_along_wall_without_wedging() {
        // Bloque en las columnas 6-7, filas 6-7 (como en el sector Crossfire).
        let mut rows = ["#..............#"; MAP_SIZE];
        rows[0] = "################";
        rows[MAP_SIZE - 1] = "################";
        rows[6] = "#.....%%.......#";
        rows[7] = "#.....%%.......#";
        let map = Map::from_rows(&rows);
        // Círculo tangente a la cara x=6.0 (x + radio = 6.0 exacto) en la fila 6.
        let x = 5.75;
        let y = 6.70;
        // Empuja en diagonal hacia la pared: X se bloquea, Y debe deslizar.
        let (nx, ny) = move_with_slide(&map, x, y, 0.25, 0.05, 0.05);
        assert!((nx - x).abs() < 1e-5, "X debe quedar bloqueado en la cara: nx={nx}");
        assert!(ny > y + 0.04, "Y debe deslizar a lo largo de la pared: ny={ny}");
        // Penetrar más allá de la tangencia sigue bloqueado.
        let (px, _) = move_with_slide(&map, 5.80, 6.70, 0.25, 0.1, 0.0);
        assert!((px - 5.80).abs() < 1e-5, "no debe penetrar la pared: px={px}");
    }
}
