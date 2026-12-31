use macroquad::miniquad::{
    Bindings, BlendFactor, BlendState, BlendValue, BufferLayout, BufferSource, BufferType,
    BufferUsage, Equation, PassAction, Pipeline, PipelineParams, RenderPass, ShaderMeta,
    ShaderSource, UniformBlockLayout, UniformDesc, UniformType, UniformsSource, VertexAttribute,
    VertexFormat, VertexStep,
};
use macroquad::prelude::*;

use crate::physics::collision::{TileGrid, TileKind};

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct BladeVertex {
    pub local: [f32; 2], // x in [-0.5..0.5], y in [0.0..1.0] (base -> tip)
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FoliageInstance {
    /// `[world_x, world_y, width, height]`
    pub pos_size: [f32; 4],
    /// `[base_lean, wind_phase, hue_t, dir_y]` (`dir_y`: -1 upward grass, +1 hanging tendril)
    pub style: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SporeVertex {
    pub local: [f32; 2], // [-1..1, -1..1]
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SporeInstance {
    /// `[origin_x, origin_y, radius, rise_speed]`
    pub seed: [f32; 4],
    /// `[r, g, b, phase]`
    pub color: [f32; 4],
}

#[repr(C)]
struct FoliageUniforms {
    u_mvp: [f32; 16],
    u_params: [f32; 4], // [time_sec, 0, 0, 0]
    u_player: [f32; 4], // [player_x, player_y, player_vx, dash_boost]
}

#[repr(C)]
struct SporeUniforms {
    u_mvp: [f32; 16],
    u_params: [f32; 4], // [time_sec, world_w, world_h, 0]
}

// 7-vertex curved tapered grass blade / hanging tendril (5 triangles = 15 indices)
const BLADE_VERTICES: [BladeVertex; 7] = [
    BladeVertex { local: [-0.50, 0.00] },
    BladeVertex { local: [0.50, 0.00] },
    BladeVertex { local: [-0.38, 0.36] },
    BladeVertex { local: [0.38, 0.36] },
    BladeVertex { local: [-0.21, 0.72] },
    BladeVertex { local: [0.21, 0.72] },
    BladeVertex { local: [0.00, 1.00] },
];

const BLADE_INDICES: [u16; 15] = [
    0, 1, 2, 1, 3, 2, // base segment
    2, 3, 4, 3, 5, 4, // mid segment
    4, 5, 6, // tip triangle
];

const SPORE_VERTICES: [SporeVertex; 4] = [
    SporeVertex { local: [-1.0, -1.0] },
    SporeVertex { local: [1.0, -1.0] },
    SporeVertex { local: [1.0, 1.0] },
    SporeVertex { local: [-1.0, 1.0] },
];

const SPORE_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

const FOLIAGE_VERT: &str = r#"#version 100
attribute vec2 a_local;
attribute vec4 i_pos_size;
attribute vec4 i_style;

uniform mat4 u_mvp;
uniform vec4 u_params;
uniform vec4 u_player;

varying float v_t;
varying float v_hue;
varying float v_dir;

void main() {
    float t = a_local.y;
    float bend = t * t;
    float time = u_params.x;

    float wind = sin(time * 2.3 + i_pos_size.x * 0.028 + i_style.y) * 4.5
               + sin(time * 4.7 + i_style.y * 2.1) * 1.4;

    float sway = i_style.x + wind * (i_style.w < 0.0 ? 1.0 : 1.35);

    // Real-time GPU player wake interaction for upward floor grass
    if (i_style.w < 0.0) {
        vec2 d = i_pos_size.xy - u_player.xy;
        float dist = length(d);
        if (dist < 58.0) {
            float influence = 1.0 - dist / 58.0;
            float push_dir = abs(u_player.z) > 15.0 ? sign(u_player.z) : (d.x >= 0.0 ? 1.0 : -1.0);
            sway += influence * push_dir * (11.0 + u_player.w * 10.0);
        }
    }

    vec2 world = vec2(
        i_pos_size.x + a_local.x * i_pos_size.z + sway * bend,
        i_pos_size.y + a_local.y * i_pos_size.w * i_style.w
    );

    v_t = t;
    v_hue = i_style.z;
    v_dir = i_style.w;
    gl_Position = u_mvp * vec4(world, 0.0, 1.0);
}
"#;

const FOLIAGE_FRAG: &str = r#"#version 100
precision mediump float;

varying float v_t;
varying float v_hue;
varying float v_dir;

void main() {
    if (v_dir < 0.0) {
        // Upward mossy grass & ferns: deep root AO -> lush emerald -> sunlit chartreuse tip
        vec3 root = vec3(0.06, 0.16, 0.10);
        vec3 mid = mix(vec3(0.16, 0.44, 0.24), vec3(0.24, 0.52, 0.26), v_hue);
        vec3 tip = mix(vec3(0.42, 0.80, 0.38), vec3(0.56, 0.88, 0.48), v_hue);
        vec3 col = v_t < 0.5
            ? mix(root, mid, v_t * 2.0)
            : mix(mid, tip, (v_t - 0.5) * 2.0);
        gl_FragColor = vec4(col, 0.94);
    } else {
        // Hanging ceiling moss & pale silk tendrils
        vec3 root = vec3(0.07, 0.18, 0.15);
        vec3 tip = mix(vec3(0.32, 0.58, 0.46), vec3(0.68, 0.82, 0.72), v_hue);
        vec3 col = mix(root, tip, v_t);
        float alpha = mix(0.88, 0.42, v_t * v_t);
        gl_FragColor = vec4(col, alpha);
    }
}
"#;

const SPORE_VERT: &str = r#"#version 100
attribute vec2 a_local;
attribute vec4 i_seed;
attribute vec4 i_color;

uniform mat4 u_mvp;
uniform vec4 u_params;

varying vec2 v_uv;
varying vec3 v_col;
varying float v_pulse;

void main() {
    float time = u_params.x;
    float world_h = u_params.z;

    float y = mod(i_seed.y - time * i_seed.w, world_h);
    if (y < 0.0) {
        y += world_h;
    }
    float x = i_seed.x + sin(time * 0.85 + i_color.w) * 18.0;
    float pulse = 0.72 + 0.28 * sin(time * 2.4 + i_color.w * 1.7);
    float r = i_seed.z * pulse;

    vec2 world = vec2(x, y) + a_local * r;
    v_uv = a_local;
    v_col = i_color.rgb;
    v_pulse = pulse;
    gl_Position = u_mvp * vec4(world, 0.0, 1.0);
}
"#;

const SPORE_FRAG: &str = r#"#version 100
precision mediump float;

varying vec2 v_uv;
varying vec3 v_col;
varying float v_pulse;

void main() {
    float g = exp(-dot(v_uv, v_uv) * 5.2);
    vec3 col = mix(v_col, vec3(1.0), g * 0.55);
    float alpha = g * 0.68 * v_pulse;
    gl_FragColor = vec4(col, alpha);
}
"#;

fn hash01(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a
        .wrapping_mul(374_761_393)
        .wrapping_add(b.wrapping_mul(668_265_263))
        .wrapping_add(c.wrapping_mul(1_442_695_041));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 16_777_215.0
}

pub fn generate_foliage_instances(grid: &TileGrid) -> Vec<FoliageInstance> {
    let mut out = Vec::new();
    let ts = grid.tile_size;

    for r in 0..grid.rows {
        for c in 0..grid.cols {
            if grid.tiles[r * grid.cols + c] != TileKind::Solid {
                continue;
            }

            // Upward grass & curved ferns ONLY when tile above is strictly Empty (skips Spike pits)
            if grid.get(c as isize, r as isize - 1) == TileKind::Empty {
                for i in 0..16u32 {
                    let s = (c as u32) * 31 + (r as u32) * 97 + i * 7;
                    let ox = hash01(c as u32, r as u32, i * 3 + 1) * (ts - 3.0) + 1.5;
                    let height = 11.0 + hash01(c as u32, r as u32, i * 3 + 2) * 17.0;
                    let width = 2.2 + hash01(c as u32, r as u32, i * 3 + 3) * 3.2;
                    let base_lean = (hash01(s, i, 11) - 0.5) * 9.0;
                    let phase = hash01(s, i, 19) * std::f32::consts::TAU;
                    let hue_t = hash01(s, i, 29);

                    out.push(FoliageInstance {
                        pos_size: [c as f32 * ts + ox, r as f32 * ts + 2.5, width, height],
                        style: [base_lean, phase, hue_t, -1.0],
                    });
                }
            }

            // Downward hanging ceiling moss & silk tendrils
            if r + 2 < grid.rows && grid.get(c as isize, r as isize + 1) == TileKind::Empty {
                for i in 0..5u32 {
                    let s = (c as u32) * 53 + (r as u32) * 71 + i * 13;
                    let ox = hash01(c as u32, r as u32, 100 + i * 3) * (ts - 4.0) + 2.0;
                    let height = 16.0 + hash01(c as u32, r as u32, 101 + i * 3) * 36.0;
                    let width = 2.0 + hash01(c as u32, r as u32, 102 + i * 3) * 2.2;
                    let base_lean = (hash01(s, i, 41) - 0.5) * 7.0;
                    let phase = hash01(s, i, 47) * std::f32::consts::TAU;
                    let hue_t = hash01(s, i, 59);

                    out.push(FoliageInstance {
                        pos_size: [c as f32 * ts + ox, (r + 1) as f32 * ts - 1.5, width, height],
                        style: [base_lean, phase, hue_t, 1.0],
                    });
                }
            }
        }
    }

    out
}

pub fn generate_spore_instances(world_w: f32, world_h: f32, count: usize) -> Vec<SporeInstance> {
    let mut out = Vec::with_capacity(count);
    for i in 0..count as u32 {
        let ox = hash01(i, 7, 101) * world_w;
        let oy = hash01(i, 13, 211) * world_h;
        let radius = 3.5 + hash01(i, 23, 307) * 7.5;
        let rise_speed = 8.0 + hash01(i, 31, 401) * 20.0;
        let phase = hash01(i, 43, 503) * std::f32::consts::TAU;
        let palette_pick = hash01(i, 61, 607);

        let rgb = if palette_pick < 0.36 {
            [1.00, 0.88, 0.56] // warm golden sunlit pollen
        } else if palette_pick < 0.70 {
            [0.92, 0.94, 0.88] // pale ivory silk wisp
        } else {
            [0.48, 0.92, 0.64] // bioluminescent emerald moss spore
        };

        out.push(SporeInstance {
            seed: [ox, oy, radius, rise_speed],
            color: [rgb[0], rgb[1], rgb[2], phase],
        });
    }
    out
}

pub struct InstancedEnvironment {
    foliage_pipeline: Pipeline,
    foliage_bindings: Bindings,
    pub foliage_count: usize,

    spore_pipeline: Pipeline,
    spore_bindings: Bindings,
    pub spore_count: usize,
}

impl InstancedEnvironment {
    pub fn new(grid: &TileGrid) -> Self {
        let foliage_instances = generate_foliage_instances(grid);
        let spore_instances = generate_spore_instances(grid.world_width(), grid.world_height(), 520);
        let foliage_count = foliage_instances.len();
        let spore_count = spore_instances.len();

        let gl = unsafe { get_internal_gl() };
        let ctx = &mut *gl.quad_context;

        // --- Foliage pipeline (1 draw call for all grass blades & hanging tendrils) ---
        let foliage_vb = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&BLADE_VERTICES),
        );
        let foliage_ib = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&BLADE_INDICES),
        );
        let foliage_inst_b = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&foliage_instances),
        );
        let foliage_bindings = Bindings {
            vertex_buffers: vec![foliage_vb, foliage_inst_b],
            index_buffer: foliage_ib,
            images: vec![],
        };
        let foliage_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: FOLIAGE_VERT,
                    fragment: FOLIAGE_FRAG,
                },
                ShaderMeta {
                    images: vec![],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("u_mvp", UniformType::Mat4),
                            UniformDesc::new("u_params", UniformType::Float4),
                            UniformDesc::new("u_player", UniformType::Float4),
                        ],
                    },
                },
            )
            .expect("foliage instancing shader failed to compile");
        let foliage_pipeline = ctx.new_pipeline(
            &[
                BufferLayout::default(),
                BufferLayout {
                    step_func: VertexStep::PerInstance,
                    ..Default::default()
                },
            ],
            &[
                VertexAttribute::with_buffer("a_local", VertexFormat::Float2, 0),
                VertexAttribute::with_buffer("i_pos_size", VertexFormat::Float4, 1),
                VertexAttribute::with_buffer("i_style", VertexFormat::Float4, 1),
            ],
            foliage_shader,
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..Default::default()
            },
        );

        // --- Spore pipeline (1 additive draw call for all glowing cavern spores) ---
        let spore_vb = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&SPORE_VERTICES),
        );
        let spore_ib = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&SPORE_INDICES),
        );
        let spore_inst_b = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&spore_instances),
        );
        let spore_bindings = Bindings {
            vertex_buffers: vec![spore_vb, spore_inst_b],
            index_buffer: spore_ib,
            images: vec![],
        };
        let spore_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: SPORE_VERT,
                    fragment: SPORE_FRAG,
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
            .expect("spore instancing shader failed to compile");
        let spore_pipeline = ctx.new_pipeline(
            &[
                BufferLayout::default(),
                BufferLayout {
                    step_func: VertexStep::PerInstance,
                    ..Default::default()
                },
            ],
            &[
                VertexAttribute::with_buffer("a_local", VertexFormat::Float2, 0),
                VertexAttribute::with_buffer("i_seed", VertexFormat::Float4, 1),
                VertexAttribute::with_buffer("i_color", VertexFormat::Float4, 1),
            ],
            spore_shader,
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::One,
                )),
                ..Default::default()
            },
        );

        Self {
            foliage_pipeline,
            foliage_bindings,
            foliage_count,
            spore_pipeline,
            spore_bindings,
            spore_count,
        }
    }

    pub fn draw_spores(
        &self,
        render_pass: Option<RenderPass>,
        mvp: Mat4,
        viewport: (i32, i32, i32, i32),
        time_sec: f32,
        world_w: f32,
        world_h: f32,
    ) {
        if self.spore_count == 0 {
            return;
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.begin_pass(render_pass, PassAction::Nothing);
        ctx.apply_viewport(viewport.0, viewport.1, viewport.2, viewport.3);
        ctx.apply_pipeline(&self.spore_pipeline);
        ctx.apply_bindings(&self.spore_bindings);
        let uniforms = SporeUniforms {
            u_mvp: mvp.to_cols_array(),
            u_params: [time_sec, world_w, world_h, 0.0],
        };
        ctx.apply_uniforms(UniformsSource::table(&uniforms));
        ctx.draw(0, SPORE_INDICES.len() as i32, self.spore_count as i32);
        ctx.end_render_pass();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_foliage(
        &self,
        render_pass: Option<RenderPass>,
        mvp: Mat4,
        viewport: (i32, i32, i32, i32),
        time_sec: f32,
        player_x: f32,
        player_y: f32,
        player_vx: f32,
        is_dashing: bool,
    ) {
        if self.foliage_count == 0 {
            return;
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.begin_pass(render_pass, PassAction::Nothing);
        ctx.apply_viewport(viewport.0, viewport.1, viewport.2, viewport.3);
        ctx.apply_pipeline(&self.foliage_pipeline);
        ctx.apply_bindings(&self.foliage_bindings);
        let uniforms = FoliageUniforms {
            u_mvp: mvp.to_cols_array(),
            u_params: [time_sec, 0.0, 0.0, 0.0],
            u_player: [
                player_x,
                player_y,
                player_vx,
                if is_dashing { 1.0 } else { 0.0 },
            ],
        };
        ctx.apply_uniforms(UniformsSource::table(&uniforms));
        ctx.draw(0, BLADE_INDICES.len() as i32, self.foliage_count as i32);
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::ldtk::LoadedLevel;

    #[test]
    fn foliage_instances_populate_moss_and_skip_tiles_under_spikes() {
        let lvl = LoadedLevel::load_gym();
        let instances = generate_foliage_instances(&lvl.grid);
        assert!(instances.len() >= 400, "got {}", instances.len());

        let ground_blades = instances.iter().filter(|i| i.style[3] < 0.0).count();
        let ceiling_tendrils = instances.iter().filter(|i| i.style[3] > 0.0).count();
        assert!(ground_blades > 0);
        assert!(ceiling_tendrils > 0);

        let ts = lvl.grid.tile_size;
        for inst in instances.iter().filter(|i| i.style[3] < 0.0) {
            let c = (inst.pos_size[0] / ts).floor() as isize;
            let r = (inst.pos_size[1] / ts).floor() as isize;
            assert_eq!(
                lvl.grid.get(c, r),
                TileKind::Solid,
                "ground grass rooted on non-solid tile ({c}, {r})"
            );
            assert_ne!(
                lvl.grid.get(c, r - 1),
                TileKind::Spike,
                "ground grass must NOT spawn under spike at ({c}, {})",
                r - 1
            );
        }
    }

    #[test]
    fn spore_instances_stay_within_world_bounds() {
        let world_w = 1680.0;
        let world_h = 800.0;
        let spores = generate_spore_instances(world_w, world_h, 280);
        assert_eq!(spores.len(), 280);
        for s in &spores {
            assert!(s.seed[0] >= 0.0 && s.seed[0] <= world_w);
            assert!(s.seed[1] >= 0.0 && s.seed[1] <= world_h);
            assert!(s.seed[2] > 0.0);
            assert!(s.seed[3] > 0.0);
        }
    }
}
