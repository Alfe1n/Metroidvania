use macroquad::prelude::*;

pub const LOGICAL_W: f32 = 1280.0;
pub const LOGICAL_H: f32 = 720.0;

pub struct GameCamera {
    pub pos: Vec2, // center in world coordinates
    pub look_ahead_x: f32,
    pub trauma: f32,
    pub shake_dir: Vec2,
    pub zoom_scale: f32,
    pub target_zoom: f32,
    shake_time: f32,
}

impl GameCamera {
    pub fn new(start_x: f32, start_y: f32) -> Self {
        Self {
            pos: vec2(start_x, start_y),
            look_ahead_x: 0.0,
            trauma: 0.0,
            shake_dir: Vec2::ZERO,
            zoom_scale: 1.0,
            target_zoom: 1.0,
            shake_time: 0.0,
        }
    }

    pub fn snap_to(&mut self, target_x: f32, target_y: f32, world_w: f32, world_h: f32) {
        self.pos.x = target_x;
        self.pos.y = target_y;
        self.clamp_to_bounds(world_w, world_h);
    }

    pub fn add_shake(&mut self, amount: f32, dir: Vec2) {
        self.trauma = (self.trauma + amount).clamp(0.0, 1.0);
        if dir.length_squared() > 0.001 {
            self.shake_dir = dir.normalize();
        } else {
            self.shake_dir = Vec2::ZERO;
        }
    }

    pub fn update_follow(
        &mut self,
        dt: f32,
        target_x: f32,
        target_y: f32,
        facing: i8,
        world_w: f32,
        world_h: f32,
    ) {
        let desired_look = facing as f32 * 75.0;
        self.look_ahead_x += (desired_look - self.look_ahead_x) * (4.5 * dt).min(1.0);

        let desired_x = target_x + self.look_ahead_x;
        let desired_y = target_y - 36.0;

        let smooth_x = 1.0 - (-8.5 * dt).exp();
        let smooth_y = 1.0 - (-7.0 * dt).exp();
        self.pos.x += (desired_x - self.pos.x) * smooth_x;
        self.pos.y += (desired_y - self.pos.y) * smooth_y;
        self.zoom_scale += (self.target_zoom - self.zoom_scale) * (1.0 - (-10.0 * dt).exp());

        self.clamp_to_bounds(world_w, world_h);
    }

    /// Shake continues decaying even during hitstop so impacts feel crisp.
    pub fn update_shake(&mut self, dt: f32) {
        self.shake_time += dt * 58.0;
        self.trauma = (self.trauma - dt * 2.8).max(0.0);
    }

    fn clamp_to_bounds(&mut self, world_w: f32, world_h: f32) {
        let z = self.zoom_scale.max(0.5);
        let half_w = (LOGICAL_W * 0.5) / z;
        let half_h = (LOGICAL_H * 0.5) / z;
        if world_w > half_w * 2.0 {
            self.pos.x = self.pos.x.clamp(half_w, world_w - half_w);
        } else {
            self.pos.x = world_w * 0.5;
        }
        if world_h > half_h * 2.0 {
            self.pos.y = self.pos.y.clamp(half_h, world_h - half_h);
        } else {
            self.pos.y = world_h * 0.5;
        }
    }

    pub fn shake_offset(&self) -> Vec2 {
        if self.trauma <= 0.001 {
            return Vec2::ZERO;
        }
        let mag = self.trauma * self.trauma * 14.0;
        let ox = (self.shake_time * 1.7).sin() * 0.75 + (self.shake_time * 3.1).cos() * 0.25;
        let oy = (self.shake_time * 2.3).cos() * 0.75 + (self.shake_time * 4.3).sin() * 0.25;
        let directional = self.shake_dir * mag * 0.6 * (self.shake_time * 2.0).sin().abs();
        vec2(ox * mag, oy * mag) + directional
    }

    /// Returns `(rt_cam, screen_cam, screen_viewport, cam_rect)` sharing the exact same shaken target.
    pub fn frame_cameras(
        &self,
        rt: RenderTarget,
    ) -> (Camera2D, Camera2D, (i32, i32, i32, i32), [f32; 4]) {
        let sw = screen_width().max(1.0);
        let sh = screen_height().max(1.0);
        let target_aspect = LOGICAL_W / LOGICAL_H;
        let screen_aspect = sw / sh;

        let (vw, vh) = if screen_aspect > target_aspect {
            (sh * target_aspect, sh)
        } else {
            (sw, sw / target_aspect)
        };
        let vx = ((sw - vw) * 0.5).round() as i32;
        let vy = ((sh - vh) * 0.5).round() as i32;
        let viewport = (vx, vy, vw.round() as i32, vh.round() as i32);

        let z = self.zoom_scale.clamp(0.5, 4.0);
        let view_w = LOGICAL_W / z;
        let view_h = LOGICAL_H / z;
        let target = self.pos + self.shake_offset();
        let cam_rect = [
            target.x - view_w * 0.5,
            target.y - view_h * 0.5,
            view_w,
            view_h,
        ];

        let rt_cam = Camera2D {
            target,
            zoom: vec2(2.0 / view_w, 2.0 / view_h),
            offset: vec2(0.0, 0.0),
            rotation: 0.0,
            render_target: Some(rt),
            viewport: None,
        };
        let screen_cam = Camera2D {
            target,
            zoom: vec2(2.0 / view_w, 2.0 / view_h),
            offset: vec2(0.0, 0.0),
            rotation: 0.0,
            render_target: None,
            viewport: Some(viewport),
        };
        (rt_cam, screen_cam, viewport, cam_rect)
    }
}
