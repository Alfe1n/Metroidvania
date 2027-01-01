use macroquad::miniquad::{
    Bindings, BlendFactor, BlendState, BlendValue, BufferLayout, BufferSource, BufferType,
    BufferUsage, Equation, FilterMode, MipmapFilterMode, PassAction, Pipeline, PipelineParams,
    RenderPass, ShaderMeta, ShaderSource, TextureId, UniformBlockLayout, UniformDesc, UniformType,
    UniformsSource, VertexAttribute, VertexFormat, VertexStep,
};
use macroquad::prelude::*;

use crate::physics::collision::{TileGrid, TileKind};

pub const ATLAS_W: usize = 256;
pub const ATLAS_H: usize = 128;
pub const SLOT_SIZE: usize = 64;
const ATLAS_COLS: usize = 4;

pub struct PbrAtlasData {
    pub albedo_rgba: Vec<u8>,
    pub normal_rgba: Vec<u8>,
    pub orm_rgba: Vec<u8>, // R: Ambient Occlusion, G: Roughness, B: Metallic, A: 255
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct PbrVertex {
    pub local: [f32; 2], // [0,0]..[1,1]
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct PbrTileInstance {
    /// `[world_x, world_y, w, h]`
    pub rect: [f32; 4],
    /// `[u0, v0, u_span, v_span]`
    pub uv_rect: [f32; 4],
    /// `[r, g, b, interior_ao]`
    pub tint_ao: [f32; 4],
}

#[repr(C)]
struct PbrUniforms {
    u_mvp: [f32; 16],
    u_meta: [f32; 4], // [time_sec, debug_mode, 0, 0]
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

const QUAD_VERTS: [PbrVertex; 4] = [
    PbrVertex { local: [0.0, 0.0] },
    PbrVertex { local: [1.0, 0.0] },
    PbrVertex { local: [1.0, 1.0] },
    PbrVertex { local: [0.0, 1.0] },
];

const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

const PBR_VERT: &str = r#"#version 100
attribute vec2 a_local;
attribute vec4 i_rect;
attribute vec4 i_uv_rect;
attribute vec4 i_tint_ao;

uniform mat4 u_mvp;

varying vec2 v_uv;
varying vec2 v_world;
varying vec4 v_tint_ao;

void main() {
    vec2 world = i_rect.xy + a_local * i_rect.zw;
    v_world = world;
    v_uv = i_uv_rect.xy + a_local * i_uv_rect.zw;
    v_tint_ao = i_tint_ao;
    gl_Position = u_mvp * vec4(world, 0.0, 1.0);
}
"#;

const PBR_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_albedo;
uniform sampler2D u_normal;
uniform sampler2D u_orm;

uniform vec4 u_meta; // [time_sec, debug_mode, 0, 0]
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
varying vec2 v_world;
varying vec4 v_tint_ao;

const float PI = 3.14159265;

float distribution_ggx(float ndoth, float roughness) {
    float a = roughness * roughness;
    float a2 = a * a;
    float d = ndoth * ndoth * (a2 - 1.0) + 1.0;
    return a2 / max(PI * d * d, 0.0001);
}

float geometry_schlick_ggx(float ndotv, float roughness) {
    float r = roughness + 1.0;
    float k = (r * r) * 0.125;
    return ndotv / max(ndotv * (1.0 - k) + k, 0.0001);
}

vec3 fresnel_schlick(float cos_theta, vec3 f0) {
    return f0 + (1.0 - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

vec3 eval_light(
    vec3 ldir,
    vec3 radiance,
    vec3 n,
    vec3 v,
    vec3 albedo_lin,
    float roughness,
    float metallic,
    vec3 f0
) {
    float ndotl = max(dot(n, ldir), 0.0);
    if (ndotl <= 0.0) {
        return vec3(0.0);
    }
    float ndotv = max(dot(n, v), 0.001);
    vec3 h = normalize(v + ldir);
    float ndoth = max(dot(n, h), 0.0);
    float hdotv = max(dot(h, v), 0.0);

    float d = distribution_ggx(ndoth, roughness);
    float g = geometry_schlick_ggx(ndotv, roughness) * geometry_schlick_ggx(ndotl, roughness);
    vec3 f = fresnel_schlick(hdotv, f0);

    vec3 spec = (d * g * f) / max(4.0 * ndotv * ndotl, 0.001);
    vec3 kd = (vec3(1.0) - f) * (1.0 - metallic);
    return (kd * albedo_lin / PI + spec) * radiance * ndotl;
}

vec3 eval_point_light(
    vec4 lpos,
    vec4 lcol,
    vec3 frag_pos,
    vec3 n,
    vec3 v,
    vec3 albedo_lin,
    float roughness,
    float metallic,
    vec3 f0
) {
    if (lcol.w <= 0.001 || lpos.w <= 1.0) {
        return vec3(0.0);
    }
    vec3 delta = lpos.xyz - frag_pos;
    float dist = length(delta);
    if (dist >= lpos.w) {
        return vec3(0.0);
    }
    float t = clamp(1.0 - dist / lpos.w, 0.0, 1.0);
    float atten = t * t * (1.0 + 0.35 * t);
    vec3 ldir = delta / max(dist, 0.001);
    vec3 radiance = lcol.rgb * lcol.w * atten;
    return eval_light(ldir, radiance, n, v, albedo_lin, roughness, metallic, f0);
}

void main() {
    vec4 alb_s = texture2D(u_albedo, v_uv);
    if (alb_s.a < 0.02) {
        discard;
    }

    vec3 n_enc = texture2D(u_normal, v_uv).rgb;
    vec3 orm = texture2D(u_orm, v_uv).rgb;

    float mode = u_meta.y;
    if (mode > 0.5 && mode < 1.5) {
        gl_FragColor = vec4(alb_s.rgb * v_tint_ao.rgb, alb_s.a);
        return;
    } else if (mode >= 1.5 && mode < 2.5) {
        gl_FragColor = vec4(n_enc, alb_s.a);
        return;
    } else if (mode >= 2.5) {
        gl_FragColor = vec4(orm, alb_s.a);
        return;
    }

    vec3 albedo_lin = pow(alb_s.rgb * v_tint_ao.rgb, vec3(2.2));
    vec3 n = normalize(n_enc * 2.0 - 1.0);
    float ao = orm.r * v_tint_ao.a;
    float roughness = clamp(orm.g, 0.14, 1.0);
    float metallic = clamp(orm.b, 0.0, 1.0);

    vec3 v = vec3(0.0, 0.0, 1.0);
    vec3 f0 = mix(vec3(0.04), albedo_lin, metallic);
    vec3 frag_pos = vec3(v_world, 0.0);

    // Directional cavern sunlight (Y-down world: -Y points UP toward vaulted ceiling fissures)
    vec3 sun_dir = normalize(vec3(-0.34, -0.78, 0.52));
    vec3 sun_col = vec3(0.82, 0.96, 0.84) * 1.45;
    vec3 lo = eval_light(sun_dir, sun_col, n, v, albedo_lin, roughness, metallic, f0);

    // 5 dynamic point lights: Hero + 4 Silken Bell-Lanterns
    lo += eval_point_light(u_lpos0, u_lcol0, frag_pos, n, v, albedo_lin, roughness, metallic, f0);
    lo += eval_point_light(u_lpos1, u_lcol1, frag_pos, n, v, albedo_lin, roughness, metallic, f0);
    lo += eval_point_light(u_lpos2, u_lcol2, frag_pos, n, v, albedo_lin, roughness, metallic, f0);
    lo += eval_point_light(u_lpos3, u_lcol3, frag_pos, n, v, albedo_lin, roughness, metallic, f0);
    lo += eval_point_light(u_lpos4, u_lcol4, frag_pos, n, v, albedo_lin, roughness, metallic, f0);

    // Hemisphere cavern ambient (warm earthy damp floor bounce, cool misty teal-sage zenith)
    float hemi = clamp(-n.y * 0.5 + 0.5, 0.0, 1.0);
    vec3 amb_col = mix(vec3(0.08, 0.085, 0.065), vec3(0.18, 0.25, 0.22), hemi);
    vec3 ambient = amb_col * albedo_lin * ao * (1.0 - metallic * 0.45);
    // Subtle metallic environment reflection so forged-iron spikes & bronze clasps gleam
    vec3 env_refl = mix(vec3(0.08, 0.12, 0.14), vec3(0.38, 0.52, 0.46), pow(hemi, 2.0));
    ambient += env_refl * f0 * metallic * (1.0 - roughness) * ao * 1.15;

    vec3 color = ambient + lo;
    // Filmic-ish soft shoulder tone mapping + sRGB gamma encode
    color = color / (color + vec3(0.72));
    color = pow(max(color, vec3(0.0)), vec3(1.0 / 2.2));

    gl_FragColor = vec4(color, alb_s.a);
}
"#;

fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 16_777_215.0
}

fn smoothstep(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = smoothstep(x - xi as f32);
    let yf = smoothstep(y - yi as f32);
    let a = hash2(xi, yi, seed);
    let b = hash2(xi + 1, yi, seed);
    let c = hash2(xi, yi + 1, seed);
    let d = hash2(xi + 1, yi + 1, seed);
    let top = a + (b - a) * xf;
    let bot = c + (d - c) * xf;
    top + (bot - top) * yf
}

fn fbm(x: f32, y: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for oct in 0..4 {
        sum += value_noise(x * freq, y * freq, seed.wrapping_add(oct * 37)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.02;
    }
    sum / norm
}

struct SlotBuffer {
    albedo: Vec<[f32; 4]>,
    height: Vec<f32>,
    orm: Vec<[f32; 3]>, // [ao, roughness, metallic]
}

impl SlotBuffer {
    fn new() -> Self {
        let len = SLOT_SIZE * SLOT_SIZE;
        Self {
            albedo: vec![[0.0; 4]; len],
            height: vec![0.0; len],
            orm: vec![[1.0, 0.85, 0.0]; len],
        }
    }

    fn set(&mut self, x: usize, y: usize, alb: [f32; 4], h: f32, orm: [f32; 3]) {
        let i = y * SLOT_SIZE + x;
        self.albedo[i] = alb;
        self.height[i] = h;
        self.orm[i] = orm;
    }

    fn height_clamped(&self, x: isize, y: isize) -> f32 {
        let cx = x.clamp(0, SLOT_SIZE as isize - 1) as usize;
        let cy = y.clamp(0, SLOT_SIZE as isize - 1) as usize;
        self.height[cy * SLOT_SIZE + cx]
    }
}

fn gen_stone_slot(seed: u32, with_moss_cap: bool) -> SlotBuffer {
    let mut slot = SlotBuffer::new();
    let s = SLOT_SIZE as f32;
    for y in 0..SLOT_SIZE {
        let fy = y as f32 / s;
        for x in 0..SLOT_SIZE {
            let fx = x as f32 / s;

            let strata = fbm(fx * 3.8, fy * 10.5, seed);
            let grain = fbm(fx * 14.0, fy * 14.0, seed.wrapping_add(71));
            let micro = hash2(x as i32, y as i32, seed.wrapping_add(17)) * 0.06;

            // Carved stone block bevel
            let el = (fx * 12.0).min(1.0);
            let er = ((1.0 - fx) * 12.0).min(1.0);
            let et = (fy * 11.0).min(1.0);
            let eb = ((1.0 - fy) * 11.0).min(1.0);
            let bevel = el.min(er).min(et).min(eb);

            // Hairline rock fissures
            let crack_n =
                (fbm(fx * 6.5 + fy * 1.4, fy * 6.5 - fx * 0.8, seed.wrapping_add(109)) - 0.5).abs();
            let crack = if crack_n < 0.028 {
                (crack_n / 0.028).powf(0.6)
            } else {
                1.0
            };

            let mut height = (0.30 + strata * 0.28 + grain * 0.14 + micro) * (0.45 + 0.55 * bevel) * (0.35 + 0.65 * crack);
            let base_shade = 0.66 + strata * 0.34 + grain * 0.20;
            // Rich Silksong Mossgrotto earthy cavern soil & slate blend
            let earth_mix = strata.clamp(0.0, 1.0);
            let rock_r = 0.16 * (1.0 - earth_mix) + 0.25 * earth_mix;
            let rock_g = 0.19 * (1.0 - earth_mix) + 0.21 * earth_mix;
            let rock_b = 0.17 * (1.0 - earth_mix) + 0.17 * earth_mix;
            let mut r = (rock_r * base_shade).clamp(0.0, 1.0);
            let mut g = (rock_g * base_shade).clamp(0.0, 1.0);
            let mut b = (rock_b * base_shade).clamp(0.0, 1.0);

            // Subtle warm ochre mineral flecks for natural earthy grain
            let fleck = fbm(fx * 11.0 + 3.1, fy * 11.0 - 2.3, seed.wrapping_add(163));
            if fleck > 0.66 {
                let f_t = ((fleck - 0.66) / 0.24).clamp(0.0, 0.52);
                r = r * (1.0 - f_t) + 0.36 * f_t;
                g = g * (1.0 - f_t) + 0.29 * f_t;
                b = b * (1.0 - f_t) + 0.20 * f_t;
            }

            let mut ao = (0.48 + 0.52 * bevel) * (0.42 + 0.58 * crack);
            let mut rough = (0.80 + grain * 0.14 - micro).clamp(0.55, 0.96);
            let mut metal = 0.04;

            // Subtle damp moss flecks in stone crevices
            let patch = fbm(fx * 5.2, fy * 5.2, seed.wrapping_add(233));
            if patch > 0.62 {
                let m = ((patch - 0.62) / 0.30).clamp(0.0, 0.60);
                r = r * (1.0 - m) + 0.12 * m;
                g = g * (1.0 - m) + 0.33 * m;
                b = b * (1.0 - m) + 0.16 * m;
                rough = rough * (1.0 - m * 0.22);
            }

            // Lush velvety forest-emerald / sunlit-olive moss cap over rich loamy soil
            if with_moss_cap {
                let tendril = fbm(fx * 9.0, 0.4, seed.wrapping_add(317));
                let cap_depth = 0.18 + tendril * 0.25;
                if fy < cap_depth {
                    let soft = ((cap_depth - fy) / 0.08).clamp(0.0, 1.0);
                    let moss_n = fbm(fx * 20.0, fy * 18.0, seed.wrapping_add(409));
                    let sunlit = (1.0 - fy / cap_depth.max(0.01)).powf(0.85);
                    let mr = 0.13 + moss_n * 0.12 + sunlit * 0.17;
                    let mg = 0.34 + moss_n * 0.18 + sunlit * 0.26;
                    let mb = 0.13 + moss_n * 0.07 + sunlit * 0.08;

                    r = r * (1.0 - soft) + mr * soft;
                    g = g * (1.0 - soft) + mg * soft;
                    b = b * (1.0 - soft) + mb * soft;
                    height += soft * (0.30 + moss_n * 0.22);
                    rough = rough * (1.0 - soft) + (0.60 + moss_n * 0.18) * soft;
                    metal = 0.02;
                    ao = ao * (1.0 - soft) + (0.72 + sunlit * 0.28) * soft;
                } else if fy < cap_depth + 0.18 {
                    // Rich loamy dark earth layer right beneath overhanging moss lip
                    let loam_t = (1.0 - (fy - cap_depth) / 0.18).clamp(0.0, 1.0);
                    r = r * (1.0 - loam_t * 0.62) + 0.21 * (loam_t * 0.62);
                    g = g * (1.0 - loam_t * 0.62) + 0.16 * (loam_t * 0.62);
                    b = b * (1.0 - loam_t * 0.62) + 0.12 * (loam_t * 0.62);
                    if fy < cap_depth + 0.08 {
                        let shade_t = 1.0 - (fy - cap_depth) / 0.08;
                        ao *= 1.0 - shade_t * 0.45;
                    }
                }
            }

            slot.set(x, y, [r, g, b, 1.0], height.clamp(0.0, 1.0), [ao, rough, metal]);
        }
    }
    slot
}

fn gen_silk_platform_slot() -> SlotBuffer {
    let mut slot = SlotBuffer::new();
    let s = SLOT_SIZE as f32;
    for y in 0..SLOT_SIZE {
        let fy = y as f32 / s;
        for x in 0..SLOT_SIZE {
            let fx = x as f32 / s;
            let mut alb = [0.0; 4];
            let mut h = 0.0;
            let mut orm = [1.0, 0.5, 0.0];

            // Braided taut silk main cord
            let wave1 = (fx * 18.85).sin() * 0.03;
            let dist_main = (fy - (0.20 + wave1)).abs();
            if dist_main < 0.15 {
                let t = 1.0 - dist_main / 0.15;
                let braid = 0.85 + 0.15 * (fx * 44.0 + fy * 16.0).sin();
                alb = [0.88 * braid, 0.90 * braid, 0.86 * braid, t.powf(0.55)];
                h = 0.45 + t * 0.48 * braid;
                orm = [0.85 + 0.15 * t, 0.26, 0.18];
            }

            // Secondary rose-ivory tension cord
            let wave2 = (fx * 12.56 + 1.4).sin() * 0.04;
            let dist_sub = (fy - (0.44 + wave2)).abs();
            if dist_sub < 0.065 {
                let t = (1.0 - dist_sub / 0.065) * 0.82;
                if t > alb[3] {
                    alb = [0.92, 0.60, 0.66, t];
                    h = 0.40 + t * 0.35;
                    orm = [0.80, 0.30, 0.16];
                }
            }

            // Hanging faint silk wisps
            let wisp_n = hash2((x / 3) as i32, 9, 997);
            if wisp_n > 0.72 && fy > 0.28 && fy < 0.86 {
                let fade = (1.0 - (fy - 0.28) / 0.58) * 0.42;
                if fade > alb[3] {
                    alb = [0.76, 0.84, 0.78, fade];
                    h = 0.22;
                    orm = [0.70, 0.48, 0.05];
                }
            }

            // Wrought bronze metallic end clasps
            if (fx < 0.10 || fx > 0.90) && fy < 0.46 {
                let arch = 1.0 - ((fy - 0.22) / 0.24).abs().clamp(0.0, 1.0);
                alb = [0.46 + arch * 0.20, 0.38 + arch * 0.14, 0.26 + arch * 0.08, 1.0];
                h = 0.72 + arch * 0.26;
                orm = [0.88, 0.32, 0.86];
            }

            slot.set(x, y, alb, h, orm);
        }
    }
    slot
}

fn gen_spike_metal_slot() -> SlotBuffer {
    let mut slot = SlotBuffer::new();
    let s = SLOT_SIZE as f32;
    let blades = [(0.25f32, 0.07f32, 0.20f32), (0.75f32, 0.09f32, 0.20f32)];

    for y in 0..SLOT_SIZE {
        let fy = y as f32 / s;
        for x in 0..SLOT_SIZE {
            let fx = x as f32 / s;
            let mut alb = [0.0; 4];
            let mut h = 0.0;
            let mut orm = [1.0, 0.3, 0.9];

            for &(cx, tip_y, half_base) in &blades {
                if fy < tip_y {
                    continue;
                }
                let prog = (fy - tip_y) / (1.0 - tip_y);
                let half_w = half_base * prog.powf(1.20);
                let dx = fx - cx;
                if dx.abs() <= half_w {
                    let nx = dx / half_w.max(0.001); // -1..+1
                    let ridge = 1.0 - nx.abs(); // sharp central ridge
                    let grain = fbm(fx * 18.0, fy * 10.0, 555) * 0.08;

                    let mut r = 0.42 + grain;
                    let mut g = 0.45 + grain;
                    let mut b = 0.50 + grain;
                    let mut rough = (0.22 + (1.0 - ridge) * 0.14).clamp(0.16, 0.45);
                    let mut metal = 0.90;
                    let ao = 0.55 + 0.45 * ridge * (0.4 + 0.6 * (1.0 - prog * 0.45));

                    // Crimson-stained thorny tip
                    if prog < 0.34 {
                        let c = (1.0 - prog / 0.34).powf(0.8);
                        r = r * (1.0 - c) + 0.94 * c;
                        g = g * (1.0 - c) + 0.16 * c;
                        b = b * (1.0 - c) + 0.28 * c;
                        metal = metal * (1.0 - c) + 0.35 * c;
                        rough = rough * (1.0 - c) + 0.38 * c;
                    }

                    alb = [r.min(1.0), g.min(1.0), b.min(1.0), 1.0];
                    h = (0.25 + ridge * 0.72) * (1.0 - prog * 0.15);
                    orm = [ao, rough, metal];
                }
            }

            slot.set(x, y, alb, h, orm);
        }
    }
    slot
}

pub fn generate_pbr_atlas() -> PbrAtlasData {
    let slots = [
        gen_stone_slot(11, false),       // 0: stone A
        gen_stone_slot(23, false),       // 1: stone B
        gen_stone_slot(37, false),       // 2: stone C
        gen_stone_slot(53, false),       // 3: stone D
        gen_stone_slot(11, true),        // 4: moss-capped stone A
        gen_stone_slot(29, true),        // 5: moss-capped stone B
        gen_silk_platform_slot(),        // 6: woven silk catwalk
        gen_spike_metal_slot(),          // 7: forged-iron spikes
    ];

    let pixel_count = ATLAS_W * ATLAS_H;
    let mut albedo_rgba = vec![0u8; pixel_count * 4];
    let mut normal_rgba = vec![0u8; pixel_count * 4];
    let mut orm_rgba = vec![0u8; pixel_count * 4];

    for (slot_idx, slot) in slots.iter().enumerate() {
        let sx = (slot_idx % ATLAS_COLS) * SLOT_SIZE;
        let sy = (slot_idx / ATLAS_COLS) * SLOT_SIZE;
        let norm_strength = match slot_idx {
            7 => 4.2, // crisp forged-iron blade facets
            6 => 3.2, // braided silk relief
            _ => 3.4, // carved slate stone + moss overhang
        };

        for y in 0..SLOT_SIZE {
            for x in 0..SLOT_SIZE {
                let si = y * SLOT_SIZE + x;
                let di = ((sy + y) * ATLAS_W + (sx + x)) * 4;

                let alb = slot.albedo[si];
                albedo_rgba[di] = (alb[0].clamp(0.0, 1.0) * 255.0) as u8;
                albedo_rgba[di + 1] = (alb[1].clamp(0.0, 1.0) * 255.0) as u8;
                albedo_rgba[di + 2] = (alb[2].clamp(0.0, 1.0) * 255.0) as u8;
                albedo_rgba[di + 3] = (alb[3].clamp(0.0, 1.0) * 255.0) as u8;

                // 3x3 Sobel finite-difference tangent-space normal (Y-down aligned)
                let ix = x as isize;
                let iy = y as isize;
                let tl = slot.height_clamped(ix - 1, iy - 1);
                let tc = slot.height_clamped(ix, iy - 1);
                let tr = slot.height_clamped(ix + 1, iy - 1);
                let ml = slot.height_clamped(ix - 1, iy);
                let mr = slot.height_clamped(ix + 1, iy);
                let bl = slot.height_clamped(ix - 1, iy + 1);
                let bc = slot.height_clamped(ix, iy + 1);
                let br = slot.height_clamped(ix + 1, iy + 1);

                let dh_dx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
                let dh_dy = (bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr);
                let n = vec3(-dh_dx * norm_strength, -dh_dy * norm_strength, 1.0).normalize();

                normal_rgba[di] = ((n.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                normal_rgba[di + 1] = ((n.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                normal_rgba[di + 2] = ((n.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                normal_rgba[di + 3] = 255;

                let orm = slot.orm[si];
                orm_rgba[di] = (orm[0].clamp(0.0, 1.0) * 255.0) as u8;
                orm_rgba[di + 1] = (orm[1].clamp(0.0, 1.0) * 255.0) as u8;
                orm_rgba[di + 2] = (orm[2].clamp(0.0, 1.0) * 255.0) as u8;
                orm_rgba[di + 3] = 255;
            }
        }
    }

    PbrAtlasData {
        albedo_rgba,
        normal_rgba,
        orm_rgba,
    }
}

fn slot_uv_rect(slot_idx: usize) -> [f32; 4] {
    let sx = (slot_idx % ATLAS_COLS) * SLOT_SIZE;
    let sy = (slot_idx / ATLAS_COLS) * SLOT_SIZE;
    let pad_u = 0.5 / ATLAS_W as f32;
    let pad_v = 0.5 / ATLAS_H as f32;
    let u0 = sx as f32 / ATLAS_W as f32 + pad_u;
    let v0 = sy as f32 / ATLAS_H as f32 + pad_v;
    let uw = SLOT_SIZE as f32 / ATLAS_W as f32 - pad_u * 2.0;
    let vh = SLOT_SIZE as f32 / ATLAS_H as f32 - pad_v * 2.0;
    [u0, v0, uw, vh]
}

pub fn generate_pbr_tile_instances(grid: &TileGrid) -> Vec<PbrTileInstance> {
    let mut out = Vec::new();
    let ts = grid.tile_size;

    for r in 0..grid.rows {
        for c in 0..grid.cols {
            let kind = grid.tiles[r * grid.cols + c];
            if matches!(kind, TileKind::Empty | TileKind::Water) {
                continue;
            }
            let x = c as f32 * ts;
            let y = r as f32 * ts;

            match kind {
                TileKind::Empty | TileKind::Water => {}
                TileKind::Solid => {
                    let top_air = grid.get(c as isize, r as isize - 1) == TileKind::Empty;
                    let any_exposed = top_air
                        || grid.get(c as isize, r as isize + 1) != TileKind::Solid
                        || grid.get(c as isize - 1, r as isize) != TileKind::Solid
                        || grid.get(c as isize + 1, r as isize) != TileKind::Solid;

                    let slot = if top_air {
                        4 + ((c * 3 + r) % 2)
                    } else {
                        (c * 7 + r * 13) % 4
                    };
                    let interior_ao = if any_exposed { 1.0 } else { 0.62 };
                    let tint = if any_exposed { 1.0 } else { 0.80 };
                    out.push(PbrTileInstance {
                        rect: [x, y, ts, ts],
                        uv_rect: slot_uv_rect(slot),
                        tint_ao: [tint, tint, tint, interior_ao],
                    });
                }
                TileKind::OneWay => {
                    out.push(PbrTileInstance {
                        rect: [x, y - 2.0, ts, 24.0],
                        uv_rect: slot_uv_rect(6),
                        tint_ao: [1.0, 1.0, 1.0, 1.0],
                    });
                }
                TileKind::Spike => {
                    out.push(PbrTileInstance {
                        rect: [x, y, ts, ts],
                        uv_rect: slot_uv_rect(7),
                        tint_ao: [1.0, 1.0, 1.0, 1.0],
                    });
                }
            }
        }
    }
    out
}

pub struct PbrArenaRenderer {
    pipeline: Pipeline,
    bindings: Bindings,
    pub tile_count: usize,
    _textures: [TextureId; 3],
}

impl PbrArenaRenderer {
    pub fn new(grid: &TileGrid) -> Self {
        let atlas = generate_pbr_atlas();
        let instances = generate_pbr_tile_instances(grid);
        let tile_count = instances.len();

        let gl = unsafe { get_internal_gl() };
        let ctx = &mut *gl.quad_context;

        let mut upload = |bytes: &[u8]| {
            let id = ctx.new_texture_from_rgba8(ATLAS_W as u16, ATLAS_H as u16, bytes);
            ctx.texture_set_filter(id, FilterMode::Linear, MipmapFilterMode::None);
            id
        };
        let albedo_id = upload(&atlas.albedo_rgba);
        let normal_id = upload(&atlas.normal_rgba);
        let orm_id = upload(&atlas.orm_rgba);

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
        let inst_b = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&instances),
        );

        let bindings = Bindings {
            vertex_buffers: vec![vb, inst_b],
            index_buffer: ib,
            images: vec![albedo_id, normal_id, orm_id],
        };

        let shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: PBR_VERT,
                    fragment: PBR_FRAG,
                },
                ShaderMeta {
                    images: vec![
                        "u_albedo".to_string(),
                        "u_normal".to_string(),
                        "u_orm".to_string(),
                    ],
                    uniforms: UniformBlockLayout {
                        uniforms: vec![
                            UniformDesc::new("u_mvp", UniformType::Mat4),
                            UniformDesc::new("u_meta", UniformType::Float4),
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
            .expect("PBR shader failed to compile");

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
                VertexAttribute::with_buffer("i_uv_rect", VertexFormat::Float4, 1),
                VertexAttribute::with_buffer("i_tint_ao", VertexFormat::Float4, 1),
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
            tile_count,
            _textures: [albedo_id, normal_id, orm_id],
        }
    }

    /// Leak-free room swap: deletes old instance VBO and uploads the new room's tile instances.
    pub fn rebuild(&mut self, grid: &TileGrid) {
        let mut instances = generate_pbr_tile_instances(grid);
        let tile_count = instances.len();
        if instances.is_empty() {
            instances.push(PbrTileInstance {
                rect: [0.0, 0.0, 0.0, 0.0],
                uv_rect: [0.0, 0.0, 0.0, 0.0],
                tint_ao: [1.0, 1.0, 1.0, 1.0],
            });
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        let old_buf = self.bindings.vertex_buffers[1];
        ctx.delete_buffer(old_buf);
        self.bindings.vertex_buffers[1] = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&instances),
        );
        self.tile_count = tile_count;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        render_pass: Option<RenderPass>,
        mvp: Mat4,
        viewport: (i32, i32, i32, i32),
        time_sec: f32,
        debug_mode: u8,
        light_pos: &[[f32; 4]; 5],
        light_col: &[[f32; 4]; 5],
    ) {
        if self.tile_count == 0 {
            return;
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.begin_pass(render_pass, PassAction::Nothing);
        ctx.apply_viewport(viewport.0, viewport.1, viewport.2, viewport.3);
        ctx.apply_pipeline(&self.pipeline);
        ctx.apply_bindings(&self.bindings);
        let uniforms = PbrUniforms {
            u_mvp: mvp.to_cols_array(),
            u_meta: [time_sec, debug_mode as f32, 0.0, 0.0],
            u_lpos0: light_pos[0],
            u_lpos1: light_pos[1],
            u_lpos2: light_pos[2],
            u_lpos3: light_pos[3],
            u_lpos4: light_pos[4],
            u_lcol0: light_col[0],
            u_lcol1: light_col[1],
            u_lcol2: light_col[2],
            u_lcol3: light_col[3],
            u_lcol4: light_col[4],
        };
        ctx.apply_uniforms(UniformsSource::table(&uniforms));
        ctx.draw(0, QUAD_INDICES.len() as i32, self.tile_count as i32);
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::ldtk::LoadedLevel;

    #[test]
    fn pbr_atlas_generates_valid_normals_and_orm_ranges() {
        let atlas = generate_pbr_atlas();
        let expected = ATLAS_W * ATLAS_H * 4;
        assert_eq!(atlas.albedo_rgba.len(), expected);
        assert_eq!(atlas.normal_rgba.len(), expected);
        assert_eq!(atlas.orm_rgba.len(), expected);

        // Verify normals are unit length with positive Z
        for i in (0..expected).step_by(4) {
            let nx = atlas.normal_rgba[i] as f32 / 255.0 * 2.0 - 1.0;
            let ny = atlas.normal_rgba[i + 1] as f32 / 255.0 * 2.0 - 1.0;
            let nz = atlas.normal_rgba[i + 2] as f32 / 255.0 * 2.0 - 1.0;
            assert!(nz > 0.0, "normal Z must point outward");
            let len = (nx * nx + ny * ny + nz * nz).sqrt();
            assert!((len - 1.0).abs() < 0.08, "normal not normalized: {len}");
        }

        // Verify metallic spikes (slot 7) have significantly higher metallic value than stone (slot 0)
        let stone_idx = (32 * ATLAS_W + 32) * 4;
        let spike_idx = ((SLOT_SIZE + 44) * ATLAS_W + (3 * SLOT_SIZE + 16)) * 4;
        let stone_metal = atlas.orm_rgba[stone_idx + 2];
        let spike_metal = atlas.orm_rgba[spike_idx + 2];
        assert!(
            spike_metal > stone_metal + 120,
            "expected metallic spikes ({spike_metal}) >> stone ({stone_metal})"
        );
    }

    #[test]
    fn pbr_tile_instances_match_arena_and_skip_moss_under_spikes() {
        let lvl = LoadedLevel::load_gym();
        let non_empty = lvl
            .grid
            .tiles
            .iter()
            .filter(|&&k| !matches!(k, TileKind::Empty | TileKind::Water))
            .count();
        let instances = generate_pbr_tile_instances(&lvl.grid);
        assert_eq!(instances.len(), non_empty);

        let ts = lvl.grid.tile_size;
        let moss_v_start = 1.0 / 2.0; // row 1 of 4x2 atlas contains slots 4..7
        for inst in &instances {
            let c = (inst.rect[0] / ts).floor() as isize;
            let r = (inst.rect[1] / ts).round() as isize;
            if lvl.grid.get(c, r) == TileKind::Solid && lvl.grid.get(c, r - 1) == TileKind::Spike {
                assert!(
                    inst.uv_rect[1] < moss_v_start,
                    "solid tile under spike at ({c}, {r}) must use carved stone slot (row 0), not moss cap"
                );
            }
        }
    }
}
