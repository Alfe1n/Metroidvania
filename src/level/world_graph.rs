use crate::enemy::{EnemyKind, EnemySpawnDef};
use crate::level::progress::*;
use crate::physics::aabb::Aabb;
use crate::physics::collision::{TileGrid, TileKind};

pub const ROOM_COLS: usize = 38;
pub const ROOM_ROWS: usize = 22;
pub const TILE_SIZE: f32 = 40.0;
const FLOOR_ROW: usize = 18;
const FLOOR_Y: f32 = FLOOR_ROW as f32 * TILE_SIZE; // 720.0
const PLAYER_STAND_Y: f32 = FLOOR_Y - 44.0; // 676.0

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateEdge {
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub struct TransitionGate {
    pub edge: GateEdge,
    pub trigger: Aabb,
    pub target_room: &'static str,
    pub target_spawn: &'static str,
    pub walk_dir: i8,
}

#[derive(Debug, Clone, Copy)]
pub struct SpawnPoint {
    pub id: &'static str,
    pub x: f32,
    pub y: f32,
    pub facing: i8,
    #[allow(dead_code)]
    pub walk_in_dir: i8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BenchDef {
    pub id: &'static str,
    pub x: f32,
    pub floor_y: f32,
    pub seat_facing: i8,
}

impl BenchDef {
    pub fn interact_rect(&self) -> Aabb {
        Aabb::new(self.x - 44.0, self.floor_y - 54.0, 88.0, 54.0)
    }

    pub fn seat_spawn(&self) -> (f32, f32) {
        (self.x - 12.0, self.floor_y - 44.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckpointState {
    pub room_id: &'static str,
    pub bench_id: Option<&'static str>,
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub facing: i8,
}

impl CheckpointState {
    pub fn initial(world: &WorldGraph) -> Self {
        let r0 = world.room(0);
        let sp = r0.spawn_point("default");
        Self {
            room_id: r0.id,
            bench_id: None,
            spawn_x: sp.x,
            spawn_y: sp.y,
            facing: sp.facing,
        }
    }

    pub fn set_bench(&mut self, room_id: &'static str, bench: &BenchDef) {
        let (sx, sy) = bench.seat_spawn();
        self.room_id = room_id;
        self.bench_id = Some(bench.id);
        self.spawn_x = sx;
        self.spawn_y = sy;
        self.facing = bench.seat_facing;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeverDef {
    #[allow(dead_code)]
    pub id: &'static str,
    pub flag_id: u8,
    pub gate_flag_id: u8,
    pub x: f32,
    pub floor_y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateDef {
    #[allow(dead_code)]
    pub id: &'static str,
    pub flag_id: u8,
    pub col: usize,
    pub row_top: usize,
    pub row_bottom: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreakableWallDef {
    #[allow(dead_code)]
    pub id: &'static str,
    pub flag_id: u8,
    pub col: usize,
    pub row_top: usize,
    pub row_bottom: usize,
    pub max_hp: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    CeramicUrn,
    MossCrystal,
    RosaryReliquary,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DestructiblePropDef {
    #[allow(dead_code)]
    pub id: &'static str,
    pub flag_id: u8,
    pub kind: PropKind,
    pub x: f32,
    pub floor_y: f32,
    pub drop_count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoreTabletDef {
    pub id: &'static str,
    pub x: f32,
    pub floor_y: f32,
    pub title: &'static str,
    pub lines: [&'static str; 3],
}

impl LoreTabletDef {
    pub fn interact_rect(&self) -> Aabb {
        Aabb::new(self.x - 36.0, self.floor_y - 54.0, 72.0, 54.0)
    }
}

#[derive(Debug, Clone)]
pub struct RoomDef {
    pub id: &'static str,
    pub area_name: &'static str,
    pub biome_grade_id: usize,
    pub map_pos: (i32, i32),
    pub map_color: [f32; 3],
    pub grid: TileGrid,
    pub spawns: Vec<SpawnPoint>,
    pub gates: Vec<TransitionGate>,
    pub benches: Vec<BenchDef>,
    pub levers: Vec<LeverDef>,
    pub shortcut_gates: Vec<GateDef>,
    pub breakable_walls: Vec<BreakableWallDef>,
    pub props: Vec<DestructiblePropDef>,
    pub lore_tablets: Vec<LoreTabletDef>,
    pub safe_points: Vec<(f32, f32)>,
    pub enemy_spawns: Vec<EnemySpawnDef>,
}

impl RoomDef {
    pub fn spawn_point(&self, id: &str) -> SpawnPoint {
        self.spawns
            .iter()
            .copied()
            .find(|s| s.id == id)
            .unwrap_or_else(|| self.spawns[0])
    }

    pub fn bench_by_id(&self, id: &str) -> Option<BenchDef> {
        self.benches.iter().copied().find(|b| b.id == id)
    }
}

pub struct WorldGraph {
    rooms: Vec<RoomDef>,
}

impl WorldGraph {
    pub fn rooms(&self) -> &[RoomDef] {
        &self.rooms
    }

    pub fn room_index(&self, id: &str) -> Option<usize> {
        self.rooms.iter().position(|r| r.id == id)
    }

    pub fn room(&self, idx: usize) -> &RoomDef {
        &self.rooms[idx]
    }

    pub fn new_vertical_slice() -> Self {
        Self {
            rooms: vec![
                build_mossgrotto_depths(),
                build_sunlit_crossing(),
                build_bonebottom_outskirts(),
                build_bonebottom_sanctum(),
            ],
        }
    }
}

fn new_room_tiles(open_left: bool, open_right: bool) -> Vec<TileKind> {
    let mut tiles = vec![TileKind::Empty; ROOM_COLS * ROOM_ROWS];
    for c in 0..ROOM_COLS {
        tiles[c] = TileKind::Solid; // ceiling row 0
        for r in FLOOR_ROW..ROOM_ROWS {
            tiles[r * ROOM_COLS + c] = TileKind::Solid;
        }
    }
    for r in 0..ROOM_ROWS {
        tiles[r * ROOM_COLS] = TileKind::Solid;
        tiles[r * ROOM_COLS + (ROOM_COLS - 1)] = TileKind::Solid;
    }
    // Carve open 4-tile-tall exit corridors (rows 14..=17) cleanly above floor row 18
    if open_left {
        for r in 14..=17 {
            tiles[r * ROOM_COLS] = TileKind::Empty;
        }
    }
    if open_right {
        for r in 14..=17 {
            tiles[r * ROOM_COLS + (ROOM_COLS - 1)] = TileKind::Empty;
        }
    }
    tiles
}

fn fill_rect(tiles: &mut [TileKind], c0: usize, c1: usize, r0: usize, r1: usize, kind: TileKind) {
    for r in r0..=r1 {
        for c in c0..=c1 {
            if r < ROOM_ROWS && c < ROOM_COLS {
                tiles[r * ROOM_COLS + c] = kind;
            }
        }
    }
}

fn left_gate(target_room: &'static str, target_spawn: &'static str) -> TransitionGate {
    TransitionGate {
        edge: GateEdge::Left,
        trigger: Aabb::new(0.0, 14.0 * TILE_SIZE, 56.0, 4.0 * TILE_SIZE),
        target_room,
        target_spawn,
        walk_dir: -1,
    }
}

fn right_gate(target_room: &'static str, target_spawn: &'static str) -> TransitionGate {
    TransitionGate {
        edge: GateEdge::Right,
        trigger: Aabb::new(
            (ROOM_COLS - 1) as f32 * TILE_SIZE - 16.0,
            14.0 * TILE_SIZE,
            56.0,
            4.0 * TILE_SIZE,
        ),
        target_room,
        target_spawn,
        walk_dir: 1,
    }
}

fn spawn_from_left() -> SpawnPoint {
    SpawnPoint {
        id: "from_left",
        x: 84.0,
        y: PLAYER_STAND_Y,
        facing: 1,
        walk_in_dir: 1,
    }
}

fn spawn_from_right() -> SpawnPoint {
    SpawnPoint {
        id: "from_right",
        x: (ROOM_COLS - 1) as f32 * TILE_SIZE - 108.0,
        y: PLAYER_STAND_Y,
        facing: -1,
        walk_in_dir: -1,
    }
}

/// Room 1: MOSSGROTTO — lush emerald cavern brook with beetles, Bell-Lantern & open right exit.
fn build_mossgrotto_depths() -> RoomDef {
    let mut t = new_room_tiles(false, true);
    // Shallow reflective brook with stepping island
    fill_rect(&mut t, 13, 20, 18, 19, TileKind::Water);
    fill_rect(&mut t, 16, 17, 18, 18, TileKind::Solid);
    // Ledges & OneWay platforms (upper-left secret alcove behind breakable wall at col 5)
    fill_rect(&mut t, 1, 9, 12, 12, TileKind::Solid);
    fill_rect(&mut t, 1, 5, 8, 8, TileKind::Solid);
    fill_rect(&mut t, 10, 13, 12, 12, TileKind::OneWay);
    fill_rect(&mut t, 9, 11, 15, 15, TileKind::Solid);
    fill_rect(&mut t, 15, 19, 14, 14, TileKind::OneWay);
    fill_rect(&mut t, 24, 30, 13, 13, TileKind::Solid);

    let enemy_spawns = vec![
        EnemySpawnDef { id: 1, kind: EnemyKind::MossStalker, x: 255.0, y: 12.0 * TILE_SIZE - 28.0 },
        EnemySpawnDef { id: 2, kind: EnemyKind::MossStalker, x: 920.0, y: FLOOR_Y - 28.0 },
        EnemySpawnDef { id: 3, kind: EnemyKind::PogoOrb, x: 680.0, y: 390.0 },
        EnemySpawnDef { id: 4, kind: EnemyKind::SporeWasp, x: 720.0, y: 500.0 },
        EnemySpawnDef { id: 5, kind: EnemyKind::MossboundHusk, x: 1160.0, y: FLOOR_Y - 56.0 },
    ];

    RoomDef {
        id: "mossgrotto_depths",
        area_name: "MOSSGROTTO",
        biome_grade_id: 0,
        map_pos: (0, 0),
        map_color: [0.22, 0.58, 0.44],
        grid: TileGrid::new(ROOM_COLS, ROOM_ROWS, TILE_SIZE, t),
        spawns: vec![
            SpawnPoint {
                id: "default",
                x: 180.0,
                y: PLAYER_STAND_Y,
                facing: 1,
                walk_in_dir: 0,
            },
            spawn_from_right(),
        ],
        gates: vec![right_gate("sunlit_crossing", "from_left")],
        benches: vec![BenchDef {
            id: "mossgrotto_shrine",
            x: 140.0,
            floor_y: FLOOR_Y,
            seat_facing: 1,
        }],
        levers: vec![LeverDef {
            id: "r1_shortcut_lever",
            flag_id: FLAG_LEVER_MOSSGROTTO_SHORTCUT,
            gate_flag_id: FLAG_GATE_MOSSGROTTO_SHORTCUT,
            x: 1016.0,
            floor_y: FLOOR_Y,
        }],
        shortcut_gates: vec![GateDef {
            id: "r1_shortcut_gate",
            flag_id: FLAG_GATE_MOSSGROTTO_SHORTCUT,
            col: 24,
            row_top: 14,
            row_bottom: 17,
        }],
        breakable_walls: vec![BreakableWallDef {
            id: "r1_secret_wall",
            flag_id: FLAG_WALL_MOSSGROTTO_SECRET,
            col: 5,
            row_top: 9,
            row_bottom: 11,
            max_hp: 3,
        }],
        props: vec![
            DestructiblePropDef {
                id: "r1_urn",
                flag_id: FLAG_PROP_R1_URN,
                kind: PropKind::CeramicUrn,
                x: 268.0,
                floor_y: FLOOR_Y,
                drop_count: 3,
            },
            DestructiblePropDef {
                id: "r1_crystal",
                flag_id: FLAG_PROP_R1_CRYSTAL,
                kind: PropKind::MossCrystal,
                x: 324.0,
                floor_y: FLOOR_Y,
                drop_count: 3,
            },
            DestructiblePropDef {
                id: "r1_secret_reliquary",
                flag_id: FLAG_PROP_R1_RELIQUARY,
                kind: PropKind::RosaryReliquary,
                x: 92.0,
                floor_y: 12.0 * TILE_SIZE,
                drop_count: 5,
            },
        ],
        lore_tablets: vec![
            LoreTabletDef {
                id: "r1_sanctuary_tablet",
                x: 392.0,
                floor_y: FLOOR_Y,
                title: "THE SILKEN SANCTUARY",
                lines: [
                    "Pilgrims who tread beneath the mossy vault",
                    "may bind their shattered threads beside the lamp,",
                    "for only silk remembers where the needle rests.",
                ],
            },
            LoreTabletDef {
                id: "r1_secret_tablet",
                x: 152.0,
                floor_y: 12.0 * TILE_SIZE,
                title: "ELEGY OF THE GROTTO",
                lines: [
                    "Before the iron gate fell silent in the dark,",
                    "we sealed our crimson beads behind cracked stone,",
                    "awaiting one whose blade still cuts the moss.",
                ],
            },
        ],
        safe_points: vec![(200.0, FLOOR_Y), (1040.0, FLOOR_Y)],
        enemy_spawns,
    }
}

/// Room 2: SUNLIT CROSSING — warm bronze-gold wide basin with stepping islands & twin Bell-Lanterns.
fn build_sunlit_crossing() -> RoomDef {
    let mut t = new_room_tiles(true, true);
    // Wide sunlit crossing pool with two mossy stepping islands
    fill_rect(&mut t, 10, 26, 18, 20, TileKind::Water);
    fill_rect(&mut t, 13, 15, 18, 18, TileKind::Solid);
    fill_rect(&mut t, 21, 23, 18, 18, TileKind::Solid);
    // Overhead sunlit OneWay bridges
    fill_rect(&mut t, 11, 16, 14, 14, TileKind::OneWay);
    fill_rect(&mut t, 20, 25, 14, 14, TileKind::OneWay);
    fill_rect(&mut t, 5, 8, 13, 13, TileKind::Solid);
    fill_rect(&mut t, 29, 36, 13, 13, TileKind::Solid);
    fill_rect(&mut t, 32, 36, 9, 9, TileKind::Solid);

    let enemy_spawns = vec![
        EnemySpawnDef { id: 10, kind: EnemyKind::MossStalker, x: 300.0, y: FLOOR_Y - 28.0 },
        EnemySpawnDef { id: 11, kind: EnemyKind::MossboundHusk, x: 1160.0, y: FLOOR_Y - 56.0 },
        EnemySpawnDef { id: 12, kind: EnemyKind::PogoOrb, x: 560.0, y: 390.0 },
        EnemySpawnDef { id: 13, kind: EnemyKind::PogoOrb, x: 940.0, y: 380.0 },
        EnemySpawnDef { id: 14, kind: EnemyKind::SporeWasp, x: 620.0, y: 460.0 },
        EnemySpawnDef { id: 15, kind: EnemyKind::SporeWasp, x: 920.0, y: 440.0 },
    ];

    RoomDef {
        id: "sunlit_crossing",
        area_name: "SUNLIT CROSSING",
        biome_grade_id: 3,
        map_pos: (1, 0),
        map_color: [0.76, 0.62, 0.28],
        grid: TileGrid::new(ROOM_COLS, ROOM_ROWS, TILE_SIZE, t),
        spawns: vec![spawn_from_left(), spawn_from_right()],
        gates: vec![
            left_gate("mossgrotto_depths", "from_right"),
            right_gate("bonebottom_outskirts", "from_left"),
        ],
        benches: Vec::new(),
        levers: Vec::new(),
        shortcut_gates: Vec::new(),
        breakable_walls: vec![BreakableWallDef {
            id: "r2_secret_wall",
            flag_id: FLAG_WALL_SUNLIT_CACHE,
            col: 32,
            row_top: 10,
            row_bottom: 12,
            max_hp: 3,
        }],
        props: vec![
            DestructiblePropDef {
                id: "r2_crystal",
                flag_id: FLAG_PROP_R2_CRYSTAL,
                kind: PropKind::MossCrystal,
                x: 360.0,
                floor_y: FLOOR_Y,
                drop_count: 3,
            },
            DestructiblePropDef {
                id: "r2_urn",
                flag_id: FLAG_PROP_R2_URN,
                kind: PropKind::CeramicUrn,
                x: 1090.0,
                floor_y: FLOOR_Y,
                drop_count: 3,
            },
            DestructiblePropDef {
                id: "r2_reliquary",
                flag_id: FLAG_PROP_R2_RELIQUARY,
                kind: PropKind::RosaryReliquary,
                x: 1380.0,
                floor_y: 13.0 * TILE_SIZE,
                drop_count: 5,
            },
        ],
        lore_tablets: vec![LoreTabletDef {
            id: "r2_crossing_tablet",
            x: 245.0,
            floor_y: FLOOR_Y,
            title: "SUNLIT CROSSING",
            lines: [
                "Gold light spills across the twin reflecting pools,",
                "where lanterns still swing on threads spun high.",
                "Beyond lies Bonebottom, quiet with old shells.",
            ],
        }],
        safe_points: vec![(220.0, FLOOR_Y), (1260.0, FLOOR_Y)],
        enemy_spawns,
    }
}

/// Room 3: BONEBOTTOM OUTSKIRTS — indigo bone chasm with crimson thorns & Bell-Lantern pogos.
fn build_bonebottom_outskirts() -> RoomDef {
    let mut t = new_room_tiles(true, true);
    // Crimson thorn pits with solid stone beneath
    fill_rect(&mut t, 14, 17, 18, 18, TileKind::Spike);
    fill_rect(&mut t, 22, 25, 18, 18, TileKind::Spike);
    // Central raised bone terrace
    fill_rect(&mut t, 18, 21, 17, 18, TileKind::Solid);
    // Overhead OneWay catwalks & side ledges
    fill_rect(&mut t, 12, 16, 13, 13, TileKind::OneWay);
    fill_rect(&mut t, 20, 26, 13, 13, TileKind::OneWay);
    fill_rect(&mut t, 6, 10, 14, 14, TileKind::Solid);
    fill_rect(&mut t, 28, 32, 14, 14, TileKind::Solid);

    let enemy_spawns = vec![
        EnemySpawnDef { id: 20, kind: EnemyKind::MossStalker, x: 340.0, y: FLOOR_Y - 28.0 },
        EnemySpawnDef { id: 21, kind: EnemyKind::PogoOrb, x: 630.0, y: 505.0 },
        EnemySpawnDef { id: 22, kind: EnemyKind::PogoOrb, x: 950.0, y: 505.0 },
        EnemySpawnDef { id: 23, kind: EnemyKind::SporeWasp, x: 560.0, y: 460.0 },
        EnemySpawnDef { id: 24, kind: EnemyKind::SporeWasp, x: 1140.0, y: 465.0 },
        EnemySpawnDef { id: 25, kind: EnemyKind::MossboundHusk, x: 760.0, y: 17.0 * TILE_SIZE - 56.0 },
    ];

    RoomDef {
        id: "bonebottom_outskirts",
        area_name: "BONEBOTTOM OUTSKIRTS",
        biome_grade_id: 4,
        map_pos: (2, 0),
        map_color: [0.42, 0.38, 0.68],
        grid: TileGrid::new(ROOM_COLS, ROOM_ROWS, TILE_SIZE, t),
        spawns: vec![spawn_from_left(), spawn_from_right()],
        gates: vec![
            left_gate("sunlit_crossing", "from_right"),
            right_gate("bonebottom_sanctum", "from_left"),
        ],
        benches: vec![BenchDef {
            id: "bonebottom_shrine",
            x: 190.0,
            floor_y: FLOOR_Y,
            seat_facing: 1,
        }],
        levers: Vec::new(),
        shortcut_gates: Vec::new(),
        breakable_walls: Vec::new(),
        props: vec![
            DestructiblePropDef {
                id: "r3_urn",
                flag_id: FLAG_PROP_R3_URN,
                kind: PropKind::CeramicUrn,
                x: 325.0,
                floor_y: FLOOR_Y,
                drop_count: 3,
            },
            DestructiblePropDef {
                id: "r3_reliquary",
                flag_id: FLAG_PROP_R3_RELIQUARY,
                kind: PropKind::RosaryReliquary,
                x: 1245.0,
                floor_y: FLOOR_Y,
                drop_count: 4,
            },
        ],
        lore_tablets: vec![LoreTabletDef {
            id: "r3_chasm_tablet",
            x: 270.0,
            floor_y: FLOOR_Y,
            title: "THE BONE CHASM",
            lines: [
                "Crimson thorns guard the forgotten terraces.",
                "Strike downward with steady needle and spirit",
                "to dance across the lantern light unharmed.",
            ],
        }],
        safe_points: vec![(220.0, FLOOR_Y), (780.0, 17.0 * TILE_SIZE), (1280.0, FLOOR_Y)],
        enemy_spawns,
    }
}

/// Room 4: Same Area ("BONEBOTTOM OUTSKIRTS") to verify Area Title Card does NOT re-fire inside same Area.
fn build_bonebottom_sanctum() -> RoomDef {
    let mut t = new_room_tiles(true, false);
    fill_rect(&mut t, 12, 26, 18, 19, TileKind::Water);
    // Central raised sanctuary shrine dais
    fill_rect(&mut t, 17, 21, 16, 18, TileKind::Solid);
    fill_rect(&mut t, 8, 12, 13, 13, TileKind::OneWay);
    fill_rect(&mut t, 25, 30, 13, 13, TileKind::OneWay);

    let enemy_spawns = vec![
        EnemySpawnDef { id: 30, kind: EnemyKind::PogoOrb, x: 600.0, y: 390.0 },
        EnemySpawnDef { id: 31, kind: EnemyKind::PogoOrb, x: 960.0, y: 390.0 },
        EnemySpawnDef { id: 32, kind: EnemyKind::MossboundHusk, x: 760.0, y: 16.0 * TILE_SIZE - 56.0 },
        EnemySpawnDef { id: 33, kind: EnemyKind::SporeWasp, x: 1080.0, y: 470.0 },
        EnemySpawnDef { id: 34, kind: EnemyKind::MossStalker, x: 1200.0, y: FLOOR_Y - 28.0 },
    ];

    RoomDef {
        id: "bonebottom_sanctum",
        area_name: "BONEBOTTOM OUTSKIRTS",
        biome_grade_id: 4,
        map_pos: (3, 0),
        map_color: [0.42, 0.38, 0.68],
        grid: TileGrid::new(ROOM_COLS, ROOM_ROWS, TILE_SIZE, t),
        spawns: vec![spawn_from_left()],
        gates: vec![left_gate("bonebottom_outskirts", "from_right")],
        benches: Vec::new(),
        levers: Vec::new(),
        shortcut_gates: Vec::new(),
        breakable_walls: Vec::new(),
        props: Vec::new(),
        lore_tablets: Vec::new(),
        safe_points: vec![(220.0, FLOOR_Y), (760.0, 16.0 * TILE_SIZE)],
        enemy_spawns,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_graph_rooms_connect_bidirectionally_with_valid_spawns() {
        let wg = WorldGraph::new_vertical_slice();
        assert_eq!(wg.rooms().len(), 4);

        for r in wg.rooms() {
            assert!(!r.gates.is_empty(), "room {} has no gates", r.id);
            for g in &r.gates {
                let target_idx = wg
                    .room_index(g.target_room)
                    .unwrap_or_else(|| panic!("missing target room {}", g.target_room));
                let target = wg.room(target_idx);
                assert!(
                    target.spawns.iter().any(|s| s.id == g.target_spawn),
                    "target room {} missing spawn {}",
                    g.target_room,
                    g.target_spawn
                );
                // Must have a reciprocal gate pointing back
                assert!(
                    target.gates.iter().any(|bg| bg.target_room == r.id),
                    "room {} -> {} missing return gate",
                    r.id,
                    target.id
                );
            }
        }
        // Room 2 & Room 3 share the same area_name
        assert_eq!(wg.room(2).area_name, wg.room(3).area_name);
        assert_ne!(wg.room(0).area_name, wg.room(1).area_name);
    }
}
