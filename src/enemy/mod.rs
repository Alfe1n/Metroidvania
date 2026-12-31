use crate::physics::aabb::Aabb;
use crate::physics::collision::TileGrid;
use crate::player::fsm::SlashDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    PatrolBeetle,
    PogoOrb,
    CavernWasp,
}

#[derive(Debug, Clone)]
pub struct Enemy {
    pub id: u32,
    pub kind: EnemyKind,
    pub aabb: Aabb,
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub dir: i8,
    pub speed: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub alive: bool,
    pub hit_flash_timer: f32,
    pub knockback_vx: f32,
    pub respawn_timer: f32,
    pub pulse_timer: f32,
    pub bob_phase: f32,
}

impl Enemy {
    pub fn new_beetle(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            kind: EnemyKind::PatrolBeetle,
            aabb: Aabb::new(x, y, 36.0, 26.0),
            spawn_x: x,
            spawn_y: y,
            dir: 1,
            speed: 95.0,
            hp: 3,
            max_hp: 3,
            alive: true,
            hit_flash_timer: 0.0,
            knockback_vx: 0.0,
            respawn_timer: 0.0,
            pulse_timer: 0.0,
            bob_phase: (id as f32) * 1.1,
        }
    }

    pub fn new_pogo_orb(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            kind: EnemyKind::PogoOrb,
            aabb: Aabb::new(x, y, 34.0, 34.0),
            spawn_x: x,
            spawn_y: y,
            dir: 0,
            speed: 0.0,
            hp: 999,
            max_hp: 999,
            alive: true,
            hit_flash_timer: 0.0,
            knockback_vx: 0.0,
            respawn_timer: 0.0,
            pulse_timer: 0.0,
            bob_phase: (id as f32) * 1.37,
        }
    }

    pub fn new_wasp(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            kind: EnemyKind::CavernWasp,
            aabb: Aabb::new(x, y, 34.0, 28.0),
            spawn_x: x,
            spawn_y: y,
            dir: if id % 2 == 0 { 1 } else { -1 },
            speed: 60.0,
            hp: 2,
            max_hp: 2,
            alive: true,
            hit_flash_timer: 0.0,
            knockback_vx: 0.0,
            respawn_timer: 0.0,
            pulse_timer: 0.0,
            bob_phase: (id as f32) * 0.93,
        }
    }

    pub fn reset(&mut self) {
        self.aabb.x = self.spawn_x;
        self.aabb.y = self.spawn_y;
        self.dir = match self.kind {
            EnemyKind::PatrolBeetle => 1,
            EnemyKind::CavernWasp => if self.id % 2 == 0 { 1 } else { -1 },
            EnemyKind::PogoOrb => 0,
        };
        self.hp = self.max_hp;
        self.alive = true;
        self.hit_flash_timer = 0.0;
        self.knockback_vx = 0.0;
        self.respawn_timer = 0.0;
        self.pulse_timer = 0.0;
    }

    /// Applies damage/feedback and returns `true` if the enemy was defeated.
    pub fn take_hit(&mut self, slash_dir: SlashDir, recoil: f32) -> bool {
        self.hit_flash_timer = 0.10;
        self.pulse_timer = 0.25;

        match self.kind {
            EnemyKind::PogoOrb => false,
            EnemyKind::PatrolBeetle | EnemyKind::CavernWasp => {
                let kb_dir = match slash_dir {
                    SlashDir::Left => -1.0,
                    SlashDir::Right => 1.0,
                    SlashDir::Up | SlashDir::Down => 0.0,
                };
                self.knockback_vx = kb_dir * recoil * 1.15;
                self.hp -= 1;
                if self.hp <= 0 {
                    self.alive = false;
                    self.respawn_timer = if self.kind == EnemyKind::CavernWasp {
                        4.0
                    } else {
                        3.0
                    };
                    true
                } else {
                    false
                }
            }
        }
    }

    pub fn update_sim(&mut self, dt: f32, grid: &TileGrid) {
        if !self.alive {
            self.respawn_timer -= dt;
            if self.respawn_timer <= 0.0 {
                self.reset();
            }
            return;
        }

        self.bob_phase += dt * 3.0;

        match self.kind {
            EnemyKind::PogoOrb => {
                self.aabb.y = self.spawn_y + (self.bob_phase * 0.9).sin() * 7.0;
            }
            EnemyKind::CavernWasp => {
                if self.knockback_vx.abs() > 8.0 {
                    self.aabb.x += self.knockback_vx * dt;
                    self.knockback_vx *= (1.0 - 9.0 * dt).max(0.0);
                } else {
                    self.knockback_vx = 0.0;
                    let prev_x = self.aabb.x;
                    // Smooth figure-8 hovering patrol around spawn point
                    let target_x = self.spawn_x + (self.bob_phase * 0.55).sin() * 74.0;
                    let target_y = self.spawn_y + (self.bob_phase * 1.10).sin() * 26.0;
                    self.aabb.x += (target_x - self.aabb.x) * (4.0 * dt).min(1.0);
                    self.aabb.y += (target_y - self.aabb.y) * (4.0 * dt).min(1.0);
                    let dx = self.aabb.x - prev_x;
                    if dx.abs() > 0.02 {
                        self.dir = if dx >= 0.0 { 1 } else { -1 };
                    }
                }
            }
            EnemyKind::PatrolBeetle => {
                let move_vx = if self.knockback_vx.abs() > 8.0 {
                    let v = self.knockback_vx;
                    self.knockback_vx *= (1.0 - 11.0 * dt).max(0.0);
                    v
                } else {
                    self.knockback_vx = 0.0;
                    self.dir as f32 * self.speed
                };

                // Edge check before stepping off platform
                if self.knockback_vx.abs() <= 8.0 {
                    let probe_x = if self.dir > 0 {
                        self.aabb.right() + 6.0
                    } else {
                        self.aabb.left() - 6.0
                    };
                    let probe_y = self.aabb.bottom() + 6.0;
                    if !grid.has_solid_below_point(probe_x, probe_y) {
                        self.dir = -self.dir;
                    }
                }

                let res = grid.move_and_collide(&mut self.aabb, move_vx * dt, 240.0 * dt, 0.0, false);
                if res.collided_x && self.knockback_vx.abs() <= 8.0 {
                    self.dir = -self.dir;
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
