use macroquad::miniquad::{
    Bindings, BlendFactor, BlendState, BlendValue, BufferLayout, BufferSource, BufferType,
    BufferUsage, Equation, PassAction, Pipeline, PipelineParams, RenderPass, ShaderMeta,
    ShaderSource, UniformBlockLayout, UniformDesc, UniformType, UniformsSource, VertexAttribute,
    VertexFormat,
};
use macroquad::prelude::*;

pub const MAX_CHAR_VERTS: usize = 6144;
pub const MAX_CHAR_INDICES: usize = 12288;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CharVertex {
    pub pos: [f32; 2],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    /// `[mat_id, ao, rough_bias, flash_white]`
    /// `mat_id`: `0` dark chitin metal, `1` weathered bone, `2` tattered woven cloth,
    /// `3` forged steel, `4` eye void / luminous silk thread.
    pub mat_ao: [f32; 4],
}

#[repr(C)]
struct CharPbrUniforms {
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

const CHAR_PBR_VERT: &str = r#"#version 100
attribute vec2 a_pos;
attribute vec3 a_normal;
attribute vec2 a_uv;
attribute vec4 a_color;
attribute vec4 a_mat_ao;

uniform mat4 u_mvp;

varying vec2 v_world;
varying vec3 v_normal;
varying vec2 v_uv;
varying vec4 v_color;
varying vec4 v_mat_ao;

void main() {
    v_world = a_pos;
    v_normal = a_normal;
    v_uv = a_uv;
    v_color = a_color;
    v_mat_ao = a_mat_ao;
    gl_Position = u_mvp * vec4(a_pos, 0.0, 1.0);
}
"#;

const CHAR_PBR_FRAG: &str = r#"#version 100
precision mediump float;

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

varying vec2 v_world;
varying vec3 v_normal;
varying vec2 v_uv;
varying vec4 v_color;
varying vec4 v_mat_ao;

const float PI = 3.14159265;

float d_ggx(float ndh, float rough) {
    float a = rough * rough;
    float a2 = a * a;
    float denom = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 0.0001);
}

float g_smith(float ndv, float ndl, float rough) {
    float r = rough + 1.0;
    float k = (r * r) * 0.125;
    float gv = ndv / max(ndv * (1.0 - k) + k, 0.0001);
    float gl = ndl / max(ndl * (1.0 - k) + k, 0.0001);
    return gv * gl;
}

vec3 f_schlick(float cos_t, vec3 f0) {
    return f0 + (1.0 - f0) * pow(clamp(1.0 - cos_t, 0.0, 1.0), 5.0);
}

vec3 eval_point_light(
    vec2 wpos,
    vec3 n,
    vec3 v,
    vec3 albedo,
    float rough,
    float metal,
    vec3 f0,
    vec4 lpos,
    vec4 lcol
) {
    if (lcol.w <= 0.01) {
        return vec3(0.0);
    }
    vec3 to_l = vec3(lpos.xy - wpos, lpos.z);
    float dist = length(to_l);
    if (dist >= lpos.w) {
        return vec3(0.0);
    }
    vec3 l = to_l / max(dist, 0.001);
    float ndl = max(dot(n, l), 0.0);
    if (ndl <= 0.0001) {
        return vec3(0.0);
    }
    float ndv = max(dot(n, v), 0.001);
    vec3 h = normalize(l + v);
    float ndh = max(dot(n, h), 0.0);
    float hdv = max(dot(h, v), 0.0);

    float norm_d = clamp(1.0 - dist / lpos.w, 0.0, 1.0);
    float att = norm_d * norm_d * lcol.w * 0.85;

    float d = d_ggx(ndh, rough);
    float g = g_smith(ndv, ndl, rough);
    vec3 f = f_schlick(hdv, f0);
    vec3 spec = (d * g * f) / max(4.0 * ndv * ndl, 0.001);
    vec3 kd = (vec3(1.0) - f) * (1.0 - metal);
    return (kd * albedo / PI + spec) * lcol.rgb * att * ndl;
}

void main() {
    float mat_id = v_mat_ao.x;
    float ao = clamp(v_mat_ao.y, 0.15, 1.0);
    float rough_bias = v_mat_ao.z;
    float flash = v_mat_ao.w;

    vec3 n = normalize(v_normal);
    vec3 albedo = v_color.rgb;
    float alpha = v_color.a;
    float metal = 0.0;
    float rough = 0.65;
    float rim_strength = 0.45;
    vec3 rim_tint = vec3(0.56, 0.88, 0.80);

    if (mat_id < 0.5) {
        // Material 0: Dark Chitin / Obsidian Metal armor
        metal = 0.78;
        rough = 0.26;
        float groove = sin(v_uv.y * 28.0 + sin(v_uv.x * 7.0) * 0.6);
        float plate = smoothstep(0.75, 0.98, groove);
        albedo *= (0.86 + 0.22 * smoothstep(-0.2, 0.9, sin(v_uv.y * 14.0)));
        albedo *= (1.0 - plate * 0.34);
        n = normalize(n + vec3(0.0, cos(v_uv.y * 28.0) * 0.22, 0.0));
        rim_strength = 0.88;
        rim_tint = vec3(0.62, 0.88, 0.86);
    } else if (mat_id < 1.5) {
        // Material 1: Weathered Cracked Bone Mask & Horns
        metal = 0.04;
        rough = 0.56;
        float grain = sin(v_uv.x * 24.0 + v_uv.y * 11.0) * 0.5 + 0.5;
        albedo *= (0.91 + grain * 0.10);
        // Fine hairline bone fissures / patina cracks along upper mask & horns
        float c1 = abs(sin((v_uv.x * 5.2 + v_uv.y * 3.8 + sin(v_uv.y * 14.0) * 0.16) * 3.14));
        float c2 = abs(sin((v_uv.x * 3.1 - v_uv.y * 6.4 + cos(v_uv.x * 12.0) * 0.14) * 3.14));
        float crack_mask = (1.0 - smoothstep(0.02, 0.085, c1)) * smoothstep(0.22, 0.75, v_uv.y)
                         + (1.0 - smoothstep(0.015, 0.06, c2)) * smoothstep(0.42, 0.88, v_uv.y) * 0.75;
        crack_mask = clamp(crack_mask, 0.0, 1.0);
        albedo = mix(albedo, vec3(0.22, 0.17, 0.13), crack_mask * 0.78);
        ao *= (1.0 - crack_mask * 0.35);
        rough = mix(rough, 0.85, crack_mask);
        rim_strength = 0.50;
        rim_tint = vec3(0.95, 0.90, 0.78);
    } else if (mat_id < 2.5) {
        // Material 2: Tattered Woven Crimson Cloak & Neck Cowl
        metal = 0.0;
        rough = 0.86;
        float warp = sin(v_uv.x * 78.0);
        float weft = sin(v_uv.y * 96.0);
        float weave = (warp * weft) * 0.5 + 0.5;
        albedo *= (0.82 + weave * 0.24);
        n = normalize(n + vec3(warp * 0.09, weft * 0.09, 0.0));
        // Organic multi-frequency tattered hem tear (no uniform comb teeth)
        if (rough_bias > 0.25) {
            float jag = sin(v_uv.x * 19.0 + 0.7) * 0.11
                      + sin(v_uv.x * 37.0 - 1.4) * 0.065
                      + cos(v_uv.x * 61.0 + v_uv.y * 5.0) * 0.035;
            float edge_v = v_uv.y + jag;
            if (edge_v > 0.88) {
                discard;
            }
            if (edge_v > 0.72) {
                albedo *= 0.78;
                alpha *= clamp((0.90 - edge_v) * 6.5, 0.0, 1.0);
                if (alpha < 0.15) {
                    discard;
                }
            }
        }
        rim_strength = 0.42;
        rim_tint = vec3(0.98, 0.56, 0.58);
    } else if (mat_id < 3.5) {
        // Material 3: Forged Steel Needle (sharp metallic bevels)
        metal = 0.94;
        rough = 0.18;
        float grain = sin(v_uv.y * 42.0 + v_uv.x * 18.0) * 0.5 + 0.5;
        albedo *= (0.90 + grain * 0.16);
        float spine = 1.0 - smoothstep(0.0, 0.16, abs(v_uv.x - 0.5));
        albedo = mix(albedo, vec3(0.98, 0.99, 1.0), spine * 0.35);
        rim_strength = 0.65;
        rim_tint = vec3(0.92, 0.96, 1.0);
    } else {
        // Material 4: Deep Obsidian Eye Socket Void OR Luminous Silk Thread
        if (v_color.r < 0.15) {
            albedo = vec3(0.015, 0.018, 0.024);
            metal = 0.0;
            rough = 0.95;
            ao = 0.25;
            rim_strength = 0.08;
        } else {
            // Glowing silk thread streaming from ring pommel
            gl_FragColor = vec4(mix(v_color.rgb * 1.15, vec3(1.0), flash), alpha);
            return;
        }
    }

    rough = clamp(rough + rough_bias * 0.08, 0.12, 0.98);

    // Live PBR Channel Inspector support (F1 -> PBR View)
    if (u_meta.y > 0.5 && u_meta.y < 1.5) {
        gl_FragColor = vec4(albedo, alpha);
        return;
    } else if (u_meta.y >= 1.5 && u_meta.y < 2.5) {
        gl_FragColor = vec4(n * 0.5 + 0.5, alpha);
        return;
    } else if (u_meta.y >= 2.5) {
        gl_FragColor = vec4(ao, rough, metal, alpha);
        return;
    }

    vec3 v = vec3(0.0, 0.0, 1.0);
    vec3 f0 = mix(vec3(0.04), albedo, metal);

    // Directional cavern skylight from upper-left fissures (matches volumetric god-rays)
    vec3 sun_dir = normalize(vec3(-0.34, -0.78, 0.52));
    float ndl = max(dot(n, sun_dir), 0.0);
    float ndv = max(dot(n, v), 0.001);
    vec3 h = normalize(sun_dir + v);
    float ndh = max(dot(n, h), 0.0);
    float d = d_ggx(ndh, rough);
    float g = g_smith(ndv, ndl, rough);
    vec3 f = f_schlick(max(dot(h, v), 0.0), f0);
    vec3 sun_spec = (d * g * f) / max(4.0 * ndv * ndl, 0.001);
    vec3 sun_kd = (vec3(1.0) - f) * (1.0 - metal);
    vec3 direct = (sun_kd * albedo / PI + sun_spec) * vec3(0.76, 0.94, 0.88) * ndl * 1.45;

    // 5 dynamic point lights (Hero, 4 nearest Bell-Lanterns / active CombatLight)
    direct += eval_point_light(v_world, n, v, albedo, rough, metal, f0, u_lpos0, u_lcol0) * 0.42;
    direct += eval_point_light(v_world, n, v, albedo, rough, metal, f0, u_lpos1, u_lcol1);
    direct += eval_point_light(v_world, n, v, albedo, rough, metal, f0, u_lpos2, u_lcol2);
    direct += eval_point_light(v_world, n, v, albedo, rough, metal, f0, u_lpos3, u_lcol3);
    direct += eval_point_light(v_world, n, v, albedo, rough, metal, f0, u_lpos4, u_lcol4);

    // Hemisphere cavern ambient + subtle Fresnel silhouette rim so dark chitin reads sharply
    vec3 sky_amb = vec3(0.20, 0.34, 0.32);
    vec3 gnd_amb = vec3(0.11, 0.14, 0.12);
    vec3 amb_col = mix(gnd_amb, sky_amb, clamp(-n.y * 0.5 + 0.5, 0.0, 1.0));
    vec3 ambient = albedo * amb_col * ao * (1.15 - metal * 0.42);
    vec3 refl_env = mix(vec3(0.10, 0.18, 0.19), vec3(0.42, 0.56, 0.52), clamp(n.z * 0.5 + 0.5, 0.0, 1.0));
    ambient += f_schlick(ndv, f0) * refl_env * (1.0 - rough * 0.65) * ao;

    float fresnel = pow(clamp(1.0 - max(n.z, 0.0), 0.0, 1.0), 2.3);
    vec3 rim = rim_tint * fresnel * rim_strength * ao;

    vec3 color = ambient + direct + rim;
    // Gentle filmic shoulder keeps bone & forged steel highlights clean
    color = color / (color + vec3(0.85)) * 1.65;
    color = mix(color, vec3(1.0, 0.98, 0.96), clamp(flash, 0.0, 1.0));

    gl_FragColor = vec4(clamp(color, 0.0, 1.0), alpha);
}
"#;

/// Reusable zero-allocation mesh builder for the Silk Knight PBR silhouette.
pub struct CharMeshBuilder {
    pub verts: Vec<CharVertex>,
    pub indices: Vec<u16>,
}

impl CharMeshBuilder {
    pub fn new() -> Self {
        Self {
            verts: Vec::with_capacity(MAX_CHAR_VERTS),
            indices: Vec::with_capacity(MAX_CHAR_INDICES),
        }
    }

    pub fn clear(&mut self) {
        self.verts.clear();
        self.indices.clear();
    }

    pub fn push_vert(&mut self, v: CharVertex) -> Option<u16> {
        if self.verts.len() >= MAX_CHAR_VERTS {
            return None;
        }
        let idx = self.verts.len() as u16;
        self.verts.push(v);
        Some(idx)
    }

    pub fn push_tri(&mut self, v0: CharVertex, v1: CharVertex, v2: CharVertex) {
        if self.verts.len() + 3 > MAX_CHAR_VERTS || self.indices.len() + 3 > MAX_CHAR_INDICES {
            return;
        }
        let base = self.verts.len() as u16;
        self.verts.push(v0);
        self.verts.push(v1);
        self.verts.push(v2);
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    pub fn push_quad(&mut self, v0: CharVertex, v1: CharVertex, v2: CharVertex, v3: CharVertex) {
        if self.verts.len() + 4 > MAX_CHAR_VERTS || self.indices.len() + 6 > MAX_CHAR_INDICES {
            return;
        }
        let base = self.verts.len() as u16;
        self.verts.push(v0);
        self.verts.push(v1);
        self.verts.push(v2);
        self.verts.push(v3);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// 3-strip cylindrical shaded armor/chitin limb segment producing crisp 3D metallic highlights.
    #[allow(clippy::too_many_arguments)]
    pub fn push_beveled_limb(
        &mut self,
        a: Vec2,
        b: Vec2,
        r_start: f32,
        r_end: f32,
        albedo: [f32; 4],
        mat_id: f32,
        ao: f32,
        flash: f32,
    ) {
        let dir = (b - a).normalize_or_zero();
        let perp = vec2(-dir.y, dir.x);
        let nl = [-perp.x * 0.82, -perp.y * 0.82, 0.57];
        let nc = [0.0, 0.0, 1.0];
        let nr = [perp.x * 0.82, perp.y * 0.82, 0.57];

        let mk = |p: Vec2, n: [f32; 3], u: f32, v: f32| CharVertex {
            pos: [p.x, p.y],
            normal: n,
            uv: [u, v],
            color: albedo,
            mat_ao: [mat_id, ao, 0.0, flash],
        };

        let al = a - perp * r_start;
        let ar = a + perp * r_start;
        let bl = b - perp * r_end;
        let br = b + perp * r_end;

        self.push_quad(mk(al, nl, 0.0, 0.0), mk(a, nc, 0.5, 0.0), mk(b, nc, 0.5, 1.0), mk(bl, nl, 0.0, 1.0));
        self.push_quad(mk(a, nc, 0.5, 0.0), mk(ar, nr, 1.0, 0.0), mk(br, nr, 1.0, 1.0), mk(b, nc, 0.5, 1.0));
    }

    /// Diamond cross-section forged steel blade with opposing upper/lower bevel normals.
    #[allow(clippy::too_many_arguments)]
    pub fn push_beveled_blade(
        &mut self,
        base: Vec2,
        tip: Vec2,
        half_w_base: f32,
        half_w_tip: f32,
        albedo: [f32; 4],
        mat_id: f32,
        ao: f32,
        flash: f32,
    ) {
        let dir = (tip - base).normalize_or_zero();
        let perp = vec2(-dir.y, dir.x);
        let n_up = [-perp.x * 0.72, -perp.y * 0.72, 0.69];
        let n_dn = [perp.x * 0.72, perp.y * 0.72, 0.69];
        let n_mid = [0.0, 0.0, 1.0];

        let mk = |p: Vec2, n: [f32; 3], u: f32, v: f32| CharVertex {
            pos: [p.x, p.y],
            normal: n,
            uv: [u, v],
            color: albedo,
            mat_ao: [mat_id, ao, 0.0, flash],
        };

        let bu = base - perp * half_w_base;
        let bd = base + perp * half_w_base;
        let tu = tip - perp * half_w_tip;
        let td = tip + perp * half_w_tip;

        self.push_quad(mk(bu, n_up, 0.0, 0.0), mk(base, n_mid, 0.5, 0.0), mk(tip, n_mid, 0.5, 1.0), mk(tu, n_up, 0.0, 1.0));
        self.push_quad(mk(base, n_mid, 0.5, 0.0), mk(bd, n_dn, 1.0, 0.0), mk(td, n_dn, 1.0, 1.0), mk(tip, n_mid, 0.5, 1.0));
    }

    /// Smooth curved spline horn with cylindrical bone normals & hairline crack UVs.
    pub fn push_tapered_horn(
        &mut self,
        pts: &[Vec2],
        radii: &[f32],
        albedo: [f32; 4],
        mat_id: f32,
        ao: f32,
        flash: f32,
    ) {
        let len = pts.len().min(radii.len());
        if len < 2 {
            return;
        }
        for i in 0..len - 1 {
            let v0 = i as f32 / (len - 1) as f32;
            let v1 = (i + 1) as f32 / (len - 1) as f32;
            let a = pts[i];
            let b = pts[i + 1];
            let dir = (b - a).normalize_or_zero();
            let perp = vec2(-dir.y, dir.x);
            let nl = [-perp.x * 0.78, -perp.y * 0.78, 0.62];
            let nc = [0.0, 0.0, 1.0];
            let nr = [perp.x * 0.78, perp.y * 0.78, 0.62];
            let r0 = radii[i];
            let r1 = radii[i + 1];
            let mk = |p: Vec2, n: [f32; 3], u: f32, v: f32| CharVertex {
                pos: [p.x, p.y],
                normal: n,
                uv: [u, v],
                color: albedo,
                mat_ao: [mat_id, ao, 0.0, flash],
            };
            self.push_quad(
                mk(a - perp * r0, nl, 0.0, v0),
                mk(a, nc, 0.5, v0),
                mk(b, nc, 0.5, v1),
                mk(b - perp * r1, nl, 0.0, v1),
            );
            self.push_quad(
                mk(a, nc, 0.5, v0),
                mk(a + perp * r0, nr, 1.0, v0),
                mk(b + perp * r1, nr, 1.0, v1),
                mk(b, nc, 0.5, v1),
            );
        }
    }

    /// Multi-segment draped cloth strip with sinusoidal fold shading and tattered hem discard flag.
    pub fn push_cloth_strip(
        &mut self,
        left: &[Vec2],
        right: &[Vec2],
        albedo: [f32; 4],
        ao: f32,
        flash: f32,
        frayed: bool,
    ) {
        let len = left.len().min(right.len());
        if len < 2 {
            return;
        }
        let fray_flag = if frayed { 1.0 } else { 0.0 };
        for i in 0..len - 1 {
            let v0 = i as f32 / (len - 1) as f32;
            let v1 = (i + 1) as f32 / (len - 1) as f32;
            let fold0 = (v0 * 11.5).sin() * 0.42;
            let fold1 = (v1 * 11.5).sin() * 0.42;
            let n0l = [-0.28 + fold0, -0.10, 0.92];
            let n0r = [0.28 - fold0, 0.14, 0.92];
            let n1l = [-0.28 + fold1, -0.10, 0.92];
            let n1r = [0.28 - fold1, 0.14, 0.92];
            let mk = |p: Vec2, n: [f32; 3], u: f32, v: f32, a_mul: f32| CharVertex {
                pos: [p.x, p.y],
                normal: n,
                uv: [u, v],
                color: [albedo[0] * a_mul, albedo[1] * a_mul, albedo[2] * a_mul, albedo[3]],
                mat_ao: [2.0, ao, fray_flag, flash],
            };
            let m0 = (left[i] + right[i]) * 0.5;
            let m1 = (left[i + 1] + right[i + 1]) * 0.5;
            self.push_quad(
                mk(left[i], n0l, 0.0, v0, 1.04),
                mk(m0, [0.0, fold0 * 0.4, 0.96], 0.5, v0, 0.95),
                mk(m1, [0.0, fold1 * 0.4, 0.96], 0.5, v1, 0.92),
                mk(left[i + 1], n1l, 0.0, v1, 0.98),
            );
            self.push_quad(
                mk(m0, [0.0, fold0 * 0.4, 0.96], 0.5, v0, 0.95),
                mk(right[i], n0r, 1.0, v0, 0.72),
                mk(right[i + 1], n1r, 1.0, v1, 0.68),
                mk(m1, [0.0, fold1 * 0.4, 0.96], 0.5, v1, 0.92),
            );
        }
    }

    pub fn push_disc(
        &mut self,
        center: Vec2,
        rx: f32,
        ry: f32,
        segs: usize,
        albedo: [f32; 4],
        mat_id: f32,
        ao: f32,
        flash: f32,
    ) {
        if segs < 3 {
            return;
        }
        let Some(c_idx) = self.push_vert(CharVertex {
            pos: [center.x, center.y],
            normal: [0.0, 0.0, 1.0],
            uv: [0.5, 0.5],
            color: albedo,
            mat_ao: [mat_id, ao, 0.0, flash],
        }) else {
            return;
        };
        let start = self.verts.len() as u16;
        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let dx = a.cos();
            let dy = a.sin();
            if self
                .push_vert(CharVertex {
                    pos: [center.x + dx * rx, center.y + dy * ry],
                    normal: [dx * 0.72, dy * 0.72, 0.69],
                    uv: [0.5 + dx * 0.48, 0.5 + dy * 0.48],
                    color: albedo,
                    mat_ao: [mat_id, ao, 0.0, flash],
                })
                .is_none()
            {
                return;
            }
        }
        for i in 0..segs as u16 {
            if self.indices.len() + 3 > MAX_CHAR_INDICES {
                return;
            }
            self.indices.extend_from_slice(&[c_idx, start + i, start + i + 1]);
        }
    }
}

pub struct CharacterPbrRenderer {
    pipeline: Pipeline,
    bindings: Bindings,
    pub mesh: CharMeshBuilder,
}

impl CharacterPbrRenderer {
    pub fn new() -> Self {
        let gl = unsafe { get_internal_gl() };
        let ctx = &mut *gl.quad_context;

        let vb = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Stream,
            BufferSource::empty::<CharVertex>(MAX_CHAR_VERTS),
        );
        let ib = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Stream,
            BufferSource::empty::<u16>(MAX_CHAR_INDICES),
        );

        let shader = ctx
            .new_shader(
                ShaderSource::Glsl {
                    vertex: CHAR_PBR_VERT,
                    fragment: CHAR_PBR_FRAG,
                },
                ShaderMeta {
                    images: vec![],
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
            .expect("character PBR shader failed to compile");

        let pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("a_pos", VertexFormat::Float2),
                VertexAttribute::new("a_normal", VertexFormat::Float3),
                VertexAttribute::new("a_uv", VertexFormat::Float2),
                VertexAttribute::new("a_color", VertexFormat::Float4),
                VertexAttribute::new("a_mat_ao", VertexFormat::Float4),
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

        let bindings = Bindings {
            vertex_buffers: vec![vb],
            index_buffer: ib,
            images: vec![],
        };

        Self {
            pipeline,
            bindings,
            mesh: CharMeshBuilder::new(),
        }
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
        if self.mesh.indices.is_empty() {
            return;
        }
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = &mut *gl.quad_context;
        ctx.buffer_update(
            self.bindings.vertex_buffers[0],
            BufferSource::slice(&self.mesh.verts),
        );
        ctx.buffer_update(
            self.bindings.index_buffer,
            BufferSource::slice(&self.mesh.indices),
        );
        ctx.begin_pass(render_pass, PassAction::Nothing);
        ctx.apply_viewport(viewport.0, viewport.1, viewport.2, viewport.3);
        ctx.apply_pipeline(&self.pipeline);
        ctx.apply_bindings(&self.bindings);
        ctx.apply_uniforms(UniformsSource::table(&CharPbrUniforms {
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
        }));
        ctx.draw(0, self.mesh.indices.len() as i32, 1);
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn char_mesh_builder_produces_valid_normals_within_budget() {
        let mut mb = CharMeshBuilder::new();
        mb.push_beveled_limb(
            vec2(0.0, 0.0),
            vec2(10.0, 20.0),
            3.5,
            2.5,
            [0.2, 0.22, 0.26, 1.0],
            0.0,
            1.0,
            0.0,
        );
        mb.push_beveled_blade(
            vec2(10.0, 20.0),
            vec2(48.0, 12.0),
            3.0,
            0.4,
            [0.82, 0.86, 0.92, 1.0],
            3.0,
            1.0,
            0.0,
        );
        assert!(mb.verts.len() > 0 && mb.verts.len() <= MAX_CHAR_VERTS);
        assert!(mb.indices.len() > 0 && mb.indices.len() <= MAX_CHAR_INDICES);
        for v in &mb.verts {
            let n = Vec3::from_array(v.normal);
            assert!(n.is_finite());
            assert!((n.length() - 1.0).abs() < 0.05, "normal not normalized: {}", n.length());
            assert!(n.z > 0.0, "normal must face camera");
        }
    }
}
