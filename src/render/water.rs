use macroquad::miniquad::{
    Bindings, BlendFactor, BlendState, BlendValue, BufferLayout, BufferSource, BufferType,
    BufferUsage, Equation, PassAction, Pipeline, PipelineParams, ShaderMeta, ShaderSource,
    UniformBlockLayout, UniformDesc, UniformType, UniformsSource, VertexAttribute, VertexFormat,
    VertexStep,
};
use macroquad::prelude::*;

use crate::physics::collision::{TileGrid, TileKind};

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
    /// `[is_surface, phase, 0, 0]`
    pub flags: [f32; 4],
}

#[repr(C)]
struct WaterUniforms {
    u_mvp: [f32; 16],
    u_params: [f32; 4], // [time_sec, 0, 0, 0]
    u_player: [f32; 4], // [player_x, player_y, in_water, abs_vx]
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

void main() {
    vec2 world = i_rect.xy + a_local * i_rect.zw;
    v_local = a_local;
    v_world = world;
    v_surface = i_flags.x;
    v_phase = i_flags.y;
    v_flags_depth = i_flags.z;
    gl_Position = u_mvp * vec4(world, 0.0, 1.0);
}
"#;

const WATER_FRAG: &str = r#"#version 100
precision mediump float;

uniform vec4 u_params; // [time_sec, 0, 0, 0]
uniform vec4 u_player; // [player_x, player_y, in_water, abs_vx]

varying vec2 v_local;
varying vec2 v_world;
varying float v_surface;
varying float v_phase;
varying float v_flags_depth;

void main() {
    float t = u_params.x;

    // Multi-frequency organic surface wave
    float wave = sin(v_world.x * 0.055 + t * 3.0) * 2.8
               + cos(v_world.x * 0.130 - t * 2.2) * 1.4;

    // Subtle player wake ripple near surface
    float px_dist = abs(v_world.x - u_player.x);
    float py_dist = abs(v_world.y - u_player.y);
    float wake = 0.0;
    if (px_dist < 85.0 && py_dist < 90.0 && u_player.z > 0.5) {
        float w_env = (1.0 - px_dist / 85.0) * (0.45 + 0.55 * min(u_player.w / 240.0, 1.0));
        wave += sin(px_dist * 0.32 - t * 11.0) * 3.6 * w_env;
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
    col += vec3(0.32, 0.85, 0.80) * caustic * (0.44 - depth_t * 0.24 + wake * 0.25);

    float alpha = mix(0.46, 0.78, depth_t);

    // Luminous pearlescent foam meniscus along wave crest
    if (v_surface > 0.5) {
        float dist_from_crest = local_px_y - surf_y;
        if (dist_from_crest < 4.5) {
            float foam = 1.0 - dist_from_crest / 4.5;
            col = mix(col, vec3(0.84, 0.98, 0.96), foam * 0.92);
            alpha = max(alpha, 0.55 + foam * 0.42);
        } else if (dist_from_crest < 11.0) {
            float shimmer = (1.0 - (dist_from_crest - 4.5) / 6.5) * 0.35;
            col += vec3(0.35, 0.82, 0.80) * shimmer;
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
            let mut rr = r as isize - 1;
            while rr >= 0 && grid.get(c as isize, rr) == TileKind::Water {
                depth_rows += 1.0;
                rr -= 1;
            }
            out.push(WaterInstance {
                rect: [c as f32 * ts, r as f32 * ts, ts, ts],
                flags: [is_surface, c as f32 * 0.73, depth_rows, 0.0],
            });
        }
    }
    out
}

pub struct WaterRenderer {
    pipeline: Pipeline,
    bindings: Bindings,
    pub water_count: usize,
}

impl WaterRenderer {
    pub fn new(grid: &TileGrid) -> Self {
        let instances = generate_water_instances(grid);
        let water_count = instances.len();

        let gl = unsafe { get_internal_gl() };
        let ctx = &mut *gl.quad_context;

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
            images: vec![],
        };

        let shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: WATER_VERT,
                    fragment: WATER_FRAG,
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
            water_count,
        }
    }

    pub fn draw(
        &self,
        mvp: Mat4,
        viewport: (i32, i32, i32, i32),
        time_sec: f32,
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
        ctx.begin_default_pass(PassAction::Nothing);
        ctx.apply_viewport(viewport.0, viewport.1, viewport.2, viewport.3);
        ctx.apply_pipeline(&self.pipeline);
        ctx.apply_bindings(&self.bindings);
        let uniforms = WaterUniforms {
            u_mvp: mvp.to_cols_array(),
            u_params: [time_sec, 0.0, 0.0, 0.0],
            u_player: [
                player_x,
                player_y,
                if in_water { 1.0 } else { 0.0 },
                player_vx.abs(),
            ],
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
}
