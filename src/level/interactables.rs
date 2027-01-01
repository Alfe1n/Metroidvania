use crate::physics::aabb::Aabb;
use crate::physics::collision::TileGrid;

use super::progress::WorldProgress;
use super::world_graph::{
    BreakableWallDef, DestructiblePropDef, GateDef, LeverDef, LoreTabletDef, PropKind, RoomDef,
};

pub const MAX_LEVERS: usize = 4;
pub const MAX_GATES: usize = 4;
pub const MAX_WALLS: usize = 4;
pub const MAX_PROPS: usize = 12;
pub const MAX_TABLETS: usize = 4;
pub const MAX_PICKUPS: usize = 32;

#[derive(Debug, Clone)]
pub struct LeverRuntime {
    pub def: LeverDef,
    pub aabb: Aabb,
    pub triggered: bool,
    pub swing_anim: f32,
    pub hit_flash: f32,
    pub last_slash_id: u32,
}

#[derive(Debug, Clone)]
pub struct GateRuntime {
    pub def: GateDef,
    pub aabb: Aabb,
    pub open: bool,
    pub open_progress: f32,
}

#[derive(Debug, Clone)]
pub struct BreakableWallRuntime {
    pub def: BreakableWallDef,
    pub aabb: Aabb,
    pub hp: i32,
    pub broken: bool,
    pub hit_flash: f32,
    pub shake_timer: f32,
    pub last_slash_id: u32,
}

#[derive(Debug, Clone)]
pub struct PropRuntime {
    pub def: DestructiblePropDef,
    pub aabb: Aabb,
    pub broken: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct CurrencyPickup {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    pub value: u32,
}

impl Default for CurrencyPickup {
    fn default() -> Self {
        Self {
            active: false,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            age: 0.0,
            value: 5,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum InteractEvent {
    LeverTriggered { x: f32, y: f32 },
    GateOpened { x: f32, y: f32 },
    WallCracked { x: f32, y: f32, #[allow(dead_code)] hp_left: i32 },
    WallShattered { x: f32, y: f32 },
    PropShattered { x: f32, y: f32, kind: PropKind },
    CurrencyPickedUp { #[allow(dead_code)] x: f32, #[allow(dead_code)] y: f32, #[allow(dead_code)] amount: u32 },
}

pub struct RoomInteractables {
    pub levers: Vec<LeverRuntime>,
    pub gates: Vec<GateRuntime>,
    pub walls: Vec<BreakableWallRuntime>,
    pub props: Vec<PropRuntime>,
    pub tablets: Vec<LoreTabletDef>,
    pub pickups: [CurrencyPickup; MAX_PICKUPS],
    seed: u32,
}

impl RoomInteractables {
    pub fn new() -> Self {
        Self {
            levers: Vec::with_capacity(MAX_LEVERS),
            gates: Vec::with_capacity(MAX_GATES),
            walls: Vec::with_capacity(MAX_WALLS),
            props: Vec::with_capacity(MAX_PROPS),
            tablets: Vec::with_capacity(MAX_TABLETS),
            pickups: [CurrencyPickup::default(); MAX_PICKUPS],
            seed: 0xC0DE_1234,
        }
    }

    fn rand01(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn spawn_room(&mut self, room: &RoomDef, progress: &WorldProgress, grid: &mut TileGrid) {
        self.levers.clear();
        self.gates.clear();
        self.walls.clear();
        self.props.clear();
        self.tablets.clear();
        for p in &mut self.pickups {
            p.active = false;
        }
        grid.clear_blocked_overrides();

        let ts = grid.tile_size;

        for &l in room.levers.iter().take(MAX_LEVERS) {
            let trig = progress.is_set(l.flag_id) || progress.is_set(l.gate_flag_id);
            self.levers.push(LeverRuntime {
                def: l,
                aabb: Aabb::new(l.x - 16.0, l.floor_y - 38.0, 32.0, 38.0),
                triggered: trig,
                swing_anim: if trig { 1.0 } else { 0.0 },
                hit_flash: 0.0,
                last_slash_id: 0,
            });
        }

        for &g in room.shortcut_gates.iter().take(MAX_GATES) {
            let open = progress.is_set(g.flag_id);
            let h = (g.row_bottom - g.row_top + 1) as f32 * ts;
            self.gates.push(GateRuntime {
                def: g,
                aabb: Aabb::new(g.col as f32 * ts, g.row_top as f32 * ts, ts, h),
                open,
                open_progress: if open { 1.0 } else { 0.0 },
            });
            if !open {
                for r in g.row_top..=g.row_bottom {
                    grid.set_blocked(g.col, r, true);
                }
            }
        }

        for &w in room.breakable_walls.iter().take(MAX_WALLS) {
            let broken = progress.is_set(w.flag_id);
            let h = (w.row_bottom - w.row_top + 1) as f32 * ts;
            self.walls.push(BreakableWallRuntime {
                def: w,
                aabb: Aabb::new(w.col as f32 * ts, w.row_top as f32 * ts, ts, h),
                hp: if broken { 0 } else { w.max_hp },
                broken,
                hit_flash: 0.0,
                shake_timer: 0.0,
                last_slash_id: 0,
            });
            if !broken {
                for r in w.row_top..=w.row_bottom {
                    grid.set_blocked(w.col, r, true);
                }
            }
        }

        for &p in room.props.iter().take(MAX_PROPS) {
            let (pw, ph) = match p.kind {
                PropKind::CeramicUrn => (24.0, 28.0),
                PropKind::MossCrystal => (26.0, 32.0),
                PropKind::RosaryReliquary => (22.0, 42.0),
            };
            self.props.push(PropRuntime {
                def: p,
                aabb: Aabb::new(p.x - pw * 0.5, p.floor_y - ph, pw, ph),
                broken: progress.is_set(p.flag_id),
            });
        }

        for &t in room.lore_tablets.iter().take(MAX_TABLETS) {
            self.tablets.push(t);
        }
    }

    fn spawn_pickup(&mut self, x: f32, y: f32, vx: f32, vy: f32, value: u32) {
        for slot in &mut self.pickups {
            if !slot.active {
                *slot = CurrencyPickup {
                    active: true,
                    x,
                    y,
                    vx,
                    vy,
                    age: 0.0,
                    value,
                };
                return;
            }
        }
    }

    pub fn handle_slash(
        &mut self,
        slash_rect: &Aabb,
        slash_id: u32,
        grid: &mut TileGrid,
        progress: &mut WorldProgress,
        events: &mut Vec<InteractEvent>,
    ) -> bool {
        let mut hit_any = false;
        let mut opened_gate_flag: Option<u8> = None;

        for l in &mut self.levers {
            if l.triggered || l.last_slash_id == slash_id || !slash_rect.overlaps(&l.aabb) {
                continue;
            }
            l.last_slash_id = slash_id;
            l.triggered = true;
            l.hit_flash = 0.14;
            progress.set(l.def.flag_id);
            progress.set(l.def.gate_flag_id);
            opened_gate_flag = Some(l.def.gate_flag_id);
            hit_any = true;
            events.push(InteractEvent::LeverTriggered {
                x: l.aabb.center_x(),
                y: l.aabb.center_y(),
            });
        }

        if let Some(gf) = opened_gate_flag {
            for g in &mut self.gates {
                if g.def.flag_id == gf && !g.open {
                    g.open = true;
                    for r in g.def.row_top..=g.def.row_bottom {
                        grid.set_blocked(g.def.col, r, false);
                    }
                    events.push(InteractEvent::GateOpened {
                        x: g.aabb.center_x(),
                        y: g.aabb.center_y(),
                    });
                }
            }
        }

        for w in &mut self.walls {
            if w.broken || w.last_slash_id == slash_id || !slash_rect.overlaps(&w.aabb.inset(-4.0, 0.0)) {
                continue;
            }
            w.last_slash_id = slash_id;
            w.hp -= 1;
            w.hit_flash = 0.14;
            w.shake_timer = 0.16;
            hit_any = true;
            if w.hp <= 0 {
                w.hp = 0;
                w.broken = true;
                progress.set(w.def.flag_id);
                for r in w.def.row_top..=w.def.row_bottom {
                    grid.set_blocked(w.def.col, r, false);
                }
                events.push(InteractEvent::WallShattered {
                    x: w.aabb.center_x(),
                    y: w.aabb.center_y(),
                });
            } else {
                events.push(InteractEvent::WallCracked {
                    x: w.aabb.center_x(),
                    y: w.aabb.center_y(),
                    hp_left: w.hp,
                });
            }
        }

        let mut drops: [(f32, f32, u8); MAX_PROPS] = [(0.0, 0.0, 0); MAX_PROPS];
        let mut drop_n = 0usize;
        for p in &mut self.props {
            if p.broken || !slash_rect.overlaps(&p.aabb) {
                continue;
            }
            p.broken = true;
            progress.set(p.def.flag_id);
            hit_any = true;
            events.push(InteractEvent::PropShattered {
                x: p.aabb.center_x(),
                y: p.aabb.center_y(),
                kind: p.def.kind,
            });
            if drop_n < MAX_PROPS {
                drops[drop_n] = (p.aabb.center_x(), p.aabb.center_y(), p.def.drop_count);
                drop_n += 1;
            }
        }

        for &(dx, dy, count) in &drops[..drop_n] {
            for _ in 0..count {
                let vx = (self.rand01() - 0.5) * 210.0;
                let vy = -170.0 - self.rand01() * 140.0;
                self.spawn_pickup(dx, dy, vx, vy, 5);
            }
        }

        hit_any
    }

    pub fn update_sim(
        &mut self,
        dt: f32,
        grid: &TileGrid,
        player_aabb: &Aabb,
        progress: &mut WorldProgress,
        events: &mut Vec<InteractEvent>,
    ) {
        for l in &mut self.levers {
            l.hit_flash = (l.hit_flash - dt).max(0.0);
            if l.triggered && l.swing_anim < 1.0 {
                l.swing_anim = (l.swing_anim + dt * 6.5).min(1.0);
            }
        }
        for g in &mut self.gates {
            if g.open && g.open_progress < 1.0 {
                g.open_progress = (g.open_progress + dt * 2.2).min(1.0);
            }
        }
        for w in &mut self.walls {
            w.hit_flash = (w.hit_flash - dt).max(0.0);
            w.shake_timer = (w.shake_timer - dt).max(0.0);
        }

        let px = player_aabb.center_x();
        let py = player_aabb.center_y();
        let collect_rect = player_aabb.inset(-5.0, -5.0);

        for p in &mut self.pickups {
            if !p.active {
                continue;
            }
            p.age += dt;
            let dx = px - p.x;
            let dy = py - p.y;
            let dist = (dx * dx + dy * dy).sqrt();

            if p.age > 0.16 && dist < 120.0 && dist > 1.0 {
                let pull = (1.0 - dist / 120.0) * 620.0 + 180.0;
                p.vx += (dx / dist) * pull * dt * 4.0;
                p.vy += (dy / dist) * pull * dt * 4.0;
                p.vx *= 0.92;
                p.vy *= 0.92;
            } else {
                p.vy = (p.vy + 980.0 * dt).min(640.0);
            }

            let mut box_r = Aabb::new(p.x - 4.0, p.y - 4.0, 8.0, 8.0);
            let res = grid.move_and_collide(&mut box_r, p.vx * dt, p.vy * dt, 0.0, false);
            p.x = box_r.center_x();
            p.y = box_r.center_y();
            if res.hit_floor {
                if p.vy.abs() > 70.0 {
                    p.vy = -p.vy * 0.42;
                } else {
                    p.vy = 0.0;
                }
                p.vx *= 0.86;
            } else if res.hit_ceiling && p.vy < 0.0 {
                p.vy = -p.vy * 0.3;
            }
            if res.collided_x {
                p.vx = -p.vx * 0.5;
            }

            if p.age > 0.12 && collect_rect.overlaps(&box_r) {
                p.active = false;
                progress.add_rosaries(p.value);
                events.push(InteractEvent::CurrencyPickedUp {
                    x: p.x,
                    y: p.y,
                    amount: p.value,
                });
            }
        }
    }

    pub fn nearby_tablet(&self, player_aabb: &Aabb) -> Option<LoreTabletDef> {
        self.tablets
            .iter()
            .copied()
            .find(|t| player_aabb.overlaps(&t.interact_rect()))
    }
}
