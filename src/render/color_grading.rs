use macroquad::miniquad::{
    Bindings, BufferLayout, BufferSource, BufferType, BufferUsage, PassAction, Pipeline,
    PipelineParams, RenderPass, ShaderMeta, ShaderSource, TextureId, UniformBlockLayout,
    UniformDesc, UniformType, UniformsSource, VertexAttribute, VertexFormat,
};
use macroquad::prelude::*;

const RT_W: i32 = 1280;
const RT_H: i32 = 720;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct QuadVertex {
    pos: [f32; 2],
}

#[repr(C)]
struct GradeUniforms {
    u_tone: [f32; 4],           // [exposure, contrast, saturation, strength]
    u_balance: [f32; 4],        // [temperature, tint, vibrance, grain]
    u_lift: [f32; 4],           // [lift.r, lift.g, lift.b, filmic_mix]
    u_gamma: [f32; 4],          // [gamma.r, gamma.g, gamma.b, time_sec]
    u_gain: [f32; 4],           // [gain.r, gain.g, gain.b, 0.0]
    u_shadow_tint: [f32; 4],    // [r, g, b, 0.0]
    u_highlight_tint: [f32; 4], // [r, g, b, 0.0]
}

const QUAD_VERTS: [QuadVertex; 4] = [
    QuadVertex { pos: [-1.0, -1.0] },
    QuadVertex { pos: [1.0, -1.0] },
    QuadVertex { pos: [1.0, 1.0] },
    QuadVertex { pos: [-1.0, 1.0] },
];

const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

// FBO-to-FBO copy keeps raw OpenGL orientation (row 0 / v=0 = world top).
const FBO_VERT: &str = r#"#version 100
attribute vec2 a_pos;
varying vec2 v_uv;

void main() {
    v_uv = a_pos * 0.5 + 0.5;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

// Offscreen RenderTarget stores world top at v=0.0, so present to default screen flips V.
const COMPOSITE_VERT: &str = r#"#version 100
attribute vec2 a_pos;
varying vec2 v_uv;

void main() {
    v_uv = vec2(a_pos.x * 0.5 + 0.5, 0.5 - a_pos.y * 0.5);
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const COPY_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_tex;
varying vec2 v_uv;

void main() {
    gl_FragColor = texture2D(u_tex, v_uv);
}
"#;

const GRADE_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_tex;
uniform vec4 u_tone;           // [exposure, contrast, saturation, strength]
uniform vec4 u_balance;        // [temperature, tint, vibrance, grain]
uniform vec4 u_lift;           // [lift.r, lift.g, lift.b, filmic_mix]
uniform vec4 u_gamma;          // [gamma.r, gamma.g, gamma.b, time_sec]
uniform vec4 u_gain;           // [gain.r, gain.g, gain.b, 0.0]
uniform vec4 u_shadow_tint;    // [r, g, b, 0.0]
uniform vec4 u_highlight_tint; // [r, g, b, 0.0]

varying vec2 v_uv;

vec3 aces_filmic(vec3 x) {
    vec3 a = x * (2.51 * x + 0.03);
    vec3 b = x * (2.43 * x + 0.59) + 0.14;
    return clamp(a / b, 0.0, 1.0);
}

void main() {
    vec3 raw = texture2D(u_tex, v_uv).rgb;
    float strength = u_tone.w;
    if (strength <= 0.001) {
        gl_FragColor = vec4(raw, 1.0);
        return;
    }

    // 1. Exposure
    vec3 col = raw * u_tone.x;

    // 2. White balance (temperature & tint)
    float temp = u_balance.x;
    float tint = u_balance.y;
    col *= vec3(
        1.0 + temp * 0.35 + tint * 0.10,
        1.0 - tint * 0.25,
        1.0 - temp * 0.35 + tint * 0.10
    );

    // 3. Lift / Gamma / Gain
    col = max(col + u_lift.rgb, vec3(0.0));
    col = pow(max(col, vec3(0.0001)), 1.0 / max(u_gamma.rgb, vec3(0.2)));
    col *= u_gain.rgb;

    // 4. Split-toning (shadows vs highlights)
    float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
    float sh_w = (1.0 - smoothstep(0.04, 0.42, luma)) * 0.32;
    float hi_w = smoothstep(0.28, 0.88, luma) * 0.28;
    col = mix(col, col * (vec3(0.75) + u_shadow_tint.rgb * 1.45), sh_w);
    col = mix(col, col * u_highlight_tint.rgb, hi_w);

    // 5. ACES-inspired filmic highlight roll-off (preserves dark cavern detail)
    col = mix(clamp(col, 0.0, 1.0), aces_filmic(max(col, vec3(0.0))), u_lift.w);

    // 6. Mid-pivot contrast (pivot 0.42 keeps cavern stone rich)
    col = clamp((col - 0.42) * u_tone.y + 0.42, 0.0, 1.0);

    // 7. Intelligent vibrance + saturation
    float cmax = max(col.r, max(col.g, col.b));
    float cmin = min(col.r, min(col.g, col.b));
    float sat_cur = cmax - cmin;
    float vib_factor = u_tone.z + u_balance.z * (1.0 - clamp(sat_cur * 1.8, 0.0, 1.0));
    float gray = dot(col, vec3(0.2126, 0.7152, 0.0722));
    col = mix(vec3(gray), col, vib_factor);

    // 8. Subtle edge vignette + animated micro film grain
    vec2 d = v_uv - vec2(0.5);
    col *= (1.0 - dot(d, d) * 0.14);
    float grain_n = fract(sin(dot(gl_FragCoord.xy + vec2(u_gamma.w * 17.3, u_gamma.w * 11.7), vec2(12.9898, 78.233))) * 43758.5453);
    col += (grain_n - 0.5) * u_balance.w;

    // 9. Blend with un-graded frame (supports 0..1.5 overdrive)
    vec3 final_col = mix(raw, clamp(col, 0.0, 1.0), clamp(strength, 0.0, 1.0));
    if (strength > 1.0) {
        final_col = mix(final_col, clamp((final_col - 0.42) * 1.18 + 0.42, 0.0, 1.0), clamp(strength - 1.0, 0.0, 0.5));
    }

    gl_FragColor = vec4(clamp(final_col, 0.0, 1.0), 1.0);
}
"#;

#[derive(Debug, Clone, Copy)]
pub struct ColorGradeParams {
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub vibrance: f32,
    pub temperature: f32,
    pub tint: f32,
    pub grain: f32,
    pub filmic_mix: f32,
    pub lift: [f32; 3],
    pub gamma: [f32; 3],
    pub gain: [f32; 3],
    pub shadow_tint: [f32; 3],
    pub highlight_tint: [f32; 3],
}

impl ColorGradeParams {
    /// Per-biome cinematic color grade across the 5 Sunken Mossgrotto regions.
    pub fn for_region(region_id: usize) -> Self {
        match region_id {
            // 0: Mossgrotto Entry — emerald-teal shadows & golden lantern highlights
            0 => Self {
                exposure: 1.07,
                contrast: 1.13,
                saturation: 1.08,
                vibrance: 0.18,
                temperature: 0.03,
                tint: -0.02,
                grain: 0.012,
                filmic_mix: 0.52,
                lift: [-0.015, 0.004, 0.008],
                gamma: [0.98, 1.02, 1.00],
                gain: [1.06, 1.02, 0.94],
                shadow_tint: [0.06, 0.22, 0.20],
                highlight_tint: [1.06, 0.94, 0.76],
            },
            // 1: Weeping Chimney — cool slate-cyan shadows & misty silver-emerald highlights
            1 => Self {
                exposure: 1.05,
                contrast: 1.12,
                saturation: 1.04,
                vibrance: 0.16,
                temperature: -0.07,
                tint: -0.01,
                grain: 0.013,
                filmic_mix: 0.50,
                lift: [-0.014, 0.002, 0.014],
                gamma: [0.97, 1.01, 1.04],
                gain: [0.95, 1.02, 1.05],
                shadow_tint: [0.05, 0.18, 0.28],
                highlight_tint: [0.88, 1.02, 0.98],
            },
            // 2: Thornwater Gauntlet — moody charcoal-teal shadows & tense amber-crimson highlights
            2 => Self {
                exposure: 1.06,
                contrast: 1.18,
                saturation: 1.09,
                vibrance: 0.19,
                temperature: 0.04,
                tint: 0.01,
                grain: 0.015,
                filmic_mix: 0.54,
                lift: [-0.016, -0.002, 0.004],
                gamma: [1.00, 0.98, 0.97],
                gain: [1.07, 0.98, 0.91],
                shadow_tint: [0.04, 0.16, 0.18],
                highlight_tint: [1.08, 0.86, 0.72],
            },
            // 3: Sunken Sanctuary — ancient bronze-gold highlights & deep jade-moss shadows
            3 => Self {
                exposure: 1.08,
                contrast: 1.14,
                saturation: 1.07,
                vibrance: 0.17,
                temperature: 0.07,
                tint: -0.02,
                grain: 0.012,
                filmic_mix: 0.50,
                lift: [-0.012, 0.004, 0.002],
                gamma: [1.02, 1.01, 0.96],
                gain: [1.08, 1.02, 0.90],
                shadow_tint: [0.06, 0.20, 0.14],
                highlight_tint: [1.10, 0.95, 0.70],
            },
            // 4+: Crystal Abyss — deep bioluminescent indigo-violet shadows & cyan-pearl highlights
            _ => Self {
                exposure: 1.06,
                contrast: 1.15,
                saturation: 1.12,
                vibrance: 0.21,
                temperature: -0.10,
                tint: 0.05,
                grain: 0.012,
                filmic_mix: 0.52,
                lift: [-0.008, -0.002, 0.018],
                gamma: [0.96, 1.00, 1.06],
                gain: [0.92, 1.03, 1.10],
                shadow_tint: [0.10, 0.10, 0.28],
                highlight_tint: [0.78, 1.04, 1.12],
            },
        }
    }

    pub fn for_preset(preset: u8, current_biome: &Self) -> (Self, bool) {
        match preset {
            0 => (*current_biome, true),
            1 => (Self::for_region(0), true),
            // 2: Crimson Citadel
            2 => (
                Self {
                    exposure: 1.08,
                    contrast: 1.20,
                    saturation: 1.12,
                    vibrance: 0.22,
                    temperature: 0.08,
                    tint: 0.04,
                    grain: 0.014,
                    filmic_mix: 0.55,
                    lift: [0.004, -0.012, -0.004],
                    gamma: [1.04, 0.95, 0.96],
                    gain: [1.10, 0.94, 0.90],
                    shadow_tint: [0.16, 0.05, 0.12],
                    highlight_tint: [1.12, 0.86, 0.70],
                },
                true,
            ),
            // 3: Abyssal Nocturne
            3 => (
                Self {
                    exposure: 1.04,
                    contrast: 1.15,
                    saturation: 1.06,
                    vibrance: 0.18,
                    temperature: -0.14,
                    tint: 0.02,
                    grain: 0.014,
                    filmic_mix: 0.54,
                    lift: [-0.016, -0.004, 0.018],
                    gamma: [0.94, 1.00, 1.07],
                    gain: [0.88, 0.98, 1.10],
                    shadow_tint: [0.04, 0.10, 0.26],
                    highlight_tint: [0.82, 0.96, 1.12],
                },
                true,
            ),
            // 4: Warm Relic
            4 => (
                Self {
                    exposure: 1.09,
                    contrast: 1.12,
                    saturation: 1.08,
                    vibrance: 0.16,
                    temperature: 0.14,
                    tint: -0.01,
                    grain: 0.013,
                    filmic_mix: 0.48,
                    lift: [-0.004, -0.004, -0.014],
                    gamma: [1.04, 1.01, 0.92],
                    gain: [1.10, 1.03, 0.86],
                    shadow_tint: [0.14, 0.11, 0.06],
                    highlight_tint: [1.14, 0.98, 0.74],
                },
                true,
            ),
            _ => (Self::for_region(0), false),
        }
    }

    pub fn lerp(&self, target: &Self, t: f32) -> Self {
        let a = t.clamp(0.0, 1.0);
        let lf = |x: f32, y: f32| x + (y - x) * a;
        let l3 = |x: [f32; 3], y: [f32; 3]| [lf(x[0], y[0]), lf(x[1], y[1]), lf(x[2], y[2])];
        Self {
            exposure: lf(self.exposure, target.exposure),
            contrast: lf(self.contrast, target.contrast),
            saturation: lf(self.saturation, target.saturation),
            vibrance: lf(self.vibrance, target.vibrance),
            temperature: lf(self.temperature, target.temperature),
            tint: lf(self.tint, target.tint),
            grain: lf(self.grain, target.grain),
            filmic_mix: lf(self.filmic_mix, target.filmic_mix),
            lift: l3(self.lift, target.lift),
            gamma: l3(self.gamma, target.gamma),
            gain: l3(self.gain, target.gain),
            shadow_tint: l3(self.shadow_tint, target.shadow_tint),
            highlight_tint: l3(self.highlight_tint, target.highlight_tint),
        }
    }
}

#[cfg(test)]
pub fn aces_filmic_scalar(x: f32) -> f32 {
    let v = x.max(0.0);
    ((v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14)).clamp(0.0, 1.0)
}

pub struct ColorGradingRenderer {
    copy_pipeline: Pipeline,
    grade_pipeline: Pipeline,
    copy_bindings: Bindings,
    grade_bindings: Bindings,
}

impl ColorGradingRenderer {
    pub fn new(scene_tex: TextureId, composite_tex: TextureId) -> Self {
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

        let copy_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: FBO_VERT,
                    fragment: COPY_FRAG,
                },
                ShaderMeta {
                    images: vec!["u_tex".to_string()],
                    uniforms: UniformBlockLayout { uniforms: vec![] },
                },
            )
            .expect("color grading copy shader failed to compile");

        let grade_shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: COMPOSITE_VERT,
                    fragment: GRADE_FRAG,
                },
                ShaderMeta {
                    images: vec!["u_tex".to_string()],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("u_tone", UniformType::Float4),
                            UniformDesc::new("u_balance", UniformType::Float4),
                            UniformDesc::new("u_lift", UniformType::Float4),
                            UniformDesc::new("u_gamma", UniformType::Float4),
                            UniformDesc::new("u_gain", UniformType::Float4),
                            UniformDesc::new("u_shadow_tint", UniformType::Float4),
                            UniformDesc::new("u_highlight_tint", UniformType::Float4),
                        ],
                    },
                },
            )
            .expect("color grading shader failed to compile");

        let attrs = [VertexAttribute::with_buffer("a_pos", VertexFormat::Float2, 0)];
        let layouts = [BufferLayout::default()];

        let copy_pipeline = ctx.new_pipeline(&layouts, &attrs, copy_shader, PipelineParams::default());
        let grade_pipeline = ctx.new_pipeline(&layouts, &attrs, grade_shader, PipelineParams::default());

        let copy_bindings = Bindings {
            vertex_buffers: vec![vb],
            index_buffer: ib,
            images: vec![scene_tex],
        };
        let grade_bindings = Bindings {
            vertex_buffers: vec![vb],
            index_buffer: ib,
            images: vec![composite_tex],
        };

        Self {
            copy_pipeline,
            grade_pipeline,
            copy_bindings,
            grade_bindings,
        }
    }

    /// Blits `scene_rt` into `composite_rt` before water, volumetric, and bloom passes.
    pub fn copy_to_composite(&self, comp_pass: RenderPass) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.begin_pass(Some(comp_pass), PassAction::Nothing);
        ctx.apply_viewport(0, 0, RT_W, RT_H);
        ctx.apply_pipeline(&self.copy_pipeline);
        ctx.apply_bindings(&self.copy_bindings);
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();
    }

    /// Presents graded `composite_rt` onto the letterboxed screen viewport.
    pub fn present(
        &self,
        viewport: (i32, i32, i32, i32),
        params: &ColorGradeParams,
        strength: f32,
        time_sec: f32,
    ) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.begin_default_pass(PassAction::Nothing);
        ctx.apply_viewport(viewport.0, viewport.1, viewport.2, viewport.3);
        ctx.apply_pipeline(&self.grade_pipeline);
        ctx.apply_bindings(&self.grade_bindings);
        ctx.apply_uniforms(UniformsSource::table(&GradeUniforms {
            u_tone: [params.exposure, params.contrast, params.saturation, strength],
            u_balance: [params.temperature, params.tint, params.vibrance, params.grain],
            u_lift: [params.lift[0], params.lift[1], params.lift[2], params.filmic_mix],
            u_gamma: [params.gamma[0], params.gamma[1], params.gamma[2], time_sec],
            u_gain: [params.gain[0], params.gain[1], params.gain[2], 0.0],
            u_shadow_tint: [params.shadow_tint[0], params.shadow_tint[1], params.shadow_tint[2], 0.0],
            u_highlight_tint: [
                params.highlight_tint[0],
                params.highlight_tint[1],
                params.highlight_tint[2],
                0.0,
            ],
        }));
        ctx.draw(0, QUAD_INDICES.len() as i32, 1);
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_color_grades_cover_all_five_regions_and_lerp_smoothly() {
        let g0 = ColorGradeParams::for_region(0);
        let g1 = ColorGradeParams::for_region(1);
        let g2 = ColorGradeParams::for_region(2);
        let g3 = ColorGradeParams::for_region(3);
        let g4 = ColorGradeParams::for_region(4);

        // Each region has distinct shadow tint or temperature identity
        assert!(g0.temperature > g1.temperature);
        assert!(g2.contrast > g0.contrast);
        assert!(g3.highlight_tint[0] > g4.highlight_tint[0]);
        assert!(g4.shadow_tint[2] > g0.shadow_tint[2]);

        let mid = g0.lerp(&g4, 0.5);
        assert!((mid.temperature - (g0.temperature + g4.temperature) * 0.5).abs() < 1e-5);
        assert!((mid.shadow_tint[2] - (g0.shadow_tint[2] + g4.shadow_tint[2]) * 0.5).abs() < 1e-5);
    }

    #[test]
    fn aces_filmic_rolloff_stays_monotonic_and_bounded() {
        let samples = [0.0f32, 0.05, 0.18, 0.5, 1.0, 2.5, 8.0];
        let mut prev = -1.0f32;
        for &s in &samples {
            let y = aces_filmic_scalar(s);
            assert!((0.0..=1.0).contains(&y), "out of bounds for {s}: {y}");
            assert!(y >= prev, "not monotonic at {s}: {y} < {prev}");
            prev = y;
        }
        assert!(aces_filmic_scalar(8.0) > 0.90);
        assert!(aces_filmic_scalar(0.0) == 0.0);
    }
}
