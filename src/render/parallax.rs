use std::f32::consts::PI;

use macroquad::miniquad::{
    Bindings, BlendFactor, BlendState, BlendValue, BufferLayout, BufferSource, BufferType,
    BufferUsage, Equation, PassAction, Pipeline, PipelineParams, RenderPass, ShaderMeta,
    ShaderSource, UniformBlockLayout, UniformDesc, UniformType, UniformsSource, VertexAttribute,
    VertexFormat,
};
use macroquad::prelude::*;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ParallaxVertex {
    pub pos: [f32; 2],
    pub color: [f32; 4],
    /// `[parallax_factor, wind_sway_amp_px]`
    /// `0.0` = sky locked to viewport, `0.18` = far cavern, `0.45` = mid pillars, `1.18` = foreground framing.
    pub parallax_sway: [f32; 2],
}

#[repr(C)]
struct ParallaxUniforms {
    u_mvp: [f32; 16],
    u_params: [f32; 4], // [cam_x, time_sec, 0.0, 0.0]
}

const PARALLAX_VERT: &str = r#"#version 100
attribute vec2 a_pos;
attribute vec4 a_color;
attribute vec2 a_psway;

uniform mat4 u_mvp;
uniform vec4 u_params; // [cam_x, time_sec, 0, 0]

varying vec4 v_color;

void main() {
    float p = a_psway.x;
    float sway_amp = a_psway.y;
    float sway = sin(u_params.y * 1.35 + a_pos.x * 0.017 + a_pos.y * 0.008) * sway_amp;
    float wx = a_pos.x + u_params.x * (1.0 - p) + sway;
    v_color = a_color;
    gl_Position = u_mvp * vec4(wx, a_pos.y, 0.0, 1.0);
}
"#;

const PARALLAX_FRAG: &str = r#"#version 100
precision mediump float;
varying vec4 v_color;
void main() {
    gl_FragColor = v_color;
}
"#;

pub struct ParallaxMesh {
    pub verts: Vec<ParallaxVertex>,
    pub indices: Vec<u16>,
}

impl ParallaxMesh {
    fn new() -> Self {
        Self {
            verts: Vec::with_capacity(2048),
            indices: Vec::with_capacity(4096),
        }
    }

    fn push_tri(&mut self, p0: Vec2, c0: [f32; 4], p1: Vec2, c1: [f32; 4], p2: Vec2, c2: [f32; 4], p: f32, sway: f32) {
        if self.verts.len() + 3 > 60000 {
            return;
        }
        let base = self.verts.len() as u16;
        self.verts.push(ParallaxVertex { pos: [p0.x, p0.y], color: c0, parallax_sway: [p, sway] });
        self.verts.push(ParallaxVertex { pos: [p1.x, p1.y], color: c1, parallax_sway: [p, sway] });
        self.verts.push(ParallaxVertex { pos: [p2.x, p2.y], color: c2, parallax_sway: [p, sway] });
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    fn push_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c_top: [f32; 4], c_bot: [f32; 4], p: f32, sway: f32) {
        let p0 = vec2(x, y);
        let p1 = vec2(x + w, y);
        let p2 = vec2(x + w, y + h);
        let p3 = vec2(x, y + h);
        self.push_tri(p0, c_top, p1, c_top, p2, c_bot, p, sway);
        self.push_tri(p0, c_top, p2, c_bot, p3, c_bot, p, sway);
    }

    fn push_ribbon(&mut self, a: Vec2, b: Vec2, half_w_a: f32, half_w_b: f32, ca: [f32; 4], cb: [f32; 4], p: f32, sway_a: f32, sway_b: f32) {
        if self.verts.len() + 4 > 60000 {
            return;
        }
        let d = (b - a).normalize_or_zero();
        let perp = vec2(-d.y, d.x);
        let base = self.verts.len() as u16;
        self.verts.push(ParallaxVertex { pos: [a.x - perp.x * half_w_a, a.y - perp.y * half_w_a], color: ca, parallax_sway: [p, sway_a] });
        self.verts.push(ParallaxVertex { pos: [a.x + perp.x * half_w_a, a.y + perp.y * half_w_a], color: ca, parallax_sway: [p, sway_a] });
        self.verts.push(ParallaxVertex { pos: [b.x + perp.x * half_w_b, b.y + perp.y * half_w_b], color: cb, parallax_sway: [p, sway_b] });
        self.verts.push(ParallaxVertex { pos: [b.x - perp.x * half_w_b, b.y - perp.y * half_w_b], color: cb, parallax_sway: [p, sway_b] });
        self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

struct BiomePalette {
    sky_top: [f32; 4],
    sky_mid: [f32; 4],
    sky_bot: [f32; 4],
    far_arch: [f32; 4],
    far_rim: [f32; 4],
    far_haze: [f32; 4],
    mid_pillar: [f32; 4],
    mid_rim: [f32; 4],
    vine: [f32; 4],
    waterfall: [f32; 4],
    fg_dark: [f32; 4],
    accent_glow: [f32; 4],
}

fn palette_for_biome(biome_id: usize) -> BiomePalette {
    match biome_id {
        // Sunlit Crossing — warm golden-emerald ancient aqueduct ruins
        3 => BiomePalette {
            sky_top: [0.055, 0.088, 0.068, 1.0],
            sky_mid: [0.115, 0.140, 0.095, 1.0],
            sky_bot: [0.145, 0.148, 0.098, 1.0],
            far_arch: [0.072, 0.088, 0.065, 0.88],
            far_rim: [0.42, 0.39, 0.24, 0.26],
            far_haze: [0.36, 0.34, 0.18, 0.14],
            mid_pillar: [0.056, 0.070, 0.054, 0.82],
            mid_rim: [0.48, 0.44, 0.28, 0.24],
            vine: [0.16, 0.30, 0.14, 0.62],
            waterfall: [0.68, 0.88, 0.72, 0.09],
            fg_dark: [0.018, 0.022, 0.018, 0.90],
            accent_glow: [1.0, 0.82, 0.42, 0.18],
        },
        // Bonebottom Outskirts & Sanctum — moody dry basalt & pale fossil arches
        4 => BiomePalette {
            sky_top: [0.032, 0.036, 0.054, 1.0],
            sky_mid: [0.060, 0.062, 0.088, 1.0],
            sky_bot: [0.078, 0.076, 0.102, 1.0],
            far_arch: [0.044, 0.046, 0.066, 0.90],
            far_rim: [0.44, 0.43, 0.50, 0.22],
            far_haze: [0.22, 0.22, 0.32, 0.16],
            mid_pillar: [0.036, 0.038, 0.052, 0.84],
            mid_rim: [0.56, 0.54, 0.48, 0.24],
            vine: [0.18, 0.17, 0.20, 0.55],
            waterfall: [0.54, 0.58, 0.74, 0.05],
            fg_dark: [0.012, 0.013, 0.019, 0.92],
            accent_glow: [0.76, 0.72, 0.94, 0.14],
        },
        // Mossgrotto — lush damp emerald twilight cavern cathedral
        _ => BiomePalette {
            sky_top: [0.026, 0.056, 0.062, 1.0],
            sky_mid: [0.054, 0.104, 0.104, 1.0],
            sky_bot: [0.072, 0.128, 0.118, 1.0],
            far_arch: [0.030, 0.058, 0.064, 0.88],
            far_rim: [0.22, 0.38, 0.34, 0.24],
            far_haze: [0.14, 0.32, 0.28, 0.15],
            mid_pillar: [0.028, 0.052, 0.054, 0.82],
            mid_rim: [0.24, 0.44, 0.34, 0.22],
            vine: [0.10, 0.24, 0.15, 0.62],
            waterfall: [0.46, 0.82, 0.84, 0.08],
            fg_dark: [0.011, 0.020, 0.022, 0.90],
            accent_glow: [0.42, 0.86, 0.76, 0.16],
        },
    }
}

pub fn build_parallax_meshes(world_w: f32, world_h: f32, biome_id: usize) -> (ParallaxMesh, ParallaxMesh) {
    let pal = palette_for_biome(biome_id);
    let mut bg = ParallaxMesh::new();
    let mut fg = ParallaxMesh::new();
    let span = world_w.max(1600.0);

    // Layer 0 (0.0x parallax): Viewport-locked vertical atmospheric sky gradient
    bg.push_rect(-800.0, -80.0, 2880.0, world_h * 0.56 + 80.0, pal.sky_top, pal.sky_mid, 0.0, 0.0);
    bg.push_rect(-800.0, world_h * 0.56, 2880.0, world_h * 0.52 + 80.0, pal.sky_mid, pal.sky_bot, 0.0, 0.0);

    // Layer 1 (0.18x parallax): Far vaulted cavern arches, viaduct bridge, stalactites, aerial perspective
    for i in -3i32..12 {
        let ax = i as f32 * 250.0;
        let pw = 54.0 + ((i.abs() * 17) % 18) as f32;
        bg.push_rect(ax, 0.0, pw, world_h, pal.far_arch, pal.far_arch, 0.18, 0.0);
        // Subtle directional rim edge on distant arch pillar
        bg.push_rect(ax + pw - 2.5, 0.0, 2.5, world_h, pal.far_rim, [pal.far_rim[0], pal.far_rim[1], pal.far_rim[2], 0.04], 0.18, 0.0);

        // Vaulted upper gothic arch / bone-rib curve connecting to next pillar
        let next_x = ax + 250.0;
        let segs = 7;
        for s in 0..segs {
            let t0 = s as f32 / segs as f32;
            let t1 = (s + 1) as f32 / segs as f32;
            let x0 = (ax + pw) + (next_x - (ax + pw)) * t0;
            let x1 = (ax + pw) + (next_x - (ax + pw)) * t1;
            let arch_dip = if biome_id == 4 { 175.0 } else { 145.0 };
            let y0 = 240.0 - (t0 * PI).sin() * arch_dip;
            let y1 = 240.0 - (t1 * PI).sin() * arch_dip;
            bg.push_ribbon(vec2(x0, y0), vec2(x1, y1), 16.0, 16.0, pal.far_arch, pal.far_arch, 0.18, 0.0, 0.0);
            bg.push_ribbon(vec2(x0, y0 + 15.0), vec2(x1, y1 + 15.0), 1.8, 1.8, pal.far_rim, pal.far_rim, 0.18, 0.0, 0.0);
        }

        // Distant hanging stalactite tooth silhouettes
        let sx = ax + pw + 74.0 + ((i.abs() * 31) % 44) as f32;
        let sh = 95.0 + ((i.abs() * 53) % 135) as f32;
        bg.push_tri(vec2(sx - 34.0, 0.0), pal.far_arch, vec2(sx + 34.0, 0.0), pal.far_arch, vec2(sx, sh), pal.far_arch, 0.18, 0.0);

        // Distant viaduct horizontal bridge span in background mist
        if i % 2 == 0 {
            let by = 520.0 + ((i.abs() * 19) % 45) as f32;
            bg.push_rect(ax, by, 250.0, 18.0, pal.far_arch, pal.far_arch, 0.18, 0.0);
            bg.push_rect(ax, by, 250.0, 2.0, pal.far_rim, pal.far_rim, 0.18, 0.0);
        }

        // Subtle distant waterfall mist streak in Mossgrotto & Sunlit Crossing
        if biome_id != 4 && i.rem_euclid(3) == 1 {
            let wx = ax + 148.0;
            bg.push_rect(wx, 0.0, 22.0, world_h, pal.waterfall, [pal.waterfall[0], pal.waterfall[1], pal.waterfall[2], 0.015], 0.18, 0.0);
            bg.push_rect(wx + 9.0, 0.0, 3.0, world_h, pal.accent_glow, [pal.accent_glow[0], pal.accent_glow[1], pal.accent_glow[2], 0.01], 0.18, 0.0);
        }
    }

    // Soft aerial perspective mist band separating far arches from mid pillars
    bg.push_rect(
        -800.0,
        world_h * 0.42,
        2880.0,
        world_h * 0.58,
        [pal.far_haze[0], pal.far_haze[1], pal.far_haze[2], 0.0],
        pal.far_haze,
        0.0,
        0.0,
    );

    // Layer 2 (0.45x parallax): Mid weathered pillars, hanging swaying vines & distant shrine glows
    for i in -2i32..14 {
        let mx = i as f32 * 210.0 + 40.0;
        let cw = 26.0 + ((i.abs() * 13) % 20) as f32;
        if i.rem_euclid(3) != 1 {
            bg.push_rect(mx, 0.0, cw, world_h, pal.mid_pillar, pal.mid_pillar, 0.45, 0.0);
            bg.push_rect(mx + 2.0, 0.0, 2.0, world_h, pal.mid_rim, [pal.mid_rim[0], pal.mid_rim[1], pal.mid_rim[2], 0.04], 0.45, 0.0);
            // Fossilized bone spine/ribs on Bonebottom mid monoliths
            if biome_id == 4 {
                for r in 0..4 {
                    let ry = 220.0 + r as f32 * 115.0;
                    bg.push_ribbon(vec2(mx - 8.0, ry), vec2(mx + cw + 8.0, ry - 10.0), 3.0, 1.5, pal.mid_rim, pal.mid_rim, 0.45, 0.0, 0.0);
                }
            }
        }

        // Hanging swaying vines / roots (GPU vertex-swayed!)
        let v_len = 130.0 + ((i.abs() * 47) % 190) as f32;
        let vx = mx + cw + 52.0;
        let mid_v = vec2(vx + 6.0, 40.0 + v_len * 0.52);
        let end_v = vec2(vx - 4.0, 40.0 + v_len);
        bg.push_ribbon(vec2(vx, 0.0), mid_v, 2.8, 2.0, pal.vine, pal.vine, 0.45, 0.0, 4.5);
        bg.push_ribbon(mid_v, end_v, 2.0, 1.1, pal.vine, pal.accent_glow, 0.45, 4.5, 9.5);
    }

    // Layer 3 (1.18x parallax): Subtle dark out-of-focus foreground framing silhouettes (bottom & top edges ONLY)
    let count = ((span / 320.0).ceil() as i32) + 4;
    for i in -1..count {
        let fx = i as f32 * 330.0 + 40.0;
        // Bottom corner rock mounds (stay in lowest 42..72px so platforms stay 100% readable)
        let peak_h = 34.0 + ((i.abs() * 29) % 34) as f32;
        fg.push_tri(
            vec2(fx - 95.0, world_h + 24.0),
            pal.fg_dark,
            vec2(fx + 95.0, world_h + 24.0),
            pal.fg_dark,
            vec2(fx + 14.0, world_h - peak_h),
            pal.fg_dark,
            1.18,
            0.0,
        );
        // Delicate foreground fern frond / gnarled root swaying subtly faster than camera
        if biome_id != 4 {
            fg.push_ribbon(
                vec2(fx + 16.0, world_h),
                vec2(fx + 44.0, world_h - 46.0 - (i.abs() % 2) as f32 * 18.0),
                6.0,
                1.0,
                pal.fg_dark,
                pal.fg_dark,
                1.18,
                0.0,
                4.5,
            );
            fg.push_ribbon(
                vec2(fx + 4.0, world_h),
                vec2(fx - 26.0, world_h - 40.0),
                5.0,
                1.0,
                pal.fg_dark,
                pal.fg_dark,
                1.18,
                0.0,
                -3.5,
            );
        }
        // Top hanging gnarled root silhouettes (stay in upper 62..98px)
        let root_len = 52.0 + ((i.abs() * 37) % 44) as f32;
        fg.push_ribbon(
            vec2(fx + 150.0, -24.0),
            vec2(fx + 156.0, root_len),
            8.0,
            1.5,
            pal.fg_dark,
            pal.fg_dark,
            1.18,
            0.0,
            6.0,
        );
    }

    (bg, fg)
}

pub struct ParallaxRenderer {
    pipeline: Pipeline,
    bg_bindings: Bindings,
    fg_bindings: Bindings,
    bg_index_count: i32,
    fg_index_count: i32,
}

impl ParallaxRenderer {
    pub fn new(world_w: f32, world_h: f32, biome_id: usize) -> Self {
        let (bg, fg) = build_parallax_meshes(world_w, world_h, biome_id);
        let gl = unsafe { get_internal_gl() };
        let ctx = &mut *gl.quad_context;

        let shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: PARALLAX_VERT,
                    fragment: PARALLAX_FRAG,
                },
                ShaderMeta {
                    images: vec![],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("u_mvp", UniformType::Mat4),
                            UniformDesc::new("u_params", UniformType::Float4),
                        ],
                    },
                },
            )
            .expect("parallax shader failed to compile");

        let pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("a_pos", VertexFormat::Float2),
                VertexAttribute::new("a_color", VertexFormat::Float4),
                VertexAttribute::new("a_psway", VertexFormat::Float2),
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

        let bg_vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&bg.verts));
        let bg_ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&bg.indices));
        let fg_vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&fg.verts));
        let fg_ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&fg.indices));

        Self {
            pipeline,
            bg_bindings: Bindings { vertex_buffers: vec![bg_vb], index_buffer: bg_ib, images: vec![] },
            fg_bindings: Bindings { vertex_buffers: vec![fg_vb], index_buffer: fg_ib, images: vec![] },
            bg_index_count: bg.indices.len() as i32,
            fg_index_count: fg.indices.len() as i32,
        }
    }

    /// Leak-free room swap: deletes all 4 old immutable buffers and uploads the new biome's parallax geometry.
    pub fn rebuild(&mut self, world_w: f32, world_h: f32, biome_id: usize) {
        let (bg, fg) = build_parallax_meshes(world_w, world_h, biome_id);
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;

        ctx.delete_buffer(self.bg_bindings.vertex_buffers[0]);
        ctx.delete_buffer(self.bg_bindings.index_buffer);
        ctx.delete_buffer(self.fg_bindings.vertex_buffers[0]);
        ctx.delete_buffer(self.fg_bindings.index_buffer);

        self.bg_bindings.vertex_buffers[0] = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&bg.verts));
        self.bg_bindings.index_buffer = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&bg.indices));
        self.fg_bindings.vertex_buffers[0] = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&fg.verts));
        self.fg_bindings.index_buffer = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&fg.indices));
        self.bg_index_count = bg.indices.len() as i32;
        self.fg_index_count = fg.indices.len() as i32;
    }

    fn draw_bindings(
        &self,
        bindings: &Bindings,
        idx_count: i32,
        render_pass: Option<RenderPass>,
        mvp: Mat4,
        viewport: (i32, i32, i32, i32),
        cam_x: f32,
        time_sec: f32,
    ) {
        if idx_count <= 0 {
            return;
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.begin_pass(render_pass, PassAction::Nothing);
        ctx.apply_viewport(viewport.0, viewport.1, viewport.2, viewport.3);
        ctx.apply_pipeline(&self.pipeline);
        ctx.apply_bindings(bindings);
        ctx.apply_uniforms(UniformsSource::table(&ParallaxUniforms {
            u_mvp: mvp.to_cols_array(),
            u_params: [cam_x, time_sec, 0.0, 0.0],
        }));
        ctx.draw(0, idx_count, 1);
        ctx.end_render_pass();
    }

    pub fn draw_backdrop(
        &self,
        render_pass: Option<RenderPass>,
        mvp: Mat4,
        viewport: (i32, i32, i32, i32),
        cam_x: f32,
        time_sec: f32,
    ) {
        self.draw_bindings(&self.bg_bindings, self.bg_index_count, render_pass, mvp, viewport, cam_x, time_sec);
    }

    pub fn draw_foreground(
        &self,
        render_pass: Option<RenderPass>,
        mvp: Mat4,
        viewport: (i32, i32, i32, i32),
        cam_x: f32,
        time_sec: f32,
    ) {
        self.draw_bindings(&self.fg_bindings, self.fg_index_count, render_pass, mvp, viewport, cam_x, time_sec);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallax_mesh_builder_generates_layered_biome_geometry() {
        for &biome in &[0usize, 3, 4] {
            let (bg, fg) = build_parallax_meshes(1520.0, 880.0, biome);
            assert!(bg.verts.len() > 100 && bg.indices.len() > 100);
            assert!(fg.verts.len() > 20 && fg.indices.len() > 20);
            let mut saw_sky = false;
            let mut saw_far = false;
            let mut saw_mid = false;
            for v in &bg.verts {
                assert!(v.pos[0].is_finite() && v.pos[1].is_finite());
                if v.parallax_sway[0] == 0.0 { saw_sky = true; }
                if (v.parallax_sway[0] - 0.18).abs() < 0.01 { saw_far = true; }
                if (v.parallax_sway[0] - 0.45).abs() < 0.01 { saw_mid = true; }
            }
            assert!(saw_sky && saw_far && saw_mid, "biome {biome} missing parallax depth layers");
            assert!(fg.verts.iter().all(|v| (v.parallax_sway[0] - 1.18).abs() < 0.01));
        }
    }
}
