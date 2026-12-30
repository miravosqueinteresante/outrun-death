//! Arena determinista 16x16 con 4 columnas de cobertura y pasillos anchos.

use crate::config::MAP_SIZE;

/// 1 = pared, 0 = piso.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Map {
    tiles: [u8; MAP_SIZE * MAP_SIZE],
}

impl Map {
    /// Arena simétrica con borde amurallado y 4 columnas de cobertura 2x2.
    pub fn arena() -> Self {
        let rows = [
            "################",
            "#..............#",
            "#..............#",
            "#..##......##..#",
            "#..##......##..#",
            "#..............#",
            "#..............#",
            "#..............#",
            "#..............#",
            "#..............#",
            "#..............#",
            "#..##......##..#",
            "#..##......##..#",
            "#..............#",
            "#..............#",
            "################",
        ];
        let mut tiles = [0u8; MAP_SIZE * MAP_SIZE];
        for (y, row) in rows.iter().enumerate() {
            debug_assert_eq!(row.len(), MAP_SIZE);
            for (x, ch) in row.bytes().enumerate() {
                tiles[y * MAP_SIZE + x] = u8::from(ch == b'#');
            }
        }
        Self { tiles }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> u8 {
        if x >= MAP_SIZE || y >= MAP_SIZE {
            return 1;
        }
        self.tiles[y * MAP_SIZE + x]
    }

    /// `true` si la celda es pared o está fuera del mapa.
    #[inline]
    pub fn is_wall(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= MAP_SIZE as i32 || y >= MAP_SIZE as i32 {
            return true;
        }
        self.get(x as usize, y as usize) != 0
    }

    /// Posición de spawn del jugador (centro de la arena).
    pub fn spawn(&self) -> (f32, f32) {
        (7.5, 7.5)
    }
}

/// `true` si un círculo de radio `radius` centrado en (x, y) no toca ninguna pared.
pub fn can_stand(map: &Map, x: f32, y: f32, radius: f32) -> bool {
    let min_x = (x - radius).floor() as i32;
    let max_x = (x + radius).floor() as i32;
    let min_y = (y - radius).floor() as i32;
    let max_y = (y + radius).floor() as i32;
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

    #[test]
    fn arena_has_border_walls() {
        let map = Map::arena();
        for i in 0..MAP_SIZE as i32 {
            assert!(map.is_wall(i, 0));
            assert!(map.is_wall(i, MAP_SIZE as i32 - 1));
            assert!(map.is_wall(0, i));
            assert!(map.is_wall(MAP_SIZE as i32 - 1, i));
        }
    }

    #[test]
    fn arena_is_symmetric_and_has_four_cover_columns() {
        let map = Map::arena();
        for y in 0..MAP_SIZE {
            for x in 0..MAP_SIZE {
                assert_eq!(map.get(x, y), map.get(MAP_SIZE - 1 - x, y));
                assert_eq!(map.get(x, y), map.get(x, MAP_SIZE - 1 - y));
            }
        }
        // Interior: exactamente 16 celdas de pared = 4 columnas 2x2.
        let interior_walls: usize = (1..MAP_SIZE - 1)
            .flat_map(|y| (1..MAP_SIZE - 1).map(move |x| (x, y)))
            .filter(|&(x, y)| map.is_wall(x as i32, y as i32))
            .count();
        assert_eq!(interior_walls, 16);
        for (x, y) in [(3, 3), (11, 3), (3, 11), (11, 11)] {
            assert!(map.is_wall(x, y));
            assert!(map.is_wall(x + 1, y));
            assert!(map.is_wall(x, y + 1));
            assert!(map.is_wall(x + 1, y + 1));
        }
    }

    #[test]
    fn spawn_is_free_and_centered() {
        let map = Map::arena();
        let (sx, sy) = map.spawn();
        assert!(!map.is_wall(sx as i32, sy as i32));
        assert_eq!((sx, sy), (7.5, 7.5));
    }

    #[test]
    fn out_of_bounds_is_wall() {
        let map = Map::arena();
        assert!(map.is_wall(-1, 5));
        assert!(map.is_wall(5, -1));
        assert!(map.is_wall(MAP_SIZE as i32, 5));
    }
}
