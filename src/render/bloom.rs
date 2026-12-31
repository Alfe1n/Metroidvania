use macroquad::miniquad::{
    Bindings, BlendFactor, BlendState, BufferLayout, BufferSource, BufferType, BufferUsage,
    Equation, PassAction, Pipeline, PipelineParams, RenderPass, ShaderMeta, ShaderSource,
    TextureId, UniformBlockLayout, UniformDesc, UniformType, UniformsSource, VertexAttribute,
    VertexFormat,
};
use macroquad::prelude::*;

pub const BLOOM_W: u32 = 320;
pub const BLOOM_H: u32 = 180;
const SCENE_W: f32 = 1280.0;
const SCENE_H: f32 = 720.0;
const BLOOM_THRESHOLD: f32 = 0.50;
const BLOOM_KNEE: f32 = 0.28;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct QuadVertex {
    pos: [f32; 2],
}

#[repr(C)]
struct BloomUniforms {
    u_params: [f32; 4],
}

const QUAD_VERTS: [QuadVertex; 4] = [
    QuadVertex { pos: [-1.0, -1.0] },
    QuadVertex { pos: [1.0, -1.0] },
    QuadVertex { pos: [1.0, 1.0] },
    QuadVertex { pos: [-1.0, 1.0] },
];

const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

// FBO-to-FBO passes keep raw bottom-left OpenGL orientation (v=0 at row 0).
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

const EXTRACT_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_tex;
uniform vec4 u_params; // [1/scene_w, 1/scene_h, threshold, knee]

varying vec2 v_uv;

void main() {
    vec2 h = u_params.xy * 0.5;
    vec3 c = texture2D(u_tex, v_uv + vec2(-h.x, -h.y)).rgb
           + texture2D(u_tex, v_uv + vec2( h.x, -h.y)).rgb
           + texture2D(u_tex, v_uv + vec2(-h.x,  h.y)).rgb
           + texture2D(u_tex, v_uv + vec2( h.x,  h.y)).rgb;
    c *= 0.25;

    float luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
    float peak = max(c.r, max(c.g, c.b));
    float metric = luma * 0.45 + peak * 0.55;

    float threshold = u_params.z;
    float knee = max(u_params.w, 0.0001);
    float soft = clamp(metric - threshold + knee, 0.0, 2.0 * knee);
    soft = (soft * soft) / (4.0 * knee);
    float contrib = max(soft, metric - threshold) / max(metric, 0.0001);
    contrib = clamp(contrib, 0.0, 1.0);

    gl_FragColor = vec4(c * contrib, 1.0);
}
"#;

const BLUR_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_tex;
uniform vec4 u_params; // [dir_x / bloom_w, dir_y / bloom_h, stride, 0.0]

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
    vec3 bloom = texture2D(u_tex, v_uv).rgb * u_params.x;
    gl_FragColor = vec4(bloom, 1.0);
}
"#;

/// Soft-knee emissive extraction curve matching `EXTRACT_FRAG`.
#[cfg(test)]
pub fn bloom_extract_factor(rgb: [f32; 3], threshold: f32, knee: f32) -> f32 {
    let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    let peak = rgb[0].max(rgb[1]).max(rgb[2]);
    let metric = luma * 0.45 + peak * 0.55;
    let k = knee.max(0.0001);
    let soft = (metric - threshold + k).clamp(0.0, 2.0 * k);
    let soft_val = (soft * soft) / (4.0 * k);
    let contrib = soft_val.max(metric - threshold) / metric.max(0.0001);
    contrib.clamp(0.0, 1.0)
}

pub struct BloomRenderer {
    _rt_a: RenderTarget,
    _rt_b: RenderTarget,
    pass_a: RenderPass,
    pass_b: RenderPass,
    extract_pipeline: Pipeline,
    blur_pipeline: Pipeline,
    composite_pipeline: Pipeline,
    fbo_composite_pipeline: Pipeline,
    extract_bindings: Bindings,
    blur_a_to_b_bindings: Bindings,
    blur_b_to_a_bindings: Bindings,
    composite_bindings: Bindings,
}

impl BloomRenderer {
    pub fn new(scene_tex: TextureId) -> Self {
        let rt_a = render_target(BLOOM_W, BLOOM_H);
        let rt_b = render_target(BLOOM_W, BLOOM_H);
        rt_a.texture.set_filter(FilterMode::Linear);
        rt_b.texture.set_filter(FilterMode::Linear);

        let pass_a = rt_a.render_pass.raw_miniquad_id();
        let pass_b = rt_b.render_pass.raw_miniquad_id();
        let tex_a = rt_a.texture.raw_miniquad_id();
        let tex_b = rt_b.texture.raw_miniquad_id();

        let gl = unsafe { get_internal_gl() };
        let ctx = &mut *gl.quad_context;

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

        let make_meta = || ShaderMeta {
            images: vec!["u_tex".to_string()],
            uniforms: UniformBlockLayout {
                uniforms: vec![UniformDesc::new("u_params", UniformType::Float4)],
            },
        };

        let extract_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: FBO_VERT,
                    fragment: EXTRACT_FRAG,
                },
                make_meta(),
            )
            .expect("bloom extract shader failed to compile");

        let blur_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: FBO_VERT,
                    fragment: BLUR_FRAG,
                },
                make_meta(),
            )
            .expect("bloom blur shader failed to compile");

        let composite_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: COMPOSITE_VERT,
                    fragment: COMPOSITE_FRAG,
                },
                make_meta(),
            )
            .expect("bloom composite shader failed to compile");

        let fbo_composite_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: FBO_VERT,
                    fragment: COMPOSITE_FRAG,
                },
                make_meta(),
            )
            .expect("bloom fbo composite shader failed to compile");

        let attrs = [VertexAttribute::with_buffer("a_pos", VertexFormat::Float2, 0)];
        let layouts = [BufferLayout::default()];

        let extract_pipeline = ctx.new_pipeline(
            &layouts,
            &attrs,
            extract_shader,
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

        let extract_bindings = Bindings {
            vertex_buffers: vec![vb],
            index_buffer: ib,
            images: vec![scene_tex],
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
            extract_pipeline,
            blur_pipeline,
            composite_pipeline,
            fbo_composite_pipeline,
            extract_bindings,
            blur_a_to_b_bindings,
            blur_b_to_a_bindings,
            composite_bindings,
        }
    }

    pub fn apply(&self, render_pass: Option<RenderPass>, viewport: (i32, i32, i32, i32), intensity: f32) {
        if intensity <= 0.001 {
            return;
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;

        let bw = BLOOM_W as i32;
        let bh = BLOOM_H as i32;
        let inv_bw = 1.0 / BLOOM_W as f32;
        let inv_bh = 1.0 / BLOOM_H as f32;

        // 1. Bright-pass extract + 4-tap downsample: scene_rt -> rt_a (320x180)
        ctx.begin_pass(Some(self.pass_a), PassAction::Nothing);
        ctx.apply_viewport(0, 0, bw, bh);
        ctx.apply_pipeline(&self.extract_pipeline);
        ctx.apply_bindings(&self.extract_bindings);
        ctx.apply_uniforms(UniformsSource::table(&BloomUniforms {
            u_params: [1.0 / SCENE_W, 1.0 / SCENE_H, BLOOM_THRESHOLD, BLOOM_KNEE],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();

        // 2. Tight separable Gaussian blur (stride 1.35): rt_a -> rt_b -> rt_a
        ctx.begin_pass(Some(self.pass_b), PassAction::Nothing);
        ctx.apply_viewport(0, 0, bw, bh);
        ctx.apply_pipeline(&self.blur_pipeline);
        ctx.apply_bindings(&self.blur_a_to_b_bindings);
        ctx.apply_uniforms(UniformsSource::table(&BloomUniforms {
            u_params: [inv_bw, 0.0, 1.35, 0.0],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();

        ctx.begin_pass(Some(self.pass_a), PassAction::Nothing);
        ctx.apply_viewport(0, 0, bw, bh);
        ctx.apply_pipeline(&self.blur_pipeline);
        ctx.apply_bindings(&self.blur_b_to_a_bindings);
        ctx.apply_uniforms(UniformsSource::table(&BloomUniforms {
            u_params: [0.0, inv_bh, 1.35, 0.0],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();

        // 3. Wide separable Gaussian halo (stride 2.65): rt_a -> rt_b -> rt_a
        ctx.begin_pass(Some(self.pass_b), PassAction::Nothing);
        ctx.apply_viewport(0, 0, bw, bh);
        ctx.apply_pipeline(&self.blur_pipeline);
        ctx.apply_bindings(&self.blur_a_to_b_bindings);
        ctx.apply_uniforms(UniformsSource::table(&BloomUniforms {
            u_params: [inv_bw, 0.0, 2.65, 0.0],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();

        ctx.begin_pass(Some(self.pass_a), PassAction::Nothing);
        ctx.apply_viewport(0, 0, bw, bh);
        ctx.apply_pipeline(&self.blur_pipeline);
        ctx.apply_bindings(&self.blur_b_to_a_bindings);
        ctx.apply_uniforms(UniformsSource::table(&BloomUniforms {
            u_params: [0.0, inv_bh, 2.65, 0.0],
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
        ctx.apply_uniforms(UniformsSource::table(&BloomUniforms {
            u_params: [intensity, 0.0, 0.0, 0.0],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloom_threshold_isolates_emissives_from_dark_stone() {
        let dark_stone = bloom_extract_factor([0.14, 0.16, 0.13], BLOOM_THRESHOLD, BLOOM_KNEE);
        let bell_lantern = bloom_extract_factor([1.0, 0.92, 0.72], BLOOM_THRESHOLD, BLOOM_KNEE);
        let crimson_spike = bloom_extract_factor([0.95, 0.18, 0.28], BLOOM_THRESHOLD, BLOOM_KNEE);

        assert_eq!(dark_stone, 0.0, "dark stone must not bloom");
        assert!(
            bell_lantern > 0.35,
            "golden bell lantern should bloom strongly, got {bell_lantern}"
        );
        assert!(
            crimson_spike > 0.10,
            "crimson spike tip should catch subtle bloom, got {crimson_spike}"
        );
    }
}
