use crate::physics::aabb::Aabb;
use crate::physics::collision::TileGrid;
use crate::player::fsm::SlashDir;

pub const MAX_ROOM_ENEMIES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    MossStalker,
    SporeWasp,
    MossboundHusk,
    PogoOrb,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnemyState {
    Patrol,
    Telegraph { timer: f32, duration: f32 },
    Attack { timer: f32, duration: f32 },
    HurtStagger { timer: f32 },
    Dead,
}

#[derive(Debug, Clone, Copy)]
pub enum EnemyEvent {
    TelegraphAlert {
        x: f32,
        y: f32,
        #[allow(dead_code)]
        kind: EnemyKind,
    },
    AttackStrike {
        x: f32,
        y: f32,
        #[allow(dead_code)]
        dir: i8,
        kind: EnemyKind,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct EnemySpawnDef {
    pub id: u32,
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone)]
pub struct Enemy {
    pub id: u32,
    pub kind: EnemyKind,
    pub state: EnemyState,
    pub aabb: Aabb,
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub dir: i8,
    pub speed: f32,
    pub vx: f32,
    pub vy: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub alive: bool,
    pub hit_flash_timer: f32,
    pub knockback_vx: f32,
    pub attack_cooldown: f32,
    pub pulse_timer: f32,
    pub bob_phase: f32,
}

impl Enemy {
    pub fn from_spawn(def: &EnemySpawnDef) -> Self {
        match def.kind {
            EnemyKind::MossStalker => Self::new_moss_stalker(def.id, def.x, def.y),
            EnemyKind::SporeWasp => Self::new_spore_wasp(def.id, def.x, def.y),
            EnemyKind::MossboundHusk => Self::new_mossbound_husk(def.id, def.x, def.y),
            EnemyKind::PogoOrb => Self::new_pogo_orb(def.id, def.x, def.y),
        }
    }

    pub fn new_moss_stalker(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            kind: EnemyKind::MossStalker,
            state: EnemyState::Patrol,
            aabb: Aabb::new(x, y, 36.0, 28.0),
            spawn_x: x,
            spawn_y: y,
            dir: if id % 2 == 0 { -1 } else { 1 },
            speed: 96.0,
            vx: 0.0,
            vy: 0.0,
            hp: 3,
            max_hp: 3,
            alive: true,
            hit_flash_timer: 0.0,
            knockback_vx: 0.0,
            attack_cooldown: 0.35,
            pulse_timer: 0.0,
            bob_phase: (id as f32) * 1.13,
        }
    }

    pub fn new_spore_wasp(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            kind: EnemyKind::SporeWasp,
            state: EnemyState::Patrol,
            aabb: Aabb::new(x, y, 36.0, 30.0),
            spawn_x: x,
            spawn_y: y,
            dir: if id % 2 == 0 { 1 } else { -1 },
            speed: 78.0,
            vx: 0.0,
            vy: 0.0,
            hp: 2,
            max_hp: 2,
            alive: true,
            hit_flash_timer: 0.0,
            knockback_vx: 0.0,
            attack_cooldown: 0.0,
            pulse_timer: 0.0,
            bob_phase: (id as f32) * 0.93,
        }
    }

    pub fn new_mossbound_husk(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            kind: EnemyKind::MossboundHusk,
            state: EnemyState::Patrol,
            aabb: Aabb::new(x, y, 44.0, 56.0),
            spawn_x: x,
            spawn_y: y,
            dir: -1,
            speed: 54.0,
            vx: 0.0,
            vy: 0.0,
            hp: 6,
            max_hp: 6,
            alive: true,
            hit_flash_timer: 0.0,
            knockback_vx: 0.0,
            attack_cooldown: 0.50,
            pulse_timer: 0.0,
            bob_phase: (id as f32) * 1.71,
        }
    }

    pub fn new_pogo_orb(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            kind: EnemyKind::PogoOrb,
            state: EnemyState::Patrol,
            aabb: Aabb::new(x, y, 34.0, 34.0),
            spawn_x: x,
            spawn_y: y,
            dir: 0,
            speed: 0.0,
            vx: 0.0,
            vy: 0.0,
            hp: 999,
            max_hp: 999,
            alive: true,
            hit_flash_timer: 0.0,
            knockback_vx: 0.0,
            attack_cooldown: 0.0,
            pulse_timer: 0.0,
            bob_phase: (id as f32) * 1.37,
        }
    }

    #[allow(dead_code)]
    pub fn new_beetle(id: u32, x: f32, y: f32) -> Self {
        Self::new_moss_stalker(id, x, y)
    }

    #[allow(dead_code)]
    pub fn new_wasp(id: u32, x: f32, y: f32) -> Self {
        Self::new_spore_wasp(id, x, y)
    }

    pub fn reset(&mut self) {
        self.aabb.x = self.spawn_x;
        self.aabb.y = self.spawn_y;
        self.state = EnemyState::Patrol;
        self.dir = match self.kind {
            EnemyKind::MossStalker => {
                if self.id % 2 == 0 {
                    -1
                } else {
                    1
                }
            }
            EnemyKind::SporeWasp => {
                if self.id % 2 == 0 {
                    1
                } else {
                    -1
                }
            }
            EnemyKind::MossboundHusk => -1,
            EnemyKind::PogoOrb => 0,
        };
        self.vx = 0.0;
        self.vy = 0.0;
        self.hp = self.max_hp;
        self.alive = true;
        self.hit_flash_timer = 0.0;
        self.knockback_vx = 0.0;
        self.attack_cooldown = match self.kind {
            EnemyKind::MossboundHusk => 0.50,
            EnemyKind::MossStalker => 0.35,
            _ => 0.0,
        };
        self.pulse_timer = 0.0;
    }

    pub fn is_combat_enemy(&self) -> bool {
        !matches!(self.kind, EnemyKind::PogoOrb)
    }

    pub fn is_hazardous(&self) -> bool {
        self.alive && self.is_combat_enemy() && !matches!(self.state, EnemyState::Dead)
    }

    pub fn silk_on_hit(&self) -> f32 {
        match self.kind {
            EnemyKind::MossboundHusk => 24.0,
            EnemyKind::MossStalker | EnemyKind::SporeWasp => 16.0,
            EnemyKind::PogoOrb => 12.0,
        }
    }

    pub fn silk_kill_bonus(&self) -> f32 {
        match self.kind {
            EnemyKind::MossboundHusk => 10.0,
            EnemyKind::MossStalker | EnemyKind::SporeWasp => 6.0,
            EnemyKind::PogoOrb => 0.0,
        }
    }

    pub fn rosary_reward(&self) -> u32 {
        match self.kind {
            EnemyKind::MossboundHusk => 30,
            EnemyKind::SporeWasp => 20,
            EnemyKind::MossStalker => 15,
            EnemyKind::PogoOrb => 0,
        }
    }

    pub fn telegraph_progress(&self) -> Option<f32> {
        if let EnemyState::Telegraph { timer, duration } = self.state {
            Some((timer / duration.max(0.001)).clamp(0.0, 1.0))
        } else {
            None
        }
    }

    pub fn attack_progress(&self) -> Option<f32> {
        if let EnemyState::Attack { timer, duration } = self.state {
            Some((timer / duration.max(0.001)).clamp(0.0, 1.0))
        } else {
            None
        }
    }

    /// Active melee cleave / lunge hitbox in front of attacking enemies.
    pub fn attack_hitbox(&self) -> Option<Aabb> {
        if !self.alive {
            return None;
        }
        let p = self.attack_progress()?;
        match self.kind {
            EnemyKind::MossboundHusk if (0.15..=0.85).contains(&p) => {
                let x = if self.dir > 0 {
                    self.aabb.right() - 4.0
                } else {
                    self.aabb.left() - 34.0
                };
                Some(Aabb::new(x, self.aabb.y + 8.0, 38.0, 42.0))
            }
            EnemyKind::MossStalker if (0.08..=0.92).contains(&p) => {
                let x = if self.dir > 0 {
                    self.aabb.right() - 2.0
                } else {
                    self.aabb.left() - 12.0
                };
                Some(Aabb::new(x, self.aabb.y + 2.0, 14.0, 24.0))
            }
            _ => None,
        }
    }

    /// Applies player Needle damage & knockback, returning `true` if defeated.
    pub fn take_hit(&mut self, slash_dir: SlashDir, recoil: f32) -> bool {
        self.hit_flash_timer = 0.12;
        self.pulse_timer = 0.25;

        match self.kind {
            EnemyKind::PogoOrb => false,
            EnemyKind::MossStalker | EnemyKind::SporeWasp | EnemyKind::MossboundHusk => {
                let kb_dir = match slash_dir {
                    SlashDir::Left => -1.0,
                    SlashDir::Right => 1.0,
                    SlashDir::Up | SlashDir::Down => 0.0,
                };
                let kb_scale = if self.kind == EnemyKind::MossboundHusk {
                    0.55
                } else {
                    1.15
                };
                self.knockback_vx = kb_dir * recoil * kb_scale;
                self.hp -= 1;
                if self.hp <= 0 {
                    self.hp = 0;
                    self.alive = false;
                    self.state = EnemyState::Dead;
                    true
                } else {
                    let was_husk_attack = self.kind == EnemyKind::MossboundHusk
                        && matches!(self.state, EnemyState::Attack { .. });
                    self.state = EnemyState::HurtStagger {
                        timer: if was_husk_attack { 0.09 } else { 0.16 },
                    };
                    false
                }
            }
        }
    }

    pub fn update_sim(
        &mut self,
        dt: f32,
        grid: &TileGrid,
        player_pos: (f32, f32),
        events: &mut Vec<EnemyEvent>,
    ) {
        if !self.alive || matches!(self.state, EnemyState::Dead) {
            return;
        }

        self.bob_phase += dt * 3.0;
        self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);

        let dx_p = player_pos.0 - self.aabb.center_x();
        let dy_p = player_pos.1 - self.aabb.center_y();

        match self.kind {
            EnemyKind::PogoOrb => {
                self.aabb.y = self.spawn_y + (self.bob_phase * 0.9).sin() * 7.0;
            }
            EnemyKind::SporeWasp => {
                match self.state {
                    EnemyState::HurtStagger { timer } => {
                        let next = timer - dt;
                        let vx = self.knockback_vx;
                        self.knockback_vx *= (1.0 - 9.0 * dt).max(0.0);
                        let _ = grid.move_and_collide(&mut self.aabb, vx * dt, 0.0, 0.0, false);
                        if next <= 0.0 {
                            self.knockback_vx = 0.0;
                            self.state = EnemyState::Patrol;
                        } else {
                            self.state = EnemyState::HurtStagger { timer: next };
                        }
                    }
                    _ => {
                        let dist_sq = dx_p * dx_p + dy_p * dy_p;
                        let home_dx = self.aabb.x - self.spawn_x;
                        let home_dy = self.aabb.y - self.spawn_y;
                        let near_home = home_dx * home_dx + home_dy * home_dy < 250.0 * 250.0;

                        let (target_x, target_y, follow_rate) = if dist_sq < 250.0 * 250.0 && near_home {
                            self.dir = if dx_p >= 0.0 { 1 } else { -1 };
                            (
                                (player_pos.0 - self.aabb.w * 0.5).clamp(self.spawn_x - 210.0, self.spawn_x + 210.0),
                                (player_pos.1 - 24.0 + (self.bob_phase * 1.4).sin() * 18.0)
                                    .clamp(self.spawn_y - 110.0, self.spawn_y + 110.0),
                                1.55,
                            )
                        } else {
                            (
                                self.spawn_x + (self.bob_phase * 0.55).sin() * 76.0,
                                self.spawn_y + (self.bob_phase * 1.15).sin() * 26.0,
                                3.6,
                            )
                        };

                        let step_x = ((target_x - self.aabb.x) * follow_rate).clamp(-self.speed, self.speed);
                        let step_y = ((target_y - self.aabb.y) * follow_rate).clamp(-self.speed, self.speed);
                        if dist_sq >= 250.0 * 250.0 && step_x.abs() > 2.0 {
                            self.dir = if step_x >= 0.0 { 1 } else { -1 };
                        }
                        self.vx = step_x;
                        self.vy = step_y;
                        let _ = grid.move_and_collide(&mut self.aabb, step_x * dt, step_y * dt, 0.0, false);
                        self.state = EnemyState::Patrol;
                    }
                }
            }
            EnemyKind::MossStalker => {
                match self.state {
                    EnemyState::HurtStagger { timer } => {
                        let next = timer - dt;
                        let mv = self.knockback_vx;
                        self.knockback_vx *= (1.0 - 11.0 * dt).max(0.0);
                        let _ = grid.move_and_collide(&mut self.aabb, mv * dt, 260.0 * dt, 0.0, false);
                        if next <= 0.0 {
                            self.knockback_vx = 0.0;
                            self.state = EnemyState::Patrol;
                        } else {
                            self.state = EnemyState::HurtStagger { timer: next };
                        }
                    }
                    EnemyState::Patrol => {
                        // Ledge-turn check
                        let probe_x = if self.dir > 0 {
                            self.aabb.right() + 6.0
                        } else {
                            self.aabb.left() - 6.0
                        };
                        if !grid.has_solid_below_point(probe_x, self.aabb.bottom() + 6.0) {
                            self.dir = -self.dir;
                        }
                        let mv = self.dir as f32 * self.speed;
                        self.vx = mv;
                        let res = grid.move_and_collide(&mut self.aabb, mv * dt, 260.0 * dt, 0.0, false);
                        if res.collided_x {
                            self.dir = -self.dir;
                        }

                        if self.attack_cooldown <= 0.0 && dx_p.abs() < 210.0 && dy_p.abs() < 64.0 {
                            self.dir = if dx_p >= 0.0 { 1 } else { -1 };
                            self.vx = 0.0;
                            self.state = EnemyState::Telegraph {
                                timer: 0.0,
                                duration: 0.34,
                            };
                            events.push(EnemyEvent::TelegraphAlert {
                                x: self.aabb.center_x(),
                                y: self.aabb.top(),
                                kind: self.kind,
                            });
                        }
                    }
                    EnemyState::Telegraph { timer, duration } => {
                        self.vx = 0.0;
                        if dx_p.abs() > 8.0 {
                            self.dir = if dx_p >= 0.0 { 1 } else { -1 };
                        }
                        let _ = grid.move_and_collide(&mut self.aabb, 0.0, 260.0 * dt, 0.0, false);
                        let next = timer + dt;
                        if next >= duration {
                            self.state = EnemyState::Attack {
                                timer: 0.0,
                                duration: 0.26,
                            };
                            events.push(EnemyEvent::AttackStrike {
                                x: self.aabb.center_x(),
                                y: self.aabb.center_y(),
                                dir: self.dir,
                                kind: self.kind,
                            });
                        } else {
                            self.state = EnemyState::Telegraph {
                                timer: next,
                                duration,
                            };
                        }
                    }
                    EnemyState::Attack { timer, duration } => {
                        let next = timer + dt;
                        let probe_x = if self.dir > 0 {
                            self.aabb.right() + 8.0
                        } else {
                            self.aabb.left() - 8.0
                        };
                        let has_floor = grid.has_solid_below_point(probe_x, self.aabb.bottom() + 6.0);
                        let mv = if has_floor {
                            self.dir as f32 * 320.0
                        } else {
                            0.0
                        };
                        self.vx = mv;
                        let res = grid.move_and_collide(&mut self.aabb, mv * dt, 260.0 * dt, 0.0, false);
                        if next >= duration || res.collided_x {
                            self.attack_cooldown = 0.90;
                            self.vx = 0.0;
                            self.state = EnemyState::Patrol;
                        } else {
                            self.state = EnemyState::Attack {
                                timer: next,
                                duration,
                            };
                        }
                    }
                    EnemyState::Dead => {}
                }
            }
            EnemyKind::MossboundHusk => {
                match self.state {
                    EnemyState::HurtStagger { timer } => {
                        let next = timer - dt;
                        let mv = self.knockback_vx;
                        self.knockback_vx *= (1.0 - 12.0 * dt).max(0.0);
                        let _ = grid.move_and_collide(&mut self.aabb, mv * dt, 280.0 * dt, 0.0, false);
                        if next <= 0.0 {
                            self.knockback_vx = 0.0;
                            self.state = EnemyState::Patrol;
                        } else {
                            self.state = EnemyState::HurtStagger { timer: next };
                        }
                    }
                    EnemyState::Patrol => {
                        let probe_x = if self.dir > 0 {
                            self.aabb.right() + 8.0
                        } else {
                            self.aabb.left() - 8.0
                        };
                        if !grid.has_solid_below_point(probe_x, self.aabb.bottom() + 6.0) {
                            self.dir = -self.dir;
                        }
                        let mv = self.dir as f32 * self.speed;
                        self.vx = mv;
                        let res = grid.move_and_collide(&mut self.aabb, mv * dt, 280.0 * dt, 0.0, false);
                        if res.collided_x {
                            self.dir = -self.dir;
                        }

                        if self.attack_cooldown <= 0.0 && dx_p.abs() < 118.0 && dy_p.abs() < 58.0 {
                            self.dir = if dx_p >= 0.0 { 1 } else { -1 };
                            self.vx = 0.0;
                            self.state = EnemyState::Telegraph {
                                timer: 0.0,
                                duration: 0.48,
                            };
                            events.push(EnemyEvent::TelegraphAlert {
                                x: self.aabb.center_x() + self.dir as f32 * 14.0,
                                y: self.aabb.top() + 6.0,
                                kind: self.kind,
                            });
                        }
                    }
                    EnemyState::Telegraph { timer, duration } => {
                        self.vx = 0.0;
                        let _ = grid.move_and_collide(&mut self.aabb, 0.0, 280.0 * dt, 0.0, false);
                        let next = timer + dt;
                        if next >= duration {
                            self.state = EnemyState::Attack {
                                timer: 0.0,
                                duration: 0.22,
                            };
                            events.push(EnemyEvent::AttackStrike {
                                x: self.aabb.center_x() + self.dir as f32 * 26.0,
                                y: self.aabb.center_y(),
                                dir: self.dir,
                                kind: self.kind,
                            });
                        } else {
                            self.state = EnemyState::Telegraph {
                                timer: next,
                                duration,
                            };
                        }
                    }
                    EnemyState::Attack { timer, duration } => {
                        let next = timer + dt;
                        let p = (next / duration.max(0.001)).clamp(0.0, 1.0);
                        let probe_x = if self.dir > 0 {
                            self.aabb.right() + 10.0
                        } else {
                            self.aabb.left() - 10.0
                        };
                        let mv = if p < 0.55 && grid.has_solid_below_point(probe_x, self.aabb.bottom() + 6.0) {
                            self.dir as f32 * 135.0
                        } else {
                            0.0
                        };
                        self.vx = mv;
                        let _ = grid.move_and_collide(&mut self.aabb, mv * dt, 280.0 * dt, 0.0, false);
                        if next >= duration {
                            self.attack_cooldown = 1.10;
                            self.vx = 0.0;
                            self.state = EnemyState::Patrol;
                        } else {
                            self.state = EnemyState::Attack {
                                timer: next,
                                duration,
                            };
                        }
                    }
                    EnemyState::Dead => {}
                }
            }
        }
    }

    /// VFX timers keep ticking even during hitstop so hit-flash stays crisp.
    pub fn update_vfx_timers(&mut self, dt: f32) {
        self.hit_flash_timer = (self.hit_flash_timer - dt).max(0.0);
        self.pulse_timer = (self.pulse_timer - dt).max(0.0);
    }
}

/// Fixed-capacity room enemy pool reused across room transitions with zero heap reallocations.
#[derive(Debug, Clone)]
pub struct EnemyPool {
    enemies: Vec<Enemy>,
}

impl EnemyPool {
    pub fn new() -> Self {
        Self {
            enemies: Vec::with_capacity(MAX_ROOM_ENEMIES),
        }
    }

    pub fn spawn_room(&mut self, spawns: &[EnemySpawnDef]) {
        self.enemies.clear();
        for def in spawns.iter().take(MAX_ROOM_ENEMIES) {
            self.enemies.push(Enemy::from_spawn(def));
        }
    }

    pub fn reset_all(&mut self) {
        for e in &mut self.enemies {
            e.reset();
        }
    }

    pub fn as_slice(&self) -> &[Enemy] {
        &self.enemies
    }

    pub fn as_mut_slice(&mut self) -> &mut [Enemy] {
        &mut self.enemies
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.enemies.len()
    }

    #[allow(dead_code)]
    pub fn capacity(&self) -> usize {
        self.enemies.capacity()
    }

    pub fn update_sim(
        &mut self,
        dt: f32,
        grid: &TileGrid,
        player_pos: (f32, f32),
        events: &mut Vec<EnemyEvent>,
    ) {
        for e in &mut self.enemies {
            e.update_sim(dt, grid, player_pos, events);
        }
    }

    pub fn update_vfx_timers(&mut self, dt: f32) {
        for e in &mut self.enemies {
            e.update_vfx_timers(dt);
        }
    }
}
