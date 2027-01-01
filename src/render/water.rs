use macroquad::miniquad::{
    Bindings, BlendFactor, BlendState, BlendValue, BufferLayout, BufferSource, BufferType,
    BufferUsage, Equation, MipmapFilterMode, PassAction, Pipeline, PipelineParams, RenderPass,
    ShaderMeta, ShaderSource, TextureId, TextureWrap, UniformBlockLayout, UniformDesc,
    UniformType, UniformsSource, VertexAttribute, VertexFormat, VertexStep,
};
use macroquad::prelude::*;

use crate::physics::collision::{TileGrid, TileKind};

pub const WAVE_COLS: usize = 224; // 4480px / 224 = 20px per spring column
pub const MAX_WAVE_PX: f32 = 22.0;

/// 1D spring-column shallow-water simulation stepped strictly at 120Hz.
/// Encodes into a 224x1 biased RGBA8 texture (R: 128 = flat, <128 trough, >128 crest; G: energy/foam).
#[derive(Debug, Clone)]
pub struct WaterWaveSim {
    pub height: [f32; WAVE_COLS],
    pub vel: [f32; WAVE_COLS],
    pub active: [bool; WAVE_COLS],
    pub world_w: f32,
}

impl WaterWaveSim {
    pub fn new(grid: &TileGrid) -> Self {
        let world_w = grid.world_width().max(1.0);
        let mut active = [false; WAVE_COLS];
        for (i, slot) in active.iter_mut().enumerate() {
            let wx = (i as f32 + 0.5) * (world_w / WAVE_COLS as f32);
            let tc = (wx / grid.tile_size).floor().clamp(0.0, grid.cols as f32 - 1.0) as isize;
            for r in 0..grid.rows {
                if grid.tiles[r * grid.cols + tc as usize] == TileKind::Water
                    && grid.get(tc, r as isize - 1) == TileKind::Empty
                {
                    *slot = true;
                    break;
                }
            }
        }
        Self {
            height: [0.0; WAVE_COLS],
            vel: [0.0; WAVE_COLS],
            active,
            world_w,
        }
    }

    #[allow(dead_code)]
    pub fn reset(&mut self) {
        self.height = [0.0; WAVE_COLS];
        self.vel = [0.0; WAVE_COLS];
    }

    pub fn splash(&mut self, world_x: f32, impulse: f32, radius_cols: usize) {
        if !world_x.is_finite() || !impulse.is_finite() {
            return;
        }
        let col_f = (world_x / self.world_w) * WAVE_COLS as f32;
        let center = col_f.floor() as isize;
        let rad = radius_cols.max(1) as isize;
        let clamped_imp = impulse.clamp(-360.0, 360.0);
        for d in -rad..=rad {
            let idx = center + d;
            if idx < 0 || idx >= WAVE_COLS as isize {
                continue;
            }
            let u = idx as usize;
            if !self.active[u] {
                continue;
            }
            let w = 1.0 - (d.abs() as f32 / (rad as f32 + 0.5));
            let bell = w * w;
            self.vel[u] = (self.vel[u] + clamped_imp * bell).clamp(-420.0, 420.0);
        }
    }

    pub fn step_fixed(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let h = dt.clamp(0.0, 0.012);
        let k = 145.0f32;
        let damp = 3.4f32;

        for i in 0..WAVE_COLS {
            if !self.active[i] {
                self.height[i] = 0.0;
                self.vel[i] = 0.0;
                continue;
            }
            if !self.height[i].is_finite() || !self.vel[i].is_finite() {
                self.height[i] = 0.0;
                self.vel[i] = 0.0;
            }
            let accel = -k * self.height[i] - damp * self.vel[i];
            self.vel[i] = (self.vel[i] + accel * h).clamp(-420.0, 420.0);
            self.height[i] = (self.height[i] + self.vel[i] * h).clamp(-MAX_WAVE_PX, MAX_WAVE_PX);
        }

        // 2 neighbor wave propagation passes (waves bounce naturally off pool stone walls)
        let spread = 0.22f32;
        let mut left_d = [0.0f32; WAVE_COLS];
        let mut right_d = [0.0f32; WAVE_COLS];
        for _ in 0..2 {
            for i in 0..WAVE_COLS {
                left_d[i] = 0.0;
                right_d[i] = 0.0;
                if !self.active[i] {
                    continue;
                }
                if i > 0 && self.active[i - 1] {
                    left_d[i] = spread * (self.height[i] - self.height[i - 1]);
                    self.vel[i - 1] = (self.vel[i - 1] + left_d[i] * 60.0 * h).clamp(-420.0, 420.0);
                }
                if i + 1 < WAVE_COLS && self.active[i + 1] {
                    right_d[i] = spread * (self.height[i] - self.height[i + 1]);
                    self.vel[i + 1] = (self.vel[i + 1] + right_d[i] * 60.0 * h).clamp(-420.0, 420.0);
                }
            }
            for i in 0..WAVE_COLS {
                if !self.active[i] {
                    continue;
                }
                if i > 0 && self.active[i - 1] {
                    self.height[i - 1] = (self.height[i - 1] + left_d[i]).clamp(-MAX_WAVE_PX, MAX_WAVE_PX);
                }
                if i + 1 < WAVE_COLS && self.active[i + 1] {
                    self.height[i + 1] = (self.height[i + 1] + right_d[i]).clamp(-MAX_WAVE_PX, MAX_WAVE_PX);
                }
            }
        }
    }

    /// Guardrail 2: Bias-encoded RGBA8 (`R: 128 = flat`, `<128` trough, `>128` crest; `G: foam/energy`).
    pub fn encode_rgba8(&self, out: &mut [u8; WAVE_COLS * 4]) {
        for i in 0..WAVE_COLS {
            let h = self.height[i];
            let norm = (h / MAX_WAVE_PX).clamp(-1.0, 1.0);
            let r = (norm * 127.0 + 128.0).round().clamp(0.0, 255.0) as u8;
            let h_l = if i > 0 { self.height[i - 1] } else { h };
            let h_r = if i + 1 < WAVE_COLS { self.height[i + 1] } else { h };
            let energy = ((h.abs() * 0.65 + (h_r - h_l).abs() * 0.9) / 14.0).clamp(0.0, 1.0);
            let g = (energy * 255.0).round().clamp(0.0, 255.0) as u8;
            let off = i * 4;
            out[off] = r;
            out[off + 1] = g;
            out[off + 2] = 128;
            out[off + 3] = 255;
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct WaterVertex {
    local: [f32; 2], // [0,0]..[1,1]
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct WaterInstance {
    /// `[world_x, world_y, w, h]`
    pub rect: [f32; 4],
    /// `[is_surface, phase, depth_rows, surface_world_y]`
    pub flags: [f32; 4],
}

#[repr(C)]
struct WaterUniforms {
    u_mvp: [f32; 16],
    u_params: [f32; 4],   // [time_sec, refl_strength, 0, 0]
    u_player: [f32; 4],   // [player_x, player_y, in_water, abs_vx]
    u_cam_rect: [f32; 4], // [cam_left, cam_top, cam_w, cam_h]
}

const WATER_VERTS: [WaterVertex; 4] = [
    WaterVertex { local: [0.0, 0.0] },
    WaterVertex { local: [1.0, 0.0] },
    WaterVertex { local: [1.0, 1.0] },
    WaterVertex { local: [0.0, 1.0] },
];

const WATER_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

const WATER_VERT: &str = r#"#version 100
attribute vec2 a_local;
attribute vec4 i_rect;
attribute vec4 i_flags;

uniform mat4 u_mvp;

varying vec2 v_local;
varying vec2 v_world;
varying float v_surface;
varying float v_phase;
varying float v_flags_depth;
varying float v_surface_y;

void main() {
    vec2 world = i_rect.xy + a_local * i_rect.zw;
    v_local = a_local;
    v_world = world;
    v_surface = i_flags.x;
    v_phase = i_flags.y;
    v_flags_depth = i_flags.z;
    v_surface_y = i_flags.w;
    gl_Position = u_mvp * vec4(world, 0.0, 1.0);
}
"#;

const WATER_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_scene;
uniform sampler2D u_wave;
uniform vec4 u_params;   // [time_sec, refl_strength, world_w, 0]
uniform vec4 u_player;   // [player_x, player_y, in_water, abs_vx]
uniform vec4 u_cam_rect; // [cam_left, cam_top, cam_w, cam_h]

varying vec2 v_local;
varying vec2 v_world;
varying float v_surface;
varying float v_phase;
varying float v_flags_depth;
varying float v_surface_y;

void main() {
    float t = u_params.x;

    // 1D spring-column wave displacement (bias-encoded: 128/255 = flat)
    vec2 w_uv = vec2(clamp(v_world.x / max(u_params.z, 1.0), 0.0, 1.0), 0.5);
    vec4 w_samp = texture2D(u_wave, w_uv);
    float sim_h = (w_samp.r - (128.0 / 255.0)) * 2.0 * 22.0;
    float sim_energy = w_samp.g;

    // Multi-frequency organic surface wave + live spring-column wave
    float wave = sin(v_world.x * 0.055 + t * 3.0) * 2.2
               + cos(v_world.x * 0.130 - t * 2.2) * 1.1
               - sim_h;

    // Subtle player wake ripple near surface
    float px_dist = abs(v_world.x - u_player.x);
    float py_dist = abs(v_world.y - u_player.y);
    float wake = 0.0;
    if (px_dist < 85.0 && py_dist < 90.0 && u_player.z > 0.5) {
        float w_env = (1.0 - px_dist / 85.0) * (0.45 + 0.55 * min(u_player.w / 240.0, 1.0));
        wave += sin(px_dist * 0.32 - t * 11.0) * 2.8 * w_env;
        wake = w_env;
    }

    float surf_y = 6.0 + wave; // surface meniscus offset inside top tile (y in px: 0..40)
    float local_px_y = v_local.y * 40.0;

    if (v_surface > 0.5 && local_px_y < surf_y) {
        discard;
    }

    // Animated caustic light ribbons
    float c1 = sin(v_world.x * 0.095 + v_world.y * 0.045 + t * 2.1);
    float c2 = cos(v_world.x * 0.072 - v_world.y * 0.088 - t * 1.6);
    float caustic = pow(max(c1 * c2, 0.0), 2.2);

    // Depth color gradient (continuous depth from surface across all stacked rows — zero horizontal seams!)
    float row_depth = v_flags_depth + v_local.y;
    float depth_t = clamp(row_depth / 4.5, 0.0, 1.0);
    vec3 shallow_col = vec3(0.14, 0.60, 0.58);
    vec3 deep_col = vec3(0.03, 0.16, 0.21);
    vec3 col = mix(shallow_col, deep_col, depth_t);
    col += vec3(0.32, 0.85, 0.80) * caustic * (0.40 - depth_t * 0.22 + wake * 0.25);

    float alpha = mix(0.46, 0.78, depth_t);

    // Real-time GPU Planar Reflection mirrored across this pool's water surface plane
    if (u_params.y > 0.01) {
        float dy = max(v_world.y - v_surface_y, 0.0);
        float refl_y = v_surface_y - dy;

        // Animated horizontal & subtle vertical ripple distortion scaling gently with depth, wake, & live waves
        float r_amp = (1.6 + min(dy * 0.045, 5.5)) + wake * 6.5 + sim_energy * 5.2;
        float ripple_x = (sin(v_world.y * 0.16 + t * 4.2 + v_world.x * 0.02)
                        + cos(v_world.y * 0.29 - t * 3.1)) * r_amp;
        float ripple_y = cos(v_world.x * 0.08 + t * 2.8) * (1.2 + wake * 2.5);

        vec2 refl_uv = vec2(
            (v_world.x + ripple_x - u_cam_rect.x) / u_cam_rect.z,
            (refl_y + ripple_y - u_cam_rect.y) / u_cam_rect.w
        );

        // Smooth edge fade to prevent clamping streaks near viewport edges
        float edge_x = smoothstep(0.0, 0.05, refl_uv.x) * smoothstep(1.0, 0.95, refl_uv.x);
        float edge_y = smoothstep(0.0, 0.08, refl_uv.y) * smoothstep(1.0, 0.92, refl_uv.y);
        float edge_fade = edge_x * edge_y;

        vec3 refl_col = texture2D(u_scene, clamp(refl_uv, vec2(0.002), vec2(0.998))).rgb;
        vec3 refl_tinted = refl_col * vec3(0.84, 0.98, 0.97) * 1.18;

        // Fresnel + exponential depth attenuation so shallow water is mirror-like & deep water stays moody
        float fresnel = (0.36 + 0.56 * exp(-dy * 0.011)) * edge_fade * u_params.y;
        col = mix(col, refl_tinted, clamp(fresnel * 0.85, 0.0, 0.82));
        alpha = max(alpha, 0.52 + fresnel * 0.36);
    }

    // Luminous pearlescent foam meniscus along wave crest (boosted by dynamic wave energy)
    if (v_surface > 0.5) {
        float dist_from_crest = local_px_y - surf_y;
        float foam_band = 4.5 + sim_energy * 4.0;
        if (dist_from_crest < foam_band) {
            float foam = 1.0 - dist_from_crest / foam_band;
            col = mix(col, vec3(0.86, 0.99, 0.97), min(foam * (0.92 + sim_energy * 0.35), 1.0));
            alpha = max(alpha, 0.58 + foam * 0.40);
        } else if (dist_from_crest < 11.0 + sim_energy * 4.0) {
            float shimmer = (1.0 - (dist_from_crest - foam_band) / 6.5) * (0.35 + sim_energy * 0.25);
            col += vec3(0.35, 0.82, 0.80) * max(shimmer, 0.0);
        }
    }

    gl_FragColor = vec4(col, alpha);
}
"#;

pub fn generate_water_instances(grid: &TileGrid) -> Vec<WaterInstance> {
    let mut out = Vec::new();
    let ts = grid.tile_size;
    for r in 0..grid.rows {
        for c in 0..grid.cols {
            if grid.tiles[r * grid.cols + c] != TileKind::Water {
                continue;
            }
            // Only draw waving foam meniscus when tile above is open air (not under a solid stone block!)
            let is_surface = if grid.get(c as isize, r as isize - 1) == TileKind::Empty {
                1.0
            } else {
                0.0
            };
            // Measure continuous depth in tiles below top water row of this column segment
            let mut depth_rows = 0.0f32;
            let mut top_r = r as isize;
            while top_r > 0 && grid.get(c as isize, top_r - 1) == TileKind::Water {
                depth_rows += 1.0;
                top_r -= 1;
            }
            let surface_world_y = top_r as f32 * ts + 6.0;
            out.push(WaterInstance {
                rect: [c as f32 * ts, r as f32 * ts, ts, ts],
                flags: [is_surface, c as f32 * 0.73, depth_rows, surface_world_y],
            });
        }
    }
    out
}

pub struct WaterRenderer {
    pipeline: Pipeline,
    bindings: Bindings,
    wave_tex: TextureId,
    pub water_count: usize,
}

impl WaterRenderer {
    pub fn new(grid: &TileGrid, scene_tex: TextureId) -> Self {
        let instances = generate_water_instances(grid);
        let water_count = instances.len();

        let gl = unsafe { get_internal_gl() };
        let ctx = &mut *gl.quad_context;

        let mut init_wave = [128u8; WAVE_COLS * 4];
        for i in 0..WAVE_COLS {
            init_wave[i * 4 + 1] = 0; // G = zero energy at rest
            init_wave[i * 4 + 3] = 255;
        }
        let wave_tex = ctx.new_texture_from_rgba8(WAVE_COLS as u16, 1, &init_wave);
        ctx.texture_set_filter(wave_tex, FilterMode::Linear, MipmapFilterMode::None);
        ctx.texture_set_wrap(wave_tex, TextureWrap::Clamp, TextureWrap::Clamp);

        let vb = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&WATER_VERTS),
        );
        let ib = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&WATER_INDICES),
        );
        let inst_b = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&instances),
        );

        let bindings = Bindings {
            vertex_buffers: vec![vb, inst_b],
            index_buffer: ib,
            images: vec![scene_tex, wave_tex],
        };

        let shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: WATER_VERT,
                    fragment: WATER_FRAG,
                },
                ShaderMeta {
                    images: vec!["u_scene".to_string(), "u_wave".to_string()],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("u_mvp", UniformType::Mat4),
                            UniformDesc::new("u_params", UniformType::Float4),
                            UniformDesc::new("u_player", UniformType::Float4),
                            UniformDesc::new("u_cam_rect", UniformType::Float4),
                        ],
                    },
                },
            )
            .expect("water shader failed to compile");

        let pipeline = ctx.new_pipeline(
            &[
                BufferLayout::default(),
                BufferLayout {
                    step_func: VertexStep::PerInstance,
                    ..Default::default()
                },
            ],
            &[
                VertexAttribute::with_buffer("a_local", VertexFormat::Float2, 0),
                VertexAttribute::with_buffer("i_rect", VertexFormat::Float4, 1),
                VertexAttribute::with_buffer("i_flags", VertexFormat::Float4, 1),
            ],
            shader,
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..Default::default()
            },
        );

        Self {
            pipeline,
            bindings,
            wave_tex,
            water_count,
        }
    }

    /// Leak-free room swap: deletes old water instance VBO before uploading new room's water tiles.
    pub fn rebuild(&mut self, grid: &TileGrid) {
        let mut instances = generate_water_instances(grid);
        let water_count = instances.len();
        if instances.is_empty() {
            instances.push(WaterInstance {
                rect: [0.0; 4],
                flags: [0.0; 4],
            });
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.delete_buffer(self.bindings.vertex_buffers[1]);
        self.bindings.vertex_buffers[1] = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&instances),
        );
        self.water_count = water_count;
    }

    pub fn upload_waves(&self, bytes: &[u8; WAVE_COLS * 4]) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.texture_update(self.wave_tex, bytes);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        render_pass: Option<RenderPass>,
        mvp: Mat4,
        viewport: (i32, i32, i32, i32),
        cam_rect: [f32; 4],
        time_sec: f32,
        refl_strength: f32,
        world_w: f32,
        player_x: f32,
        player_y: f32,
        in_water: bool,
        player_vx: f32,
    ) {
        if self.water_count == 0 {
            return;
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.begin_pass(render_pass, PassAction::Nothing);
        ctx.apply_viewport(viewport.0, viewport.1, viewport.2, viewport.3);
        ctx.apply_pipeline(&self.pipeline);
        ctx.apply_bindings(&self.bindings);
        let uniforms = WaterUniforms {
            u_mvp: mvp.to_cols_array(),
            u_params: [time_sec, refl_strength, world_w, 0.0],
            u_player: [
                player_x,
                player_y,
                if in_water { 1.0 } else { 0.0 },
                player_vx.abs(),
            ],
            u_cam_rect: cam_rect,
        };
        ctx.apply_uniforms(UniformsSource::table(&uniforms));
        ctx.draw(0, WATER_INDICES.len() as i32, self.water_count as i32);
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::ldtk::LoadedLevel;

    #[test]
    fn water_instances_contain_surface_and_deep_tiles() {
        let lvl = LoadedLevel::load_gym();
        let instances = generate_water_instances(&lvl.grid);
        let surface = instances.iter().filter(|w| w.flags[0] > 0.5).count();
        let deep = instances.iter().filter(|w| w.flags[0] <= 0.5).count();
        assert!(surface > 10, "expected surface water tiles, got {surface}");
        assert!(deep > 10, "expected deep underwater tiles, got {deep}");
    }

    #[test]
    fn water_instances_compute_consistent_surface_plane_y() {
        let lvl = LoadedLevel::load_gym();
        let instances = generate_water_instances(&lvl.grid);
        let ts = lvl.grid.tile_size;
        // Check column 25 in Weeping Chimney deep basin (water rows 22..=26)
        let mut col_tiles: Vec<&WaterInstance> = instances
            .iter()
            .filter(|w| (w.rect[0] / ts).round() as usize == 25)
            .collect();
        col_tiles.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
        assert!(col_tiles.len() >= 4);
        let expected_surf_y = col_tiles[0].rect[1] + 6.0;
        for (i, tile) in col_tiles.iter().enumerate() {
            assert!((tile.flags[3] - expected_surf_y).abs() < 0.01);
            assert!((tile.flags[2] - i as f32).abs() < 0.01);
        }
    }

    #[test]
    fn water_wave_sim_propagates_and_encodes_biased_rgba8() {
        let lvl = LoadedLevel::load_gym();
        let mut sim = WaterWaveSim::new(&lvl.grid);
        let mut buf = [0u8; WAVE_COLS * 4];

        // At rest, R must be exact neutral bias 128 and G = 0
        sim.encode_rgba8(&mut buf);
        assert_eq!(buf[0], 128);
        assert_eq!(buf[1], 0);

        // Splash inside Weeping Chimney deep basin (col 25 * 40 = x ~ 1020)
        let splash_x = 1020.0;
        let splash_col = ((splash_x / sim.world_w) * WAVE_COLS as f32).floor() as usize;
        assert!(sim.active[splash_col]);

        sim.splash(splash_x, -260.0, 2);
        for _ in 0..18 {
            sim.step_fixed(1.0 / 120.0);
        }
        sim.encode_rgba8(&mut buf);
        let r_val = buf[splash_col * 4];
        assert!(r_val != 128, "expected displaced water column at col {splash_col}, got r={r_val}");
        assert!(sim.height[splash_col + 2].abs() > 0.05, "expected neighbor wave propagation");

        // NaN / idle spike must not corrupt simulation
        sim.step_fixed(f32::NAN);
        sim.step_fixed(5.0);
        assert!(sim.height[splash_col].is_finite());
    }
}
