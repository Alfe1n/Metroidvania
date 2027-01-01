use super::aabb::Aabb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileKind {
    Empty = 0,
    Solid = 1,
    Spike = 2,
    OneWay = 3,
    Water = 4,
}

impl TileKind {
    #[allow(dead_code)]
    pub fn from_int_grid(val: i32) -> Self {
        match val {
            1 => Self::Solid,
            2 => Self::Spike,
            3 => Self::OneWay,
            4 => Self::Water,
            _ => Self::Empty,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TileGrid {
    pub cols: usize,
    pub rows: usize,
    pub tile_size: f32,
    pub tiles: Vec<TileKind>,
    pub blocked_overrides: Vec<bool>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct MoveResult {
    pub collided_x: bool,
    pub collided_y: bool,
    pub hit_floor: bool,
    pub hit_ceiling: bool,
    pub hit_wall_dir: i8, // -1 left wall, +1 right wall, 0 none
    pub corner_nudged: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct LedgeTarget {
    pub target_x: f32,
    pub target_y: f32,
    pub ledge_y: f32,
    pub lip_gap: f32,
}

impl TileGrid {
    pub fn new(cols: usize, rows: usize, tile_size: f32, tiles: Vec<TileKind>) -> Self {
        assert_eq!(tiles.len(), cols * rows);
        Self {
            cols,
            rows,
            tile_size,
            tiles,
            blocked_overrides: vec![false; cols * rows],
        }
    }

    pub fn set_blocked(&mut self, col: usize, row: usize, blocked: bool) {
        if col < self.cols && row < self.rows {
            self.blocked_overrides[row * self.cols + col] = blocked;
        }
    }

    pub fn clear_blocked_overrides(&mut self) {
        self.blocked_overrides.fill(false);
    }

    pub fn is_solid_cell(&self, col: isize, row: isize) -> bool {
        if col < 0 || row < 0 || col >= self.cols as isize || row >= self.rows as isize {
            return true;
        }
        let idx = row as usize * self.cols + col as usize;
        self.tiles[idx] == TileKind::Solid || self.blocked_overrides[idx]
    }

    pub fn world_width(&self) -> f32 {
        self.cols as f32 * self.tile_size
    }

    pub fn world_height(&self) -> f32 {
        self.rows as f32 * self.tile_size
    }

    pub fn get(&self, col: isize, row: isize) -> TileKind {
        if col < 0 || row < 0 || col >= self.cols as isize || row >= self.rows as isize {
            return TileKind::Solid;
        }
        self.tiles[row as usize * self.cols + col as usize]
    }

    pub fn tile_rect(&self, col: isize, row: isize) -> Aabb {
        Aabb::new(
            col as f32 * self.tile_size,
            row as f32 * self.tile_size,
            self.tile_size,
            self.tile_size,
        )
    }

    pub fn spike_rect(&self, col: isize, row: isize) -> Aabb {
        let base = self.tile_rect(col, row);
        // Slightly inset horizontally and anchored to the bottom 70% for fair hurtbox feel.
        Aabb::new(
            base.x + base.w * 0.12,
            base.y + base.h * 0.30,
            base.w * 0.76,
            base.h * 0.70,
        )
    }

    #[allow(dead_code)]
    pub fn one_way_rect(&self, col: isize, row: isize) -> Aabb {
        let base = self.tile_rect(col, row);
        Aabb::new(base.x, base.y, base.w, base.h * 0.28)
    }

    pub fn overlaps_solid(&self, rect: &Aabb) -> bool {
        let eps = 0.001;
        let min_c = ((rect.left() + eps) / self.tile_size).floor() as isize;
        let max_c = ((rect.right() - eps) / self.tile_size).floor() as isize;
        let min_r = ((rect.top() + eps) / self.tile_size).floor() as isize;
        let max_r = ((rect.bottom() - eps) / self.tile_size).floor() as isize;

        for r in min_r..=max_r {
            for c in min_c..=max_c {
                if self.is_solid_cell(c, r) {
                    return true;
                }
            }
        }
        false
    }

    pub fn overlaps_spike(&self, rect: &Aabb) -> bool {
        let min_c = (rect.left() / self.tile_size).floor() as isize;
        let max_c = (rect.right() / self.tile_size).floor() as isize;
        let min_r = (rect.top() / self.tile_size).floor() as isize;
        let max_r = (rect.bottom() / self.tile_size).floor() as isize;

        for r in min_r..=max_r {
            for c in min_c..=max_c {
                if self.get(c, r) == TileKind::Spike && rect.overlaps(&self.spike_rect(c, r)) {
                    return true;
                }
            }
        }
        false
    }

    pub fn overlaps_water(&self, rect: &Aabb) -> bool {
        let min_c = (rect.left() / self.tile_size).floor() as isize;
        let max_c = (rect.right() / self.tile_size).floor() as isize;
        let min_r = (rect.top() / self.tile_size).floor() as isize;
        let max_r = (rect.bottom() / self.tile_size).floor() as isize;

        for r in min_r..=max_r {
            for c in min_c..=max_c {
                if self.get(c, r) == TileKind::Water {
                    let mut wrect = self.tile_rect(c, r);
                    if self.get(c, r - 1) != TileKind::Water {
                        wrect.y += 6.0;
                        wrect.h -= 6.0;
                    }
                    if rect.overlaps(&wrect) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn is_grounded(&self, rect: &Aabb) -> bool {
        let probe = Aabb::new(rect.x + 1.0, rect.bottom(), (rect.w - 2.0).max(1.0), 2.0);
        if self.overlaps_solid(&probe) {
            return true;
        }
        // Check one-way platforms right under feet
        let eps = 0.001;
        let min_c = ((probe.left() + eps) / self.tile_size).floor() as isize;
        let max_c = ((probe.right() - eps) / self.tile_size).floor() as isize;
        let row = (rect.bottom() / self.tile_size).floor() as isize;
        for c in min_c..=max_c {
            if self.get(c, row) == TileKind::OneWay {
                let top = row as f32 * self.tile_size;
                if (rect.bottom() - top).abs() <= 2.5 {
                    return true;
                }
            }
        }
        false
    }

    pub fn is_near_wall(&self, rect: &Aabb, dir: i8, margin: f32) -> bool {
        let m = margin.max(1.0);
        let probe = if dir > 0 {
            Aabb::new(rect.right(), rect.top() + 3.0, m, (rect.h - 6.0).max(1.0))
        } else {
            Aabb::new(rect.left() - m, rect.top() + 3.0, m, (rect.h - 6.0).max(1.0))
        };
        self.overlaps_solid(&probe)
    }

    pub fn is_touching_wall(&self, rect: &Aabb, dir: i8) -> bool {
        self.is_near_wall(rect, dir, 2.0)
    }

    /// Checks only upper/mid body contact so shallow ankle-grazes on platform lips do not trigger WallSlide.
    pub fn has_upper_wall_contact(&self, rect: &Aabb, dir: i8, margin: f32) -> bool {
        let m = margin.max(1.0);
        let h = (rect.h * 0.55).max(1.0);
        let probe = if dir > 0 {
            Aabb::new(rect.right(), rect.top() + 3.0, m, h)
        } else {
            Aabb::new(rect.left() - m, rect.top() + 3.0, m, h)
        };
        self.overlaps_solid(&probe)
    }

    /// Detects a valid climbable ledge top adjacent to `rect` in `wall_dir` with strict clearance checks.
    pub fn find_ledge_target(
        &self,
        rect: &Aabb,
        wall_dir: i8,
        max_lip_gap: f32,
        reach_margin: f32,
    ) -> Option<LedgeTarget> {
        if wall_dir == 0 {
            return None;
        }
        let wall_col = if wall_dir > 0 {
            ((rect.right() + reach_margin) / self.tile_size).floor() as isize
        } else {
            ((rect.left() - reach_margin) / self.tile_size).floor() as isize
        };
        // Never mantle onto outer world border columns
        if wall_col <= 0 || wall_col >= self.cols as isize - 1 {
            return None;
        }

        if wall_dir > 0 {
            let wall_x = wall_col as f32 * self.tile_size;
            if rect.right() > wall_x + 4.0 || wall_x - rect.right() > reach_margin + 1.0 {
                return None;
            }
        } else {
            let wall_x = (wall_col + 1) as f32 * self.tile_size;
            if rect.left() < wall_x - 4.0 || rect.left() - wall_x > reach_margin + 1.0 {
                return None;
            }
        }

        let min_r = ((rect.top() - 4.0) / self.tile_size).floor() as isize;
        let max_r = ((rect.bottom() + 2.0) / self.tile_size).floor() as isize;

        for r in min_r..=max_r {
            if r <= 0 || r >= self.rows as isize {
                continue;
            }
            if self.is_solid_cell(wall_col, r) == false {
                continue;
            }
            if self.is_solid_cell(wall_col, r - 1) || self.get(wall_col, r - 1) == TileKind::Spike {
                continue;
            }

            let ledge_y = r as f32 * self.tile_size;
            let lip_gap = rect.bottom() - ledge_y;
            if lip_gap <= 0.0 || lip_gap > max_lip_gap {
                continue;
            }

            let target_x = if wall_dir > 0 {
                wall_col as f32 * self.tile_size + 2.0
            } else {
                (wall_col + 1) as f32 * self.tile_size - rect.w - 2.0
            };
            let target_y = ledge_y - rect.h;

            let target_rect = Aabb::new(target_x, target_y, rect.w, rect.h);
            if self.overlaps_solid(&target_rect) || self.overlaps_spike(&target_rect) {
                continue;
            }
            let rise_rect = Aabb::new(
                rect.x,
                target_y,
                rect.w,
                (rect.bottom() - target_y).max(rect.h),
            );
            if self.overlaps_solid(&rise_rect) {
                continue;
            }
            let mid_rect = Aabb::new((rect.x + target_x) * 0.5, target_y, rect.w, rect.h);
            if self.overlaps_solid(&mid_rect) {
                continue;
            }

            return Some(LedgeTarget {
                target_x,
                target_y,
                ledge_y,
                lip_gap,
            });
        }

        None
    }

    pub fn has_solid_below_point(&self, x: f32, y: f32) -> bool {
        let c = (x / self.tile_size).floor() as isize;
        let r = (y / self.tile_size).floor() as isize;
        self.is_solid_cell(c, r) || self.get(c, r) == TileKind::OneWay
    }

    /// Axis-separated AABB sweep with sub-stepping and vertical corner correction.
    pub fn move_and_collide(
        &self,
        rect: &mut Aabb,
        dx: f32,
        dy: f32,
        corner_correction_px: f32,
        drop_through_one_way: bool,
    ) -> MoveResult {
        let mut res = MoveResult::default();
        let max_step = self.tile_size * 0.45;

        // Horizontal sub-stepped sweep
        if dx.abs() > 0.0 {
            let steps = (dx.abs() / max_step).ceil().max(1.0) as usize;
            let step_dx = dx / steps as f32;
            for _ in 0..steps {
                let prev_x = rect.x;
                rect.x += step_dx;
                if self.overlaps_solid(rect) {
                    let eps = 0.001;
                    let min_r = ((rect.top() + eps) / self.tile_size).floor() as isize;
                    let max_r = ((rect.bottom() - eps) / self.tile_size).floor() as isize;
                    if step_dx > 0.0 {
                        let col = ((rect.right() - eps) / self.tile_size).floor() as isize;
                        let mut blocked = false;
                        for r in min_r..=max_r {
                            if self.is_solid_cell(col, r) {
                                blocked = true;
                                break;
                            }
                        }
                        if blocked {
                            rect.x = col as f32 * self.tile_size - rect.w;
                            res.collided_x = true;
                            res.hit_wall_dir = 1;
                            break;
                        } else {
                            rect.x = prev_x;
                        }
                    } else {
                        let col = ((rect.left() + eps) / self.tile_size).floor() as isize;
                        let mut blocked = false;
                        for r in min_r..=max_r {
                            if self.is_solid_cell(col, r) {
                                blocked = true;
                                break;
                            }
                        }
                        if blocked {
                            rect.x = (col + 1) as f32 * self.tile_size;
                            res.collided_x = true;
                            res.hit_wall_dir = -1;
                            break;
                        } else {
                            rect.x = prev_x;
                        }
                    }
                }
            }
        }

        // Vertical sub-stepped sweep
        if dy.abs() > 0.0 {
            let steps = (dy.abs() / max_step).ceil().max(1.0) as usize;
            let step_dy = dy / steps as f32;
            for _ in 0..steps {
                let prev_bottom = rect.bottom();
                rect.y += step_dy;

                if step_dy < 0.0 {
                    // Moving upward: check ceiling + corner correction
                    if self.overlaps_solid(rect) {
                        let nudged = self.try_corner_correction(rect, corner_correction_px);
                        if nudged {
                            res.corner_nudged = true;
                        } else {
                            let eps = 0.001;
                            let row = ((rect.top() + eps) / self.tile_size).floor() as isize;
                            rect.y = (row + 1) as f32 * self.tile_size;
                            res.collided_y = true;
                            res.hit_ceiling = true;
                            break;
                        }
                    }
                } else {
                    // Moving downward: check solid tiles first
                    if self.overlaps_solid(rect) {
                        let eps = 0.001;
                        let row = ((rect.bottom() - eps) / self.tile_size).floor() as isize;
                        rect.y = row as f32 * self.tile_size - rect.h;
                        res.collided_y = true;
                        res.hit_floor = true;
                        break;
                    }

                    // One-way platform check
                    if !drop_through_one_way {
                        let eps = 0.001;
                        let min_c = ((rect.left() + eps) / self.tile_size).floor() as isize;
                        let max_c = ((rect.right() - eps) / self.tile_size).floor() as isize;
                        let row = ((rect.bottom() - eps) / self.tile_size).floor() as isize;
                        let plat_top = row as f32 * self.tile_size;
                        if prev_bottom <= plat_top + 2.0 {
                            let mut landed = false;
                            for c in min_c..=max_c {
                                if self.get(c, row) == TileKind::OneWay {
                                    landed = true;
                                    break;
                                }
                            }
                            if landed {
                                rect.y = plat_top - rect.h;
                                res.collided_y = true;
                                res.hit_floor = true;
                                break;
                            }
                        }
                    }
                }
            }
        }

        res
    }

    /// When jumping upward and clipping only the outer corner of a ceiling tile,
    /// nudge horizontally up to `max_nudge` pixels to preserve upward jump momentum.
    fn try_corner_correction(&self, rect: &mut Aabb, max_nudge: f32) -> bool {
        let max_px = max_nudge.ceil() as i32;
        if max_px <= 0 {
            return false;
        }
        for shift in 1..=max_px {
            let candidate_r = rect.translated(shift as f32, 0.0);
            if !self.overlaps_solid(&candidate_r) {
                rect.x = candidate_r.x;
                return true;
            }
            let candidate_l = rect.translated(-(shift as f32), 0.0);
            if !self.overlaps_solid(&candidate_l) {
                rect.x = candidate_l.x;
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_room(cols: usize, rows: usize) -> TileGrid {
        let mut tiles = vec![TileKind::Empty; cols * rows];
        for c in 0..cols {
            tiles[c] = TileKind::Solid;
            tiles[(rows - 1) * cols + c] = TileKind::Solid;
        }
        for r in 0..rows {
            tiles[r * cols] = TileKind::Solid;
            tiles[r * cols + (cols - 1)] = TileKind::Solid;
        }
        TileGrid::new(cols, rows, 40.0, tiles)
    }

    #[test]
    fn floor_landing_and_smooth_horizontal_slide() {
        let grid = make_room(10, 6);
        let mut rect = Aabb::new(80.0, 140.0, 24.0, 44.0);
        // Drop onto floor at y = 200
        let res = grid.move_and_collide(&mut rect, 0.0, 40.0, 10.0, false);
        assert!(res.hit_floor);
        assert!((rect.bottom() - 200.0).abs() < 0.01);
        assert!(grid.is_grounded(&rect));

        // Slide across multiple adjacent floor tiles with slight downward pressure (no seam snag)
        let res2 = grid.move_and_collide(&mut rect, 180.0, 2.0, 10.0, false);
        assert!(!res2.collided_x);
        assert!(res2.hit_floor);
        assert!((rect.x - 260.0).abs() < 0.01);
    }

    #[test]
    fn solid_wall_stop() {
        let grid = make_room(10, 6);
        let mut rect = Aabb::new(300.0, 120.0, 24.0, 44.0);
        let res = grid.move_and_collide(&mut rect, 100.0, 0.0, 10.0, false);
        assert!(res.collided_x);
        assert_eq!(res.hit_wall_dir, 1);
        // Right wall starts at col 9 -> x = 360
        assert!((rect.right() - 360.0).abs() < 0.01);
        assert!(grid.is_touching_wall(&rect, 1));
    }

    #[test]
    fn vertical_corner_correction_nudges_around_ledge() {
        let mut grid = make_room(10, 6);
        // Place a ceiling overhang block at col 3, row 2 (x: 120..160, y: 80..120)
        grid.tiles[2 * 10 + 3] = TileKind::Solid;

        // Player right edge clips into block by 6px (x: 102..126) -> should nudge left by 6px
        let mut rect = Aabb::new(102.0, 124.0, 24.0, 44.0);
        let res = grid.move_and_collide(&mut rect, 0.0, -10.0, 10.0, false);
        assert!(res.corner_nudged);
        assert!(!res.hit_ceiling);
        assert!((rect.right() - 120.0).abs() < 0.01);
        assert!((rect.top() - 114.0).abs() < 0.01);

        // Player left edge clips into block by 6px (x: 154..178) -> should nudge right by 6px
        let mut rect_r = Aabb::new(154.0, 124.0, 24.0, 44.0);
        let res_r = grid.move_and_collide(&mut rect_r, 0.0, -10.0, 10.0, false);
        assert!(res_r.corner_nudged);
        assert!(!res_r.hit_ceiling);
        assert!((rect_r.left() - 160.0).abs() < 0.01);
    }

    #[test]
    fn one_way_platform_pass_up_and_land_down() {
        let mut grid = make_room(10, 6);
        grid.tiles[3 * 10 + 4] = TileKind::OneWay; // top = 120
        let mut rect = Aabb::new(165.0, 125.0, 24.0, 44.0);
        // Moving up passes right through
        let up_res = grid.move_and_collide(&mut rect, 0.0, -60.0, 10.0, false);
        assert!(!up_res.collided_y);
        assert!(rect.top() < 120.0);

        // Moving down lands on top of platform
        let mut rect_down = Aabb::new(165.0, 70.0, 24.0, 44.0);
        let dn_res = grid.move_and_collide(&mut rect_down, 0.0, 20.0, 10.0, false);
        assert!(dn_res.hit_floor);
        assert!((rect_down.bottom() - 120.0).abs() < 0.01);
    }

    #[test]
    fn water_overlap_detects_submerged_rect() {
        let mut grid = make_room(10, 6);
        grid.tiles[4 * 10 + 3] = TileKind::Water; // x: 120..160, y: 160..200 (surface starts y = 166)
        assert!(!grid.overlaps_water(&Aabb::new(124.0, 120.0, 20.0, 40.0)));
        assert!(grid.overlaps_water(&Aabb::new(124.0, 150.0, 20.0, 40.0)));
        assert!(!grid.overlaps_solid(&Aabb::new(124.0, 168.0, 20.0, 24.0)));
    }
}
