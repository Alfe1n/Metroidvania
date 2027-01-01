use macroquad::miniquad::{
    Bindings, BlendFactor, BlendState, BufferLayout, BufferSource, BufferType, BufferUsage,
    Equation, MipmapFilterMode, PassAction, Pipeline, PipelineParams, RenderPass, ShaderMeta,
    ShaderSource, TextureId, UniformBlockLayout, UniformDesc, UniformType, UniformsSource,
    VertexAttribute, VertexFormat,
};
use macroquad::prelude::*;

use crate::physics::collision::{TileGrid, TileKind};

pub const VOL_W: u32 = 320;
pub const VOL_H: u32 = 180;
const OCC_SUB: usize = 2; // 2x2 sub-texels per tile -> 224x60 for 112x30 cavern

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct QuadVertex {
    pos: [f32; 2],
}

#[repr(C)]
struct RaymarchUniforms {
    u_cam_rect: [f32; 4],
    u_world: [f32; 4],
    u_lpos0: [f32; 4],
    u_lpos1: [f32; 4],
    u_lpos2: [f32; 4],
    u_lpos3: [f32; 4],
    u_lpos4: [f32; 4],
    u_lcol0: [f32; 4],
    u_lcol1: [f32; 4],
    u_lcol2: [f32; 4],
    u_lcol3: [f32; 4],
    u_lcol4: [f32; 4],
}

#[repr(C)]
struct ParamsUniforms {
    u_params: [f32; 4],
}

const QUAD_VERTS: [QuadVertex; 4] = [
    QuadVertex { pos: [-1.0, -1.0] },
    QuadVertex { pos: [1.0, -1.0] },
    QuadVertex { pos: [1.0, 1.0] },
    QuadVertex { pos: [-1.0, 1.0] },
];

const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

// FBO-to-FBO passes keep raw bottom-left OpenGL orientation (v=0 at row 0 = world top).
const FBO_VERT: &str = r#"#version 100
attribute vec2 a_pos;
varying vec2 v_uv;

void main() {
    v_uv = a_pos * 0.5 + 0.5;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

// Offscreen RenderTarget stores world top at v=0.0, so composite to default screen flips V.
const COMPOSITE_VERT: &str = r#"#version 100
attribute vec2 a_pos;
varying vec2 v_uv;

void main() {
    v_uv = vec2(a_pos.x * 0.5 + 0.5, 0.5 - a_pos.y * 0.5);
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const RAYMARCH_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_occ;
uniform vec4 u_cam_rect; // [cam_left, cam_top, cam_w, cam_h]
uniform vec4 u_world;    // [world_w, world_h, time_sec, intensity]
uniform vec4 u_lpos0;
uniform vec4 u_lpos1;
uniform vec4 u_lpos2;
uniform vec4 u_lpos3;
uniform vec4 u_lpos4;
uniform vec4 u_lcol0;
uniform vec4 u_lcol1;
uniform vec4 u_lcol2;
uniform vec4 u_lcol3;
uniform vec4 u_lcol4;

varying vec2 v_uv;

vec3 eval_point_vol(
    vec2 wp,
    vec4 lpos,
    vec4 lcol,
    vec2 inv_w,
    float jitter,
    float mist
) {
    if (lcol.w <= 0.01) {
        return vec3(0.0);
    }
    vec2 to_light = lpos.xy - wp;
    float dist = length(to_light);
    float rad = lpos.w * 1.15;
    if (dist >= rad) {
        return vec3(0.0);
    }

    float trans = 1.0;
    for (int i = 0; i < 8; i++) {
        float t = (float(i) + jitter) / 8.0;
        vec2 sp = wp + to_light * t;
        float occ = texture2D(u_occ, clamp(sp * inv_w, 0.0, 1.0)).r;
        trans *= (1.0 - occ * 0.68);
    }

    float att = pow(1.0 - dist / rad, 1.85);
    att *= smoothstep(4.0, 28.0, dist) * 0.55 + 0.45;
    return lcol.rgb * (lcol.w * 0.085) * att * trans * mist;
}

void main() {
    vec2 world_pos = u_cam_rect.xy + v_uv * u_cam_rect.zw;
    vec2 inv_w = 1.0 / u_world.xy;
    float t = u_world.z;

    float self_occ = texture2D(u_occ, clamp(world_pos * inv_w, 0.0, 1.0)).r;

    // Interleaved Gradient Noise jitter eliminates banding before Gaussian smooth
    float jitter = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));

    // Animated drifting cavern mist density
    float m1 = sin(world_pos.x * 0.011 + t * 0.35 + world_pos.y * 0.006 - t * 0.22);
    float m2 = cos(world_pos.x * 0.024 - t * 0.50 - world_pos.y * 0.015 + t * 0.18);
    float mist = 0.88 + 0.20 * m1 + 0.14 * m2;
    mist = clamp(mist, 0.55, 1.25);

    // Part A: Directional Cavern Skylight God-Rays (14 steps toward upper-left fissures)
    vec2 ray_up = normalize(vec2(-0.34, -1.0));
    float ceil_x = world_pos.x - max(world_pos.y - 40.0, 0.0) * 0.34;
    float f1 = sin(ceil_x * 0.0085 + 0.4) * 0.65 + sin(ceil_x * 0.0195 - 0.8) * 0.35;
    float f2 = sin(ceil_x * 0.036 + 1.7);
    float aperture = smoothstep(0.08, 0.78, f1) * (0.72 + 0.28 * smoothstep(-0.2, 0.8, f2));

    float y_fade = smoothstep(1160.0, 120.0, world_pos.y) * smoothstep(20.0, 140.0, world_pos.y);
    vec3 sky_vol = vec3(0.0);
    if (aperture > 0.01 && y_fade > 0.01 && self_occ < 0.92) {
        float sky_trans = 1.0;
        float step_len = 33.0;
        for (int i = 0; i < 14; i++) {
            vec2 sp = world_pos + ray_up * ((float(i) + jitter) * step_len);
            if (sp.y < 38.0 || sky_trans < 0.03) {
                break;
            }
            float occ = texture2D(u_occ, clamp(sp * inv_w, 0.0, 1.0)).r;
            sky_trans *= (1.0 - occ * 0.64);
        }
        sky_vol = vec3(0.46, 0.82, 0.70) * aperture * sky_trans * y_fade * mist * 0.34;
    }

    // Part B: Occluded Volumetric Point-Light Scattering (Hero softer + 4 nearest Bell-Lanterns)
    vec3 point_vol = vec3(0.0);
    if (self_occ < 0.92) {
        point_vol += eval_point_vol(world_pos, u_lpos0, u_lcol0, inv_w, jitter, mist) * 0.55;
        point_vol += eval_point_vol(world_pos, u_lpos1, u_lcol1, inv_w, jitter, mist);
        point_vol += eval_point_vol(world_pos, u_lpos2, u_lcol2, inv_w, jitter, mist);
        point_vol += eval_point_vol(world_pos, u_lpos3, u_lcol3, inv_w, jitter, mist);
        point_vol += eval_point_vol(world_pos, u_lpos4, u_lcol4, inv_w, jitter, mist);
    }

    // Keep solid carved stone crisp while cavern air & ledges catch rich volumetric haze
    float air_mask = mix(1.0, 0.14, smoothstep(0.35, 0.85, self_occ));
    gl_FragColor = vec4((sky_vol + point_vol) * air_mask, 1.0);
}
"#;

const BLUR_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_tex;
uniform vec4 u_params; // [dir_x / vol_w, dir_y / vol_h, stride, 0.0]

varying vec2 v_uv;

void main() {
    vec2 step_uv = u_params.xy * u_params.z;
    vec3 sum = texture2D(u_tex, v_uv).rgb * 0.227027;
    sum += texture2D(u_tex, v_uv + step_uv * 1.0).rgb * 0.1945946;
    sum += texture2D(u_tex, v_uv - step_uv * 1.0).rgb * 0.1945946;
    sum += texture2D(u_tex, v_uv + step_uv * 2.0).rgb * 0.1216216;
    sum += texture2D(u_tex, v_uv - step_uv * 2.0).rgb * 0.1216216;
    sum += texture2D(u_tex, v_uv + step_uv * 3.0).rgb * 0.054054;
    sum += texture2D(u_tex, v_uv - step_uv * 3.0).rgb * 0.054054;
    sum += texture2D(u_tex, v_uv + step_uv * 4.0).rgb * 0.016216;
    sum += texture2D(u_tex, v_uv - step_uv * 4.0).rgb * 0.016216;
    gl_FragColor = vec4(sum, 1.0);
}
"#;

const COMPOSITE_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_tex;
uniform vec4 u_params; // [intensity, 0.0, 0.0, 0.0]

varying vec2 v_uv;

void main() {
    vec3 col = texture2D(u_tex, v_uv).rgb * u_params.x;
    gl_FragColor = vec4(col, 1.0);
}
"#;

/// Builds a 2x2 sub-texel-per-tile RGBA8 occlusion map for volumetric raymarching.
/// Row 0 (outer ceiling border) is left open so overhead skylight god-rays enter the cavern.
pub fn generate_occlusion_map(grid: &TileGrid) -> (u16, u16, Vec<u8>) {
    let occ_w = grid.cols * OCC_SUB;
    let occ_h = grid.rows * OCC_SUB;
    let mut bytes = vec![0u8; occ_w * occ_h * 4];

    for r in 0..grid.rows {
        for c in 0..grid.cols {
            let kind = grid.tiles[r * grid.cols + c];
            for sy in 0..OCC_SUB {
                let occ = if r == 0 {
                    0u8
                } else {
                    match kind {
                        TileKind::Solid => 255u8,
                        TileKind::OneWay => {
                            if sy == 0 {
                                96u8
                            } else {
                                0u8
                            }
                        }
                        TileKind::Empty | TileKind::Water | TileKind::Spike => 0u8,
                    }
                };
                for sx in 0..OCC_SUB {
                    let px = c * OCC_SUB + sx;
                    let py = r * OCC_SUB + sy;
                    let idx = (py * occ_w + px) * 4;
                    bytes[idx] = occ;
                    bytes[idx + 1] = occ;
                    bytes[idx + 2] = occ;
                    bytes[idx + 3] = 255;
                }
            }
        }
    }

    (occ_w as u16, occ_h as u16, bytes)
}

pub struct VolumetricRenderer {
    _rt_a: RenderTarget,
    _rt_b: RenderTarget,
    pass_a: RenderPass,
    pass_b: RenderPass,
    _occ_tex: TextureId,
    raymarch_pipeline: Pipeline,
    blur_pipeline: Pipeline,
    composite_pipeline: Pipeline,
    fbo_composite_pipeline: Pipeline,
    raymarch_bindings: Bindings,
    blur_a_to_b_bindings: Bindings,
    blur_b_to_a_bindings: Bindings,
    composite_bindings: Bindings,
    world_w: f32,
    world_h: f32,
}

impl VolumetricRenderer {
    pub fn new(grid: &TileGrid) -> Self {
        let rt_a = render_target(VOL_W, VOL_H);
        let rt_b = render_target(VOL_W, VOL_H);
        rt_a.texture.set_filter(FilterMode::Linear);
        rt_b.texture.set_filter(FilterMode::Linear);

        let pass_a = rt_a.render_pass.raw_miniquad_id();
        let pass_b = rt_b.render_pass.raw_miniquad_id();
        let tex_a = rt_a.texture.raw_miniquad_id();
        let tex_b = rt_b.texture.raw_miniquad_id();

        let (occ_w, occ_h, occ_bytes) = generate_occlusion_map(grid);

        let gl = unsafe { get_internal_gl() };
        let ctx = &mut *gl.quad_context;

        let occ_tex = ctx.new_texture_from_rgba8(occ_w, occ_h, &occ_bytes);
        ctx.texture_set_filter(occ_tex, FilterMode::Linear, MipmapFilterMode::None);

        let vb = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&QUAD_VERTS),
        );
        let ib = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&QUAD_INDICES),
        );

        let raymarch_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: FBO_VERT,
                    fragment: RAYMARCH_FRAG,
                },
                ShaderMeta {
                    images: vec!["u_occ".to_string()],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("u_cam_rect", UniformType::Float4),
                            UniformDesc::new("u_world", UniformType::Float4),
                            UniformDesc::new("u_lpos0", UniformType::Float4),
                            UniformDesc::new("u_lpos1", UniformType::Float4),
                            UniformDesc::new("u_lpos2", UniformType::Float4),
                            UniformDesc::new("u_lpos3", UniformType::Float4),
                            UniformDesc::new("u_lpos4", UniformType::Float4),
                            UniformDesc::new("u_lcol0", UniformType::Float4),
                            UniformDesc::new("u_lcol1", UniformType::Float4),
                            UniformDesc::new("u_lcol2", UniformType::Float4),
                            UniformDesc::new("u_lcol3", UniformType::Float4),
                            UniformDesc::new("u_lcol4", UniformType::Float4),
                        ],
                    },
                },
            )
            .expect("volumetric raymarch shader failed to compile");

        let make_tex_meta = || ShaderMeta {
            images: vec!["u_tex".to_string()],
            uniforms: UniformBlockLayout {
                uniforms: vec![UniformDesc::new("u_params", UniformType::Float4)],
            },
        };

        let blur_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: FBO_VERT,
                    fragment: BLUR_FRAG,
                },
                make_tex_meta(),
            )
            .expect("volumetric blur shader failed to compile");

        let composite_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: COMPOSITE_VERT,
                    fragment: COMPOSITE_FRAG,
                },
                make_tex_meta(),
            )
            .expect("volumetric composite shader failed to compile");

        let fbo_composite_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: FBO_VERT,
                    fragment: COMPOSITE_FRAG,
                },
                make_tex_meta(),
            )
            .expect("volumetric fbo composite shader failed to compile");

        let attrs = [VertexAttribute::with_buffer("a_pos", VertexFormat::Float2, 0)];
        let layouts = [BufferLayout::default()];

        let raymarch_pipeline = ctx.new_pipeline(
            &layouts,
            &attrs,
            raymarch_shader,
            PipelineParams::default(),
        );
        let blur_pipeline = ctx.new_pipeline(
            &layouts,
            &attrs,
            blur_shader,
            PipelineParams::default(),
        );
        let additive_params = PipelineParams {
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::One,
                BlendFactor::One,
            )),
            ..Default::default()
        };
        let composite_pipeline = ctx.new_pipeline(
            &layouts,
            &attrs,
            composite_shader,
            additive_params,
        );
        let fbo_composite_pipeline = ctx.new_pipeline(
            &layouts,
            &attrs,
            fbo_composite_shader,
            additive_params,
        );

        let raymarch_bindings = Bindings {
            vertex_buffers: vec![vb],
            index_buffer: ib,
            images: vec![occ_tex],
        };
        let blur_a_to_b_bindings = Bindings {
            vertex_buffers: vec![vb],
            index_buffer: ib,
            images: vec![tex_a],
        };
        let blur_b_to_a_bindings = Bindings {
            vertex_buffers: vec![vb],
            index_buffer: ib,
            images: vec![tex_b],
        };
        let composite_bindings = Bindings {
            vertex_buffers: vec![vb],
            index_buffer: ib,
            images: vec![tex_a],
        };

        Self {
            _rt_a: rt_a,
            _rt_b: rt_b,
            pass_a,
            pass_b,
            _occ_tex: occ_tex,
            raymarch_pipeline,
            blur_pipeline,
            composite_pipeline,
            fbo_composite_pipeline,
            raymarch_bindings,
            blur_a_to_b_bindings,
            blur_b_to_a_bindings,
            composite_bindings,
            world_w: grid.world_width(),
            world_h: grid.world_height(),
        }
    }

    /// Leak-free room swap: explicitly deletes old occlusion texture before uploading new room's map.
    pub fn rebuild(&mut self, grid: &TileGrid) {
        let (occ_w, occ_h, occ_bytes) = generate_occlusion_map(grid);
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.delete_texture(self._occ_tex);
        let occ_tex = ctx.new_texture_from_rgba8(occ_w, occ_h, &occ_bytes);
        ctx.texture_set_filter(occ_tex, FilterMode::Linear, MipmapFilterMode::None);
        self._occ_tex = occ_tex;
        self.raymarch_bindings.images[0] = occ_tex;
        self.world_w = grid.world_width();
        self.world_h = grid.world_height();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &self,
        render_pass: Option<RenderPass>,
        viewport: (i32, i32, i32, i32),
        cam_rect: [f32; 4],
        time_sec: f32,
        intensity: f32,
        light_pos: &[[f32; 4]; 5],
        light_col: &[[f32; 4]; 5],
    ) {
        if intensity <= 0.001 {
            return;
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;

        let vw = VOL_W as i32;
        let vh = VOL_H as i32;
        let inv_vw = 1.0 / VOL_W as f32;
        let inv_vh = 1.0 / VOL_H as f32;

        // CPU cull offscreen lights whose volumetric radius does not intersect cam_rect
        let mut culled_col = *light_col;
        let cam_l = cam_rect[0];
        let cam_t = cam_rect[1];
        let cam_r = cam_l + cam_rect[2];
        let cam_b = cam_t + cam_rect[3];
        for i in 0..5 {
            let lx = light_pos[i][0];
            let ly = light_pos[i][1];
            let rad = light_pos[i][3] * 1.15;
            if lx + rad < cam_l || lx - rad > cam_r || ly + rad < cam_t || ly - rad > cam_b {
                culled_col[i][3] = 0.0;
            }
        }

        // 1. Raymarch tile-occluded skylight & point-light scattering -> rt_a (320x180)
        ctx.begin_pass(Some(self.pass_a), PassAction::Nothing);
        ctx.apply_viewport(0, 0, vw, vh);
        ctx.apply_pipeline(&self.raymarch_pipeline);
        ctx.apply_bindings(&self.raymarch_bindings);
        ctx.apply_uniforms(UniformsSource::table(&RaymarchUniforms {
            u_cam_rect: cam_rect,
            u_world: [self.world_w, self.world_h, time_sec, intensity],
            u_lpos0: light_pos[0],
            u_lpos1: light_pos[1],
            u_lpos2: light_pos[2],
            u_lpos3: light_pos[3],
            u_lpos4: light_pos[4],
            u_lcol0: culled_col[0],
            u_lcol1: culled_col[1],
            u_lcol2: culled_col[2],
            u_lcol3: culled_col[3],
            u_lcol4: culled_col[4],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();

        // 2. Separable Gaussian blur H (stride 1.15): rt_a -> rt_b
        ctx.begin_pass(Some(self.pass_b), PassAction::Nothing);
        ctx.apply_viewport(0, 0, vw, vh);
        ctx.apply_pipeline(&self.blur_pipeline);
        ctx.apply_bindings(&self.blur_a_to_b_bindings);
        ctx.apply_uniforms(UniformsSource::table(&ParamsUniforms {
            u_params: [inv_vw, 0.0, 1.15, 0.0],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();

        // 3. Separable Gaussian blur V (stride 1.15): rt_b -> rt_a
        ctx.begin_pass(Some(self.pass_a), PassAction::Nothing);
        ctx.apply_viewport(0, 0, vw, vh);
        ctx.apply_pipeline(&self.blur_pipeline);
        ctx.apply_bindings(&self.blur_b_to_a_bindings);
        ctx.apply_uniforms(UniformsSource::table(&ParamsUniforms {
            u_params: [0.0, inv_vh, 1.15, 0.0],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();

        // 4. Additive screen-space composite onto target pass
        ctx.begin_pass(render_pass, PassAction::Nothing);
        ctx.apply_viewport(viewport.0, viewport.1, viewport.2, viewport.3);
        let comp_pipe = if render_pass.is_some() {
            &self.fbo_composite_pipeline
        } else {
            &self.composite_pipeline
        };
        ctx.apply_pipeline(comp_pipe);
        ctx.apply_bindings(&self.composite_bindings);
        ctx.apply_uniforms(UniformsSource::table(&ParamsUniforms {
            u_params: [intensity, 0.0, 0.0, 0.0],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::ldtk::LoadedLevel;

    #[test]
    fn occlusion_map_leaves_top_skylight_open_and_marks_interior_solids() {
        let lvl = LoadedLevel::load_gym();
        let (w, h, bytes) = generate_occlusion_map(&lvl.grid);
        assert_eq!(w as usize, lvl.grid.cols * OCC_SUB);
        assert_eq!(h as usize, lvl.grid.rows * OCC_SUB);
        assert_eq!(bytes.len(), w as usize * h as usize * 4);

        // Row 0 (outer ceiling border) must be open so skylight rays enter the cavern
        for x in 0..w as usize {
            assert_eq!(bytes[x * 4], 0, "top skylight sub-row must stay open");
            assert_eq!(bytes[(w as usize + x) * 4], 0, "row 0 lower sub-row must stay open");
        }

        // At least one interior solid tile (r >= 1) must be fully opaque (255)
        let mut found_solid = false;
        for r in 1..lvl.grid.rows {
            for c in 0..lvl.grid.cols {
                if lvl.grid.tiles[r * lvl.grid.cols + c] == TileKind::Solid {
                    for sy in 0..OCC_SUB {
                        for sx in 0..OCC_SUB {
                            let idx = ((r * OCC_SUB + sy) * w as usize + (c * OCC_SUB + sx)) * 4;
                            assert_eq!(bytes[idx], 255);
                            assert_eq!(bytes[idx + 3], 255);
                        }
                    }
                    found_solid = true;
                }
            }
        }
        assert!(found_solid, "expected interior solid occluder tiles");
    }

    #[test]
    fn occlusion_map_marks_one_way_platforms_partially_transmissive() {
        let lvl = LoadedLevel::load_gym();
        let (w, _h, bytes) = generate_occlusion_map(&lvl.grid);

        let mut found_one_way = false;
        for r in 1..lvl.grid.rows {
            for c in 0..lvl.grid.cols {
                if lvl.grid.tiles[r * lvl.grid.cols + c] == TileKind::OneWay {
                    let top_idx = ((r * OCC_SUB) * w as usize + (c * OCC_SUB)) * 4;
                    let bot_idx = ((r * OCC_SUB + 1) * w as usize + (c * OCC_SUB)) * 4;
                    assert_eq!(bytes[top_idx], 96, "one-way top sub-row should cast soft shadow");
                    assert_eq!(bytes[bot_idx], 0, "one-way bottom sub-row should remain open");
                    found_one_way = true;
                }
            }
        }
        assert!(found_one_way, "expected one-way platform tiles in gym.ldtk");
    }
}
