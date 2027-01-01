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
    /// `[mask_8bit, wetness, tile_kind_id, depth_factor]`
    /// `tile_kind_id`: `0.0` organic world-space Solid stone, `1.0` OneWay silk, `2.0` Spike iron.
    pub mask_wet: [f32; 4],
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
attribute vec4 i_mask_wet;

uniform mat4 u_mvp;

varying vec2 v_uv;
varying vec2 v_world;
varying vec4 v_tint_ao;
varying vec4 v_mask_wet;
varying vec2 v_tile_pos;
varying float v_has_moss;

float has_bit(float mask, float bit_val) {
    return floor(mod(floor((mask + 0.5) / bit_val), 2.0));
}

void main() {
    float is_solid = step(i_mask_wet.z, 0.5);
    float top_air = has_bit(i_mask_wet.x, 1.0);
    float bot_air = has_bit(i_mask_wet.x, 2.0);
    float left_air = has_bit(i_mask_wet.x, 4.0);
    float right_air = has_bit(i_mask_wet.x, 8.0);

    float pad_l = left_air * 5.0 * is_solid;
    float pad_r = right_air * 5.0 * is_solid;
    float pad_t = top_air * 5.5 * is_solid;
    float pad_b = bot_air * 7.0 * is_solid;

    vec2 local_px = vec2(
        mix(-pad_l, i_rect.z + pad_r, a_local.x),
        mix(-pad_t, i_rect.w + pad_b, a_local.y)
    );
    vec2 world = i_rect.xy + local_px;
    v_world = world;
    v_tile_pos = local_px / max(i_rect.zw, vec2(1.0));
    v_uv = i_uv_rect.xy + a_local * i_uv_rect.zw;
    v_tint_ao = i_tint_ao;
    v_mask_wet = i_mask_wet;
    v_has_moss = step(0.45, i_uv_rect.y);
    gl_Position = u_mvp * vec4(world, 0.0, 1.0);
}
"#;

const PBR_FRAG: &str = r#"#version 100
precision mediump float;

uniform sampler2D u_albedo;
uniform sampler2D u_normal;
uniform sampler2D u_orm;

uniform vec4 u_meta; // [time_sec, debug_mode, biome_id, 0]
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
varying vec4 v_mask_wet;
varying vec2 v_tile_pos;
varying float v_has_moss;

const float PI = 3.14159265;

float has_bit(float mask, float bit_val) {
    return floor(mod(floor((mask + 0.5) / bit_val), 2.0));
}

float w_hash(vec2 p) {
    vec2 q = mod(p, 256.0);
    return fract(sin(dot(q, vec2(127.1, 311.7))) * 43758.5453);
}

float w_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = w_hash(i);
    float b = w_hash(i + vec2(1.0, 0.0));
    float c = w_hash(i + vec2(0.0, 1.0));
    float d = w_hash(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float w_fbm(vec2 p) {
    float v = 0.0;
    v += 0.55 * w_noise(p);
    v += 0.30 * w_noise(p * 2.07 + vec2(13.1, 7.4));
    v += 0.15 * w_noise(p * 4.13 + vec2(-5.2, 19.3));
    return v;
}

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
    float alpha = 1.0;
    vec3 albedo_srgb;
    vec3 n;
    float ao;
    float roughness;
    float metallic;
    float rim_boost = 0.0;
    vec3 rim_col = vec3(0.62, 0.90, 0.78);

    if (v_mask_wet.z < 0.5) {
        float mask = v_mask_wet.x;
        float top_air = has_bit(mask, 1.0);
        float bot_air = has_bit(mask, 2.0);
        float left_air = has_bit(mask, 4.0);
        float right_air = has_bit(mask, 8.0);
        float tl_air = has_bit(mask, 16.0);
        float tr_air = has_bit(mask, 32.0);
        float bl_air = has_bit(mask, 64.0);
        float br_air = has_bit(mask, 128.0);
        float biome = u_meta.z;

        vec2 tp = v_tile_pos;
        float edge_n = w_fbm(v_world * vec2(0.055, 0.045));
        float lip_n = w_noise(vec2(v_world.x * 0.09, 3.7));
        float stal_n = pow(max(w_noise(vec2(v_world.x * 0.14, 17.3)), 0.0), 1.8);

        float top_bound = top_air * (-(0.025 + lip_n * 0.055) - v_has_moss * (0.04 + lip_n * 0.04));
        float bot_bound = 1.0 + bot_air * (0.03 + stal_n * 0.14);
        float left_bound = left_air * (0.025 - edge_n * 0.095);
        float right_bound = 1.0 - right_air * (0.025 - edge_n * 0.095);

        if (tp.y < top_bound || tp.y > bot_bound || tp.x < left_bound || tp.x > right_bound) {
            discard;
        }

        float cr = 0.16 + (edge_n - 0.5) * 0.05;
        if (top_air > 0.5 && left_air > 0.5 && tp.x < cr && tp.y < cr) {
            if (length(tp - vec2(cr, cr)) > cr + 0.02) discard;
        }
        if (top_air > 0.5 && right_air > 0.5 && tp.x > 1.0 - cr && tp.y < cr) {
            if (length(tp - vec2(1.0 - cr, cr)) > cr + 0.02) discard;
        }
        if (bot_air > 0.5 && left_air > 0.5 && tp.x < cr && tp.y > 1.0 - cr) {
            if (length(tp - vec2(cr, 1.0 - cr)) > cr + 0.02) discard;
        }
        if (bot_air > 0.5 && right_air > 0.5 && tp.x > 1.0 - cr && tp.y > 1.0 - cr) {
            if (length(tp - vec2(1.0 - cr, 1.0 - cr)) > cr + 0.02) discard;
        }

        float s1 = w_fbm(v_world * vec2(0.015, 0.038));
        float s2 = w_fbm(v_world * 0.072 + vec2(4.2, -1.7));
        float crack_raw = abs(w_fbm(v_world * vec2(0.026, 0.022) + vec2(s1 * 0.85, -s1 * 0.45)) - 0.5);
        float crack_w = (biome >= 3.5) ? 0.042 : 0.030;
        float crack = smoothstep(0.004, crack_w, crack_raw);

        float strata_band = sin(v_world.y * 0.068 + s1 * 4.5) * 0.5 + 0.5;
        vec3 rock_lo;
        vec3 rock_hi;
        vec3 moss_lo;
        vec3 moss_hi;
        if (biome >= 1.5 && biome < 3.5) {
            rock_lo = vec3(0.24, 0.21, 0.16);
            rock_hi = vec3(0.40, 0.35, 0.26);
            moss_lo = vec3(0.20, 0.38, 0.15);
            moss_hi = vec3(0.44, 0.62, 0.24);
            rim_col = vec3(0.96, 0.84, 0.54);
        } else if (biome >= 3.5) {
            rock_lo = vec3(0.11, 0.12, 0.15);
            rock_hi = vec3(0.27, 0.26, 0.31);
            moss_lo = vec3(0.46, 0.44, 0.40);
            moss_hi = vec3(0.70, 0.67, 0.60);
            rim_col = vec3(0.78, 0.76, 0.86);
        } else {
            rock_lo = vec3(0.10, 0.13, 0.13);
            rock_hi = vec3(0.22, 0.24, 0.20);
            moss_lo = vec3(0.10, 0.31, 0.14);
            moss_hi = vec3(0.28, 0.58, 0.24);
            rim_col = vec3(0.56, 0.88, 0.72);
        }

        albedo_srgb = mix(rock_lo, rock_hi, clamp(s1 * 0.65 + s2 * 0.35 + strata_band * 0.15 - 0.1, 0.0, 1.0));
        albedo_srgb *= mix(0.32, 1.0, crack);
        roughness = clamp(0.78 + s2 * 0.16 - (1.0 - crack) * 0.12, 0.52, 0.96);
        metallic = 0.05;
        ao = mix(1.0, 0.44, v_mask_wet.w) * mix(0.46, 1.0, crack);

        if (top_air > 0.5 && v_has_moss > 0.5) {
            float cap_d = 0.18 + w_fbm(vec2(v_world.x * 0.055, 2.3)) * 0.28;
            if (tp.y < cap_d) {
                float mt = smoothstep(cap_d, cap_d - 0.10, tp.y);
                float sunlit = clamp(1.0 - tp.y / max(cap_d, 0.01), 0.0, 1.0);
                vec3 mcol = mix(moss_lo, moss_hi, sunlit * 0.75 + s2 * 0.25);
                albedo_srgb = mix(albedo_srgb, mcol, mt);
                roughness = mix(roughness, 0.62, mt);
                ao = mix(ao, 0.82 + sunlit * 0.18, mt);
            } else if (tp.y < cap_d + 0.14) {
                float sh = 1.0 - (tp.y - cap_d) / 0.14;
                ao *= (1.0 - sh * 0.42);
            }
        }

        float c_tl = (1.0 - top_air) * (1.0 - left_air) * tl_air * clamp(1.0 - length(tp) * 2.1, 0.0, 1.0);
        float c_tr = (1.0 - top_air) * (1.0 - right_air) * tr_air * clamp(1.0 - length(tp - vec2(1.0, 0.0)) * 2.1, 0.0, 1.0);
        float c_bl = (1.0 - bot_air) * (1.0 - left_air) * bl_air * clamp(1.0 - length(tp - vec2(0.0, 1.0)) * 2.1, 0.0, 1.0);
        float c_br = (1.0 - bot_air) * (1.0 - right_air) * br_air * clamp(1.0 - length(tp - vec2(1.0, 1.0)) * 2.1, 0.0, 1.0);
        ao *= (1.0 - max(max(c_tl, c_tr), max(c_bl, c_br)) * 0.48);

        if (bot_air > 0.5 && tp.y > 0.65) {
            ao *= (1.0 - smoothstep(0.65, 1.0, tp.y) * 0.36);
        }

        float wet = clamp(v_mask_wet.y * (0.65 + 0.55 * w_noise(v_world * 0.04)), 0.0, 1.0);
        albedo_srgb *= mix(1.0, 0.58, wet);
        roughness = mix(roughness, 0.19, wet);

        float nx_r = w_fbm((v_world + vec2(3.0, 0.0)) * vec2(0.055, 0.048));
        float ny_d = w_fbm((v_world + vec2(0.0, 3.0)) * vec2(0.055, 0.048));
        float base_n = w_fbm(v_world * vec2(0.055, 0.048));
        vec3 bevel = vec3(
            right_air * smoothstep(0.70, 1.0, tp.x) - left_air * smoothstep(0.30, 0.0, tp.x),
            bot_air * smoothstep(0.70, 1.0, tp.y) - top_air * smoothstep(0.28, 0.0, tp.y),
            0.0
        ) * 0.62;
        n = normalize(vec3((base_n - nx_r) * 4.2, (base_n - ny_d) * 4.2, 1.0) + bevel);

        rim_boost = max(
            top_air * smoothstep(0.24, 0.0, tp.y) * 0.42,
            max(left_air * smoothstep(0.20, 0.0, tp.x), right_air * smoothstep(0.80, 1.0, tp.x)) * 0.24
        );
    } else {
        vec4 alb_s = texture2D(u_albedo, v_uv);
        if (alb_s.a < 0.02) {
            discard;
        }
        albedo_srgb = alb_s.rgb * v_tint_ao.rgb;
        alpha = alb_s.a;
        vec3 n_enc = texture2D(u_normal, v_uv).rgb;
        vec3 orm = texture2D(u_orm, v_uv).rgb;
        n = normalize(n_enc * 2.0 - 1.0);
        ao = orm.r * v_tint_ao.a;
        roughness = clamp(orm.g, 0.14, 1.0);
        metallic = clamp(orm.b, 0.0, 1.0);
    }

    float mode = u_meta.y;
    if (mode > 0.5 && mode < 1.5) {
        gl_FragColor = vec4(albedo_srgb, alpha);
        return;
    } else if (mode >= 1.5 && mode < 2.5) {
        gl_FragColor = vec4(n * 0.5 + 0.5, alpha);
        return;
    } else if (mode >= 2.5) {
        gl_FragColor = vec4(ao, roughness, metallic, alpha);
        return;
    }

    vec3 albedo_lin = pow(clamp(albedo_srgb, 0.0, 1.0), vec3(2.2));
    vec3 v = vec3(0.0, 0.0, 1.0);
    vec3 f0 = mix(vec3(0.04), albedo_lin, metallic);
    vec3 frag_pos = vec3(v_world, 0.0);

    vec3 sun_dir = normalize(vec3(-0.34, -0.78, 0.52));
    vec3 sun_col = vec3(0.82, 0.96, 0.84) * 1.48;
    vec3 lo = eval_light(sun_dir, sun_col, n, v, albedo_lin, roughness, metallic, f0);

    lo += eval_point_light(u_lpos0, u_lcol0, frag_pos, n, v, albedo_lin, roughness, metallic, f0);
    lo += eval_point_light(u_lpos1, u_lcol1, frag_pos, n, v, albedo_lin, roughness, metallic, f0);
    lo += eval_point_light(u_lpos2, u_lcol2, frag_pos, n, v, albedo_lin, roughness, metallic, f0);
    lo += eval_point_light(u_lpos3, u_lcol3, frag_pos, n, v, albedo_lin, roughness, metallic, f0);
    lo += eval_point_light(u_lpos4, u_lcol4, frag_pos, n, v, albedo_lin, roughness, metallic, f0);

    float hemi = clamp(-n.y * 0.5 + 0.5, 0.0, 1.0);
    vec3 amb_col = mix(vec3(0.08, 0.085, 0.065), vec3(0.20, 0.28, 0.24), hemi);
    vec3 ambient = amb_col * albedo_lin * ao * (1.0 - metallic * 0.45);
    vec3 env_refl = mix(vec3(0.08, 0.12, 0.14), vec3(0.38, 0.52, 0.46), pow(hemi, 2.0));
    ambient += env_refl * f0 * metallic * (1.0 - roughness) * ao * 1.15;

    vec3 color = ambient + lo + rim_col * rim_boost * 0.26 * ao;
    color = color / (color + vec3(0.72));
    color = pow(max(color, vec3(0.0)), vec3(1.0 / 2.2));

    gl_FragColor = vec4(color, alpha);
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
                    let ci = c as isize;
                    let ri = r as isize;
                    let top_empty = grid.get(ci, ri - 1) == TileKind::Empty;
                    let top_air = grid.get(ci, ri - 1) != TileKind::Solid;
                    let bot_air = grid.get(ci, ri + 1) != TileKind::Solid;
                    let left_air = grid.get(ci - 1, ri) != TileKind::Solid;
                    let right_air = grid.get(ci + 1, ri) != TileKind::Solid;
                    let tl_air = grid.get(ci - 1, ri - 1) != TileKind::Solid;
                    let tr_air = grid.get(ci + 1, ri - 1) != TileKind::Solid;
                    let bl_air = grid.get(ci - 1, ri + 1) != TileKind::Solid;
                    let br_air = grid.get(ci + 1, ri + 1) != TileKind::Solid;

                    let mut mask = 0u32;
                    if top_air { mask |= 1; }
                    if bot_air { mask |= 2; }
                    if left_air { mask |= 4; }
                    if right_air { mask |= 8; }
                    if tl_air { mask |= 16; }
                    if tr_air { mask |= 32; }
                    if bl_air { mask |= 64; }
                    if br_air { mask |= 128; }

                    let mut wetness = 0.0f32;
                    for dr in -2isize..=2 {
                        for dc in -2isize..=2 {
                            if grid.get(ci + dc, ri + dr) == TileKind::Water {
                                let d = ((dc * dc + dr * dr) as f32).sqrt();
                                wetness = wetness.max((1.0 - d / 2.8).clamp(0.0, 1.0));
                            }
                        }
                    }

                    let any_exposed = top_air || bot_air || left_air || right_air;
                    let two_deep = !any_exposed
                        && grid.get(ci, ri - 2) == TileKind::Solid
                        && grid.get(ci, ri + 2) == TileKind::Solid
                        && grid.get(ci - 2, ri) == TileKind::Solid
                        && grid.get(ci + 2, ri) == TileKind::Solid;
                    let depth_factor = if any_exposed {
                        0.0
                    } else if two_deep {
                        1.0
                    } else {
                        0.5
                    };

                    let slot = if top_empty {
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
                        mask_wet: [mask as f32, wetness, 0.0, depth_factor],
                    });
                }
                TileKind::OneWay => {
                    out.push(PbrTileInstance {
                        rect: [x, y - 2.0, ts, 24.0],
                        uv_rect: slot_uv_rect(6),
                        tint_ao: [1.0, 1.0, 1.0, 1.0],
                        mask_wet: [0.0, 0.0, 1.0, 0.0],
                    });
                }
                TileKind::Spike => {
                    out.push(PbrTileInstance {
                        rect: [x, y, ts, ts],
                        uv_rect: slot_uv_rect(7),
                        tint_ao: [1.0, 1.0, 1.0, 1.0],
                        mask_wet: [0.0, 0.0, 2.0, 0.0],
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
                VertexAttribute::with_buffer("i_mask_wet", VertexFormat::Float4, 1),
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
                mask_wet: [0.0, 0.0, 0.0, 0.0],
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
        biome_id: usize,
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
            u_meta: [time_sec, debug_mode as f32, biome_id as f32, 0.0],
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

    #[test]
    fn pbr_auto_tiling_computes_exposed_masks_and_water_wetness() {
        let mut tiles = vec![TileKind::Empty; 10 * 6];
        for c in 0..10 {
            tiles[5 * 10 + c] = TileKind::Solid;
        }
        tiles[4 * 10 + 4] = TileKind::Solid;
        tiles[4 * 10 + 5] = TileKind::Water;
        let grid = TileGrid::new(10, 6, 40.0, tiles);
        let insts = generate_pbr_tile_instances(&grid);

        let ledge = insts.iter().find(|i| (i.rect[0] - 160.0).abs() < 0.1 && (i.rect[1] - 160.0).abs() < 0.1).unwrap();
        let mask = ledge.mask_wet[0] as u32;
        assert_ne!(mask & 1, 0, "top exposed bit must be set");
        assert_ne!(mask & 4, 0, "left exposed bit must be set");
        assert_ne!(mask & 8, 0, "right exposed bit must be set");
        assert_eq!(mask & 2, 0, "bottom touches floor row 5 so bot_air must be 0");
        assert!(ledge.mask_wet[1] > 0.5, "tile adjacent to water must have high wetness, got {}", ledge.mask_wet[1]);

        let dry = insts.iter().find(|i| (i.rect[0] - 0.0).abs() < 0.1 && (i.rect[1] - 200.0).abs() < 0.1).unwrap();
        assert_eq!(dry.mask_wet[1], 0.0, "far dry tile must have zero wetness");
    }
}
