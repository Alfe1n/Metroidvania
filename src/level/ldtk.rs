#![allow(dead_code)]
use serde::Deserialize;

use crate::enemy::Enemy;
use crate::physics::collision::{TileGrid, TileKind};

pub const GYM_LDTK_JSON: &str = include_str!("../../assets/levels/gym.ldtk");

#[derive(Debug, Deserialize)]
struct LdtkRoot {
    levels: Vec<LdtkLevel>,
}

#[derive(Debug, Deserialize)]
struct LdtkLevel {
    #[allow(dead_code)]
    identifier: String,
    #[serde(rename = "layerInstances")]
    layer_instances: Vec<LdtkLayer>,
}

#[derive(Debug, Deserialize)]
struct LdtkLayer {
    #[serde(rename = "__identifier")]
    identifier: String,
    #[serde(rename = "__type")]
    layer_type: String,
    #[serde(rename = "__cWid")]
    c_wid: usize,
    #[serde(rename = "__cHei")]
    c_hei: usize,
    #[serde(rename = "__gridSize")]
    grid_size: f32,
    #[serde(rename = "intGridCsv", default)]
    int_grid_csv: Vec<i32>,
    #[serde(rename = "entityInstances", default)]
    entity_instances: Vec<LdtkEntity>,
}

#[derive(Debug, Deserialize)]
struct LdtkEntity {
    #[serde(rename = "__identifier")]
    identifier: String,
    px: [f32; 2],
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct LoadedLevel {
    pub grid: TileGrid,
    pub player_spawn: (f32, f32),
    pub safe_points: Vec<(f32, f32)>,
    pub enemies: Vec<Enemy>,
}

impl LoadedLevel {
    pub fn from_ldtk_json(json_str: &str) -> Result<Self, String> {
        let root: LdtkRoot =
            serde_json::from_str(json_str).map_err(|e| format!("LDtk parse error: {e}"))?;
        let level = root
            .levels
            .first()
            .ok_or_else(|| "LDtk file contains no levels".to_string())?;

        let mut grid: Option<TileGrid> = None;
        let mut player_spawn = (120.0, 600.0);
        let mut safe_points = Vec::new();
        let mut enemies = Vec::new();
        let mut next_enemy_id = 1u32;

        for layer in &level.layer_instances {
            if layer.layer_type == "IntGrid" || layer.identifier == "Collisions" {
                let tiles: Vec<TileKind> = layer
                    .int_grid_csv
                    .iter()
                    .map(|&v| TileKind::from_int_grid(v))
                    .collect();
                if tiles.len() != layer.c_wid * layer.c_hei {
                    return Err(format!(
                        "IntGrid size mismatch: expected {}, got {}",
                        layer.c_wid * layer.c_hei,
                        tiles.len()
                    ));
                }
                grid = Some(TileGrid::new(layer.c_wid, layer.c_hei, layer.grid_size, tiles));
            } else if layer.layer_type == "Entities" || layer.identifier == "Entities" {
                for ent in &layer.entity_instances {
                    let (x, y) = (ent.px[0], ent.px[1]);
                    match ent.identifier.as_str() {
                        "PlayerSpawn" => player_spawn = (x, y),
                        "SafeRespawn" => safe_points.push((x, y)),
                        "PatrolBeetle" => {
                            enemies.push(Enemy::new_beetle(next_enemy_id, x, y));
                            next_enemy_id += 1;
                        }
                        "PogoOrb" => {
                            enemies.push(Enemy::new_pogo_orb(next_enemy_id, x, y));
                            next_enemy_id += 1;
                        }
                        "CavernWasp" => {
                            enemies.push(Enemy::new_wasp(next_enemy_id, x, y));
                            next_enemy_id += 1;
                        }
                        _ => {}
                    }
                }
            }
        }

        let grid = grid.ok_or_else(|| "LDtk level missing Collisions IntGrid layer".to_string())?;
        Ok(Self {
            grid,
            player_spawn,
            safe_points,
            enemies,
        })
    }

    pub fn load_gym() -> Self {
        Self::from_ldtk_json(GYM_LDTK_JSON).expect("embedded gym.ldtk must be valid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy::EnemyKind;

    #[test]
    fn embedded_gym_ldtk_parses_with_expected_entities() {
        let lvl = LoadedLevel::load_gym();
        assert_eq!(lvl.grid.cols, 112);
        assert_eq!(lvl.grid.rows, 30);
        assert!(lvl.safe_points.len() >= 6);
        let beetles = lvl
            .enemies
            .iter()
            .filter(|e| e.kind == EnemyKind::PatrolBeetle)
            .count();
        let wasps = lvl
            .enemies
            .iter()
            .filter(|e| e.kind == EnemyKind::CavernWasp)
            .count();
        let orbs = lvl
            .enemies
            .iter()
            .filter(|e| e.kind == EnemyKind::PogoOrb)
            .count();
        assert!(beetles >= 4, "got {beetles}");
        assert!(wasps >= 3, "got {wasps}");
        assert!(orbs >= 7, "got {orbs}");
        assert!(lvl.grid.tiles.contains(&TileKind::Spike));
        assert!(lvl.grid.tiles.contains(&TileKind::OneWay));
        assert!(lvl.grid.tiles.contains(&TileKind::Water));
    }
}
