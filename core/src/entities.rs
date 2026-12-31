//! Entidades del juego: Imp perseguidor, Ojo/Torreta, Barril explosivo y
//! proyectiles. Toda la lógica es determinista y no depende del render.

use crate::config::{
    BARREL_EXPLOSION_DAMAGE, BARREL_EXPLOSION_RADIUS, BARREL_HP, BARREL_RADIUS, EV_EXPLOSION,
    EV_HURT, EYE_FIRE_INTERVAL_MS, EYE_HP, EYE_INITIAL_DELAY_MIN_MS, EYE_INITIAL_DELAY_SPAN_MS,
    EYE_PROJECTILE_DAMAGE, EYE_PROJECTILE_SPEED, EYE_RADIUS, EYE_RETRY_MS, HIT_FLASH_MS,
    HURT_FLASH_MS, IMP_ACQUIRE_MS, IMP_ATTACK_COOLDOWN_MS, IMP_ATTACK_RANGE, IMP_DAMAGE, IMP_HP,
    IMP_RADIUS, IMP_SPEED, PARTICLE_COUNT_DEATH, PARTICLE_COUNT_EXPLOSION, PK_BLOOD, PK_EMBER,
    PK_PLASMA, PLAYER_RADIUS, PROJECTILE_RADIUS, PROJECTILE_TTL_MS,
};
use crate::map::move_with_slide;
use crate::raycast::cast_ray;
use crate::state::GameState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityKind {
    /// Perseguidor rápido rojo.
    Imp,
    /// Torreta estática amarilla que dispara proyectiles.
    Eye,
    /// Barril naranja que explota por AoE al morir.
    Barrel,
}

impl EntityKind {
    pub fn max_hp(self) -> i32 {
        match self {
            EntityKind::Imp => IMP_HP,
            EntityKind::Eye => EYE_HP,
            EntityKind::Barrel => BARREL_HP,
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            EntityKind::Imp => IMP_RADIUS,
            EntityKind::Eye => EYE_RADIUS,
            EntityKind::Barrel => BARREL_RADIUS,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entity {
    pub kind: EntityKind,
    pub x: f32,
    pub y: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub radius: f32,
    pub alive: bool,
    /// Ojo: ms hasta el próximo intento de disparo.
    pub fire_cooldown_ms: u32,
    /// Imp: ms hasta el próximo golpe cuerpo a cuerpo.
    pub attack_cooldown_ms: u32,
    /// Imp: ms restantes de telegrafía antes de poder dar el primer golpe.
    pub acquire_ms: u32,
    /// Feedback visual de impacto (ms restantes).
    pub hit_flash_ms: u32,
    /// Fase de animación (ms acumulados).
    pub anim_ms: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Projectile {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub ttl_ms: u32,
    pub alive: bool,
}

/// Daño de explosión con caída lineal: máximo en el centro, 0 en el borde.
fn explosion_damage(distance: f32) -> i32 {
    if distance >= BARREL_EXPLOSION_RADIUS {
        return 0;
    }
    let scaled = BARREL_EXPLOSION_DAMAGE as f32 * (1.0 - distance / BARREL_EXPLOSION_RADIUS);
    scaled.ceil() as i32
}

impl GameState {
    /// Añade una entidad viva en (x, y). Devuelve su índice.
    pub fn spawn_entity(&mut self, kind: EntityKind, x: f32, y: f32) -> usize {
        let fire_cooldown_ms = match kind {
            EntityKind::Eye => {
                EYE_INITIAL_DELAY_MIN_MS + self.next_rng() % EYE_INITIAL_DELAY_SPAN_MS
            }
            _ => 0,
        };
        let max_hp = kind.max_hp();
        let acquire_ms = match kind {
            EntityKind::Imp => IMP_ACQUIRE_MS,
            _ => 0,
        };
        self.entities.push(Entity {
            kind,
            x,
            y,
            hp: max_hp,
            max_hp,
            radius: kind.radius(),
            alive: true,
            fire_cooldown_ms,
            attack_cooldown_ms: 0,
            acquire_ms,
            hit_flash_ms: 0,
            anim_ms: 0,
        });
        self.entities.len() - 1
    }

    /// Resta vida al jugador sin bajar de 0; activa flash de daño y evento.
    pub fn damage_player(&mut self, amount: i32) {
        if amount <= 0 {
            return;
        }
        self.player.hp = (self.player.hp - amount).max(0);
        self.feedback.hurt_flash_ms = HURT_FLASH_MS;
        self.events.push(EV_HURT);
    }

    /// Actualiza IA de entidades: Imp persigue/golpea, Ojo dispara, Barril estático.
    pub fn update_entities(&mut self, dt_ms: u32, dt: f32) {
        let px = self.player.x;
        let py = self.player.y;
        let count = self.entities.len();
        for i in 0..count {
            if !self.entities[i].alive {
                continue;
            }
            self.entities[i].anim_ms = self.entities[i].anim_ms.wrapping_add(dt_ms);
            self.entities[i].hit_flash_ms = self.entities[i].hit_flash_ms.saturating_sub(dt_ms);
            match self.entities[i].kind {
                EntityKind::Imp => {
                    let cd = self.entities[i].attack_cooldown_ms.saturating_sub(dt_ms);
                    self.entities[i].attack_cooldown_ms = cd;
                    let ex = self.entities[i].x;
                    let ey = self.entities[i].y;
                    let dx = px - ex;
                    let dy = py - ey;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist <= IMP_ATTACK_RANGE {
                        // Telegrafía: al entrar en rango el primer golpe espera
                        // IMP_ACQUIRE_MS; después respeta el cooldown normal.
                        if self.entities[i].acquire_ms > 0 {
                            let acq = self.entities[i].acquire_ms.saturating_sub(dt_ms);
                            self.entities[i].acquire_ms = acq;
                        } else if cd == 0 {
                            self.entities[i].attack_cooldown_ms = IMP_ATTACK_COOLDOWN_MS;
                            self.damage_player(IMP_DAMAGE);
                        }
                    } else if dist > 1e-4 {
                        let step = IMP_SPEED * dt;
                        let mvx = dx / dist * step;
                        let mvy = dy / dist * step;
                        let (nx, ny) = move_with_slide(&self.map, ex, ey, IMP_RADIUS, mvx, mvy);
                        self.entities[i].x = nx;
                        self.entities[i].y = ny;
                    }
                }
                EntityKind::Eye => {
                    let cd = self.entities[i].fire_cooldown_ms.saturating_sub(dt_ms);
                    self.entities[i].fire_cooldown_ms = cd;
                    if cd == 0 {
                        let ex = self.entities[i].x;
                        let ey = self.entities[i].y;
                        let dx = px - ex;
                        let dy = py - ey;
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist > 1e-3 {
                            let (ux, uy) = (dx / dist, dy / dist);
                            let los = cast_ray(&self.map, ex, ey, ux, uy);
                            if los.distance >= dist - 0.05 {
                                let offset = EYE_RADIUS + 0.05;
                                self.projectiles.push(Projectile {
                                    x: ex + ux * offset,
                                    y: ey + uy * offset,
                                    vx: ux * EYE_PROJECTILE_SPEED,
                                    vy: uy * EYE_PROJECTILE_SPEED,
                                    damage: EYE_PROJECTILE_DAMAGE,
                                    ttl_ms: PROJECTILE_TTL_MS,
                                    alive: true,
                                });
                                self.entities[i].fire_cooldown_ms = EYE_FIRE_INTERVAL_MS;
                            } else {
                                self.entities[i].fire_cooldown_ms = EYE_RETRY_MS;
                            }
                        } else {
                            self.entities[i].fire_cooldown_ms = EYE_RETRY_MS;
                        }
                    }
                }
                EntityKind::Barrel => {}
            }
        }
    }

    /// Avanza proyectiles: movimiento rectilíneo, paredes, jugador y TTL.
    pub fn update_projectiles(&mut self, dt_ms: u32, dt: f32) {
        let px = self.player.x;
        let py = self.player.y;
        let hit_dist = PLAYER_RADIUS + PROJECTILE_RADIUS;
        let hit_dist_sq = hit_dist * hit_dist;
        let mut damage_taken = 0;
        for p in self.projectiles.iter_mut() {
            if !p.alive {
                continue;
            }
            p.ttl_ms = p.ttl_ms.saturating_sub(dt_ms);
            if p.ttl_ms == 0 {
                p.alive = false;
                continue;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if self.map.is_wall(p.x.floor() as i32, p.y.floor() as i32) {
                p.alive = false;
                continue;
            }
            let dx = p.x - px;
            let dy = p.y - py;
            if dx * dx + dy * dy <= hit_dist_sq {
                damage_taken += p.damage;
                p.alive = false;
            }
        }
        if damage_taken > 0 {
            self.damage_player(damage_taken);
        }
        self.projectiles.retain(|p| p.alive);
    }

    /// Aplica daño a una entidad; si muere un barril, detona en cadena.
    pub fn damage_entity(&mut self, index: usize, damage: i32) {
        if self.apply_damage(index, damage) {
            self.explode_from(index);
        }
    }

    /// Aplica daño sin procesar explosiones. Devuelve `true` si murió un barril.
    fn apply_damage(&mut self, index: usize, damage: i32) -> bool {
        let killed = {
            let Some(e) = self.entities.get_mut(index) else {
                return false;
            };
            if !e.alive {
                return false;
            }
            e.hp -= damage;
            e.hit_flash_ms = HIT_FLASH_MS;
            if e.hp <= 0 {
                e.hp = 0;
                e.alive = false;
                Some((e.kind, e.x, e.y))
            } else {
                None
            }
        };
        if let Some((kind, x, y)) = killed {
            self.on_entity_killed(kind, x, y);
            match kind {
                EntityKind::Imp => self.spawn_sparks(x, y, PARTICLE_COUNT_DEATH, PK_BLOOD),
                EntityKind::Eye => self.spawn_sparks(x, y, PARTICLE_COUNT_DEATH, PK_PLASMA),
                // El Barril recibe sus brasas en `explode_from`.
                EntityKind::Barrel => {}
            }
            return kind == EntityKind::Barrel;
        }
        false
    }

    /// Línea de visión entre dos puntos del mapa (sin paredes de por medio).
    fn has_line_of_sight(&self, from_x: f32, from_y: f32, to_x: f32, to_y: f32) -> bool {
        let dx = to_x - from_x;
        let dy = to_y - from_y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 1e-3 {
            return true;
        }
        let hit = cast_ray(&self.map, from_x, from_y, dx / dist, dy / dist);
        hit.distance >= dist - 0.05
    }

    /// Explosión en cadena: cada barril muerto por la onda detona a su vez.
    /// Las paredes bloquean la onda (línea de visión obligatoria).
    fn explode_from(&mut self, first_barrel: usize) {
        let mut pending: Vec<(f32, f32)> = vec![(
            self.entities[first_barrel].x,
            self.entities[first_barrel].y,
        )];
        while let Some((bx, by)) = pending.pop() {
            self.events.push(EV_EXPLOSION);
            self.spawn_sparks(bx, by, PARTICLE_COUNT_EXPLOSION, PK_EMBER);
            let pdx = self.player.x - bx;
            let pdy = self.player.y - by;
            let pdmg = explosion_damage((pdx * pdx + pdy * pdy).sqrt());
            if pdmg > 0 && self.has_line_of_sight(bx, by, self.player.x, self.player.y) {
                self.damage_player(pdmg);
            }

            for i in 0..self.entities.len() {
                if !self.entities[i].alive {
                    continue;
                }
                let edx = self.entities[i].x - bx;
                let edy = self.entities[i].y - by;
                let dmg = explosion_damage((edx * edx + edy * edy).sqrt());
                if dmg > 0
                    && self.has_line_of_sight(bx, by, self.entities[i].x, self.entities[i].y)
                    && self.apply_damage(i, dmg)
                {
                    pending.push((self.entities[i].x, self.entities[i].y));
                }
            }
        }
    }

    /// Elimina entidades muertas y proyectiles inactivos (compacta los Vec).
    pub fn cleanup_dead(&mut self) {
        self.entities.retain(|e| e.alive);
        self.projectiles.retain(|p| p.alive);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{MAX_HP, SHOTGUN_HIT_RADIUS_SCALE, SHOTGUN_RANGE};
    use crate::map::Map;
    use crate::state::{GameState, InputFrame};

    fn approx(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() <= tol
    }

    /// Estado sin las entidades de la plantilla y con el jugador alejado del muro
    /// (para que el muro no interfiera en tests largos de IA).
    fn arena() -> GameState {
        let mut s = GameState::new(1);
        s.entities.clear();
        s.player.x = 10.5;
        s.player.y = 8.0;
        s
    }

    // ---------------------------------------------------------------- Imp

    #[test]
    fn imp_chases_player_and_attacks_on_contact() {
        let mut s = arena();
        s.player.angle = std::f32::consts::PI; // sin fuego hacia el Imp
        let imp = s.spawn_entity(EntityKind::Imp, 7.5, 8.0);
        for _ in 0..30 {
            s.update(InputFrame::default(), 16);
        }
        // 30 ticks de 16 ms = 0.48 s → avanza 2.3 * 0.48 = 1.104 celdas hacia el este.
        assert!(approx(s.entities[imp].x, 7.5 + 1.104, 0.02), "x={}", s.entities[imp].x);
        assert!(approx(s.entities[imp].y, 8.0, 1e-3));
        assert_eq!(s.player.hp, MAX_HP);

        for _ in 0..160 {
            s.update(InputFrame::default(), 16);
        }
        assert!(s.player.hp < MAX_HP, "el Imp debe golpear al contacto");
        let dist = ((s.player.x - s.entities[imp].x).powi(2)
            + (s.player.y - s.entities[imp].y).powi(2))
        .sqrt();
        assert!(dist >= PLAYER_RADIUS - 1e-2, "el Imp no debe atravesar al jugador: {dist}");
        assert!(s.player.hp >= MAX_HP - 4 * IMP_DAMAGE);
    }

    #[test]
    fn imp_telegraphs_at_least_250_ms_before_first_strike() {
        let mut s = arena();
        s.player.angle = std::f32::consts::PI;
        let imp = s.spawn_entity(EntityKind::Imp, s.player.x - 0.55, 8.0);
        assert_eq!(s.entities[imp].acquire_ms, IMP_ACQUIRE_MS);
        let mut first_hit_tick = None;
        for tick in 1..=30 {
            s.update(InputFrame::default(), 16);
            if s.player.hp < MAX_HP && first_hit_tick.is_none() {
                first_hit_tick = Some(tick);
            }
        }
        let tick = first_hit_tick.expect("el Imp debe golpear tras la telegrafía");
        assert!(tick * 16 >= 250, "primer golpe demasiado pronto: {} ms", tick * 16);
        assert_eq!(s.player.hp, MAX_HP - IMP_DAMAGE);
    }

    #[test]
    fn imp_respects_attack_cooldown_after_telegraph() {
        let mut s = arena();
        s.player.angle = std::f32::consts::PI;
        s.spawn_entity(EntityKind::Imp, 10.5 - 0.55, 8.0);
        // 16 ticks de 16 ms = 256 ms: la telegrafía (250 ms) ya terminó pero aún no golpea.
        for _ in 0..16 {
            s.update(InputFrame::default(), 16);
        }
        assert_eq!(s.player.hp, MAX_HP, "no debe golpear durante la telegrafía");
        s.update(InputFrame::default(), 16);
        assert_eq!(s.player.hp, MAX_HP - IMP_DAMAGE);
        // Cooldown de 700 ms: 43 ticks (688 ms) después aún no hay segundo golpe.
        for _ in 0..43 {
            s.update(InputFrame::default(), 16);
        }
        assert_eq!(s.player.hp, MAX_HP - IMP_DAMAGE);
        s.update(InputFrame::default(), 16);
        assert_eq!(s.player.hp, MAX_HP - 2 * IMP_DAMAGE);
    }

    #[test]
    fn imp_does_not_cross_walls() {
        let mut s = arena();
        let mut rows = ["#..............#"; crate::config::MAP_SIZE];
        rows[0] = "################";
        rows[crate::config::MAP_SIZE - 1] = "################";
        rows[8] = "#...=..........E"; // pilar en la columna 4
        s.map = Map::from_rows(&rows);
        s.player.x = 3.0;
        s.player.angle = std::f32::consts::PI;
        let imp = s.spawn_entity(EntityKind::Imp, 6.5, 8.0);
        for _ in 0..120 {
            s.update(InputFrame::default(), 16);
        }
        assert!(
            s.entities[imp].x >= 5.0 + IMP_RADIUS - 1e-2,
            "el Imp atravesó el pilar: x={}",
            s.entities[imp].x
        );
        assert_eq!(s.player.hp, MAX_HP);
    }

    // ---------------------------------------------------------------- Ojo

    #[test]
    fn eye_fires_slow_projectile_that_damages_player() {
        let mut s = arena();
        s.player.angle = std::f32::consts::PI;
        let eye = s.spawn_entity(EntityKind::Eye, 7.5, 8.0);
        s.entities[eye].fire_cooldown_ms = 0;
        s.update(InputFrame::default(), 16);
        assert_eq!(s.projectiles.len(), 1);
        let p = &s.projectiles[0];
        assert!(approx(p.vx, EYE_PROJECTILE_SPEED, 1e-3), "vx={}", p.vx);
        assert!(approx(p.vy, 0.0, 1e-3));
        assert_eq!(p.damage, EYE_PROJECTILE_DAMAGE);

        // 3 celdas a 2.2 c/s = 1.36 s ≈ 86 ticks.
        for _ in 0..100 {
            s.update(InputFrame::default(), 16);
        }
        assert_eq!(s.player.hp, MAX_HP - EYE_PROJECTILE_DAMAGE);
        assert!(s.projectiles.is_empty());
    }

    #[test]
    fn eye_does_not_fire_without_line_of_sight() {
        let mut s = arena();
        let mut rows = ["#..............#"; crate::config::MAP_SIZE];
        rows[0] = "################";
        rows[crate::config::MAP_SIZE - 1] = "################";
        rows[7] = "#...#..........#";
        rows[8] = "#...#..........E";
        rows[9] = "#...#..........#";
        s.map = Map::from_rows(&rows);
        s.player.x = 2.5;
        s.player.y = 8.0;
        let eye = s.spawn_entity(EntityKind::Eye, 6.5, 8.0);
        s.entities[eye].fire_cooldown_ms = 0;
        s.update(InputFrame::default(), 16);
        assert!(s.projectiles.is_empty());
        assert_eq!(s.entities[eye].fire_cooldown_ms, EYE_RETRY_MS);
    }

    #[test]
    fn projectile_despawns_on_wall_without_hitting_player() {
        let mut s = arena();
        s.player.x = 4.5;
        let eye = s.spawn_entity(EntityKind::Eye, 7.5, 8.0);
        s.entities[eye].fire_cooldown_ms = 0;
        s.update(InputFrame::default(), 16);
        assert_eq!(s.projectiles.len(), 1);
        // El Ojo no vuelve a disparar y el jugador se aparta al otro lado de la sala:
        // el proyectil sigue hacia el oeste y choca con el muro.
        s.entities[eye].fire_cooldown_ms = u32::MAX;
        s.player.x = 12.5;
        s.player.y = 2.5;
        for _ in 0..240 {
            s.update(InputFrame::default(), 16);
        }
        assert!(s.projectiles.is_empty());
        assert_eq!(s.player.hp, MAX_HP);
    }

    // ------------------------------------------------------------- Barril

    #[test]
    fn barrel_explodes_on_death_and_damages_in_area() {
        let mut s = arena();
        let barrel = s.spawn_entity(EntityKind::Barrel, 12.0, 8.0); // dist 1.5 al jugador
        let imp = s.spawn_entity(EntityKind::Imp, 13.5, 8.0); // dist 1.5 al barril
        let eye = s.spawn_entity(EntityKind::Eye, 13.0, 6.5); // dist 1.80 al barril
        let far = s.spawn_entity(EntityKind::Imp, 5.5, 2.5); // fuera de radio

        s.damage_entity(barrel, 12);
        assert!(!s.entities[barrel].alive);
        // Jugador: dist 1.5 → ceil(45 * (1 - 1.5/2.5)) = 18.
        assert_eq!(s.player.hp, MAX_HP - 18);
        assert!(s.entities[imp].alive);
        assert_eq!(s.entities[imp].hp, IMP_HP - 18);
        // Ojo a sqrt(1.0^2 + 1.5^2) = 1.8028 → ceil(45 * 0.2789) = 13 → 7 hp.
        assert!(s.entities[eye].alive);
        assert_eq!(s.entities[eye].hp, EYE_HP - 13);
        assert_eq!(s.entities[far].hp, IMP_HP);
        // El muro retrocede 1.0 celda por la baja del barril (0.4 - 1.0 = -0.6).
        assert!((s.wall_x - (-0.6)).abs() < 1e-4, "wall_x={}", s.wall_x);
        assert!(s.particles.iter().any(|p| p.kind == PK_EMBER));
    }

    #[test]
    fn explosion_does_not_damage_through_pillars() {
        let mut s = arena();
        let mut rows = ["#..............#"; crate::config::MAP_SIZE];
        rows[0] = "################";
        rows[crate::config::MAP_SIZE - 1] = "################";
        rows[7] = "#........=.....#";
        rows[8] = "#........=.....E";
        rows[9] = "#........=.....#";
        s.map = Map::from_rows(&rows);
        s.player.x = 10.5;
        s.player.y = 8.5;
        // Barril al oeste del pilar (columna 9); jugador e Imp al este.
        let barrel = s.spawn_entity(EntityKind::Barrel, 8.5, 8.5);
        let imp = s.spawn_entity(EntityKind::Imp, 10.5, 7.5);
        assert!((s.player.x - 8.5).abs() < 2.5);
        s.damage_entity(barrel, 12);
        assert_eq!(s.player.hp, MAX_HP, "el pilar debe bloquear la explosión");
        assert_eq!(s.entities[imp].hp, IMP_HP, "el pilar debe bloquear la explosión al Imp");
    }

    #[test]
    fn explosion_damages_targets_in_line_of_sight() {
        let mut s = arena();
        s.player.x = 10.5;
        s.player.y = 8.0;
        let barrel = s.spawn_entity(EntityKind::Barrel, 12.0, 8.0); // 1.5 c
        let imp = s.spawn_entity(EntityKind::Imp, 12.0, 9.0); // 1.0 c
        let dmg_imp = explosion_damage(1.0);
        s.damage_entity(barrel, 12);
        assert_eq!(s.player.hp, MAX_HP - 18);
        assert_eq!(s.entities[imp].hp, IMP_HP - dmg_imp);
    }

    #[test]
    fn barrel_explosion_chains_to_other_barrels() {
        let mut s = arena();
        let b1 = s.spawn_entity(EntityKind::Barrel, 12.0, 8.0); // objetivo (1.5 del jugador)
        let b2 = s.spawn_entity(EntityKind::Barrel, 13.5, 8.0); // a 1.5 de b1
        let b3 = s.spawn_entity(EntityKind::Barrel, 13.5, 6.5); // a 2.12 de b1 y 1.5 de b2

        s.damage_entity(b1, 12);
        assert!(!s.entities[b1].alive);
        assert!(!s.entities[b2].alive, "b2 debe detonar por la onda de b1");
        assert!(!s.entities[b3].alive, "b3 debe detonar en cadena por b2");
        // Solo la explosión de b1 (dist 1.5) alcanza al jugador: 18 de daño.
        assert_eq!(s.player.hp, MAX_HP - 18);
    }

    #[test]
    fn barrel_outside_radius_does_no_damage() {
        let mut s = arena();
        let barrel = s.spawn_entity(EntityKind::Barrel, 13.5, 8.0); // a 3.0 del jugador
        s.entities[barrel].hp = 1;
        s.damage_entity(barrel, 1);
        assert!(!s.entities[barrel].alive);
        assert_eq!(s.player.hp, MAX_HP);
    }

    // ------------------------------------------------------------- perdigones

    #[test]
    fn find_target_at_respects_range_walls_and_nearest() {
        let mut s = arena();
        s.player.x = 4.5;
        s.player.y = 8.0;
        let near = s.spawn_entity(EntityKind::Imp, 6.5, 8.0);
        let far = s.spawn_entity(EntityKind::Imp, 9.5, 8.0);
        assert_eq!(
            s.find_target_at(0.0, SHOTGUN_RANGE, SHOTGUN_HIT_RADIUS_SCALE),
            Some(near)
        );
        // Fuera de alcance (el más cercano está a 2 celdas y el alcance es 1.5) no hay objetivo.
        assert_eq!(s.find_target_at(0.0, 1.5, SHOTGUN_HIT_RADIUS_SCALE), None);
        // Ángulo desviado: no toca.
        assert_eq!(s.find_target_at(0.5, SHOTGUN_RANGE, SHOTGUN_HIT_RADIUS_SCALE), None);
        assert_eq!(s.entities[far].hp, IMP_HP);
    }

    // ------------------------------------------------------- limpieza / determinismo

    #[test]
    fn killed_entities_are_cleaned_up_after_update() {
        let mut s = arena();
        s.spawn_entity(EntityKind::Imp, 13.5, 8.0);
        s.damage_entity(0, 30);
        assert!(!s.entities[0].alive);
        s.update(InputFrame::default(), 16);
        assert!(s.entities.is_empty());
    }

    #[test]
    fn simulation_with_entities_is_deterministic() {
        fn build() -> GameState {
            let mut s = GameState::new(77);
            s.entities.clear();
            s.player.x = 4.5;
            s.player.y = 8.0;
            s.spawn_entity(EntityKind::Imp, 7.5, 8.0);
            s.spawn_entity(EntityKind::Eye, 9.5, 8.5);
            s.spawn_entity(EntityKind::Barrel, 3.5, 6.5);
            s.spawn_entity(EntityKind::Imp, 2.5, 11.5);
            s
        }
        let mut a = build();
        let mut b = build();
        for i in 0..400u32 {
            let input = InputFrame {
                move_x: ((i % 5) as f32 - 2.0) * 0.3,
                move_y: 0.8,
                turn: if i % 60 < 30 { 0.04 } else { -0.02 },
                fire: i % 12 == 0,
            };
            a.update(input, 16);
            b.update(input, 16);
        }
        assert_eq!(a, b);
        assert!(
            a.player.hp != MAX_HP || a.kills > 0 || a.is_finished(),
            "debe haber combate/daño en la simulación"
        );
    }
}
