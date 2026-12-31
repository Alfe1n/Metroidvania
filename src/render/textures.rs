use macroquad::prelude::*;

pub struct GameTextures {
    pub radial_glow: Texture2D,
    pub vignette: Texture2D,
}

fn make_texture(image: Image) -> Texture2D {
    let tex = Texture2D::from_image(&image);
    tex.set_filter(FilterMode::Linear);
    tex
}

fn build_radial_glow_image() -> Image {
    let size = 128u16;
    let mut img = Image::gen_image_color(size, size, BLANK);
    let c = (size as f32 - 1.0) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - c) / c;
            let dy = (y as f32 - c) / c;
            let d = (dx * dx + dy * dy).sqrt();
            if d < 1.0 {
                let falloff = (1.0 - d).powf(2.2);
                img.set_pixel(x as u32, y as u32, Color::new(1.0, 1.0, 1.0, falloff));
            }
        }
    }
    img
}

fn build_vignette_image() -> Image {
    let w = 256u16;
    let h = 144u16;
    let mut img = Image::gen_image_color(w, h, BLANK);
    for y in 0..h {
        let ny = (y as f32 / (h - 1) as f32) * 2.0 - 1.0;
        for x in 0..w {
            let nx = (x as f32 / (w - 1) as f32) * 2.0 - 1.0;
            let d = ((nx * nx) * 0.92 + (ny * ny) * 1.15).sqrt();
            let a = ((d - 0.55) / 0.95).clamp(0.0, 1.0).powf(1.8) * 0.68;
            img.set_pixel(x as u32, y as u32, Color::new(0.02, 0.04, 0.045, a));
        }
    }
    img
}

impl GameTextures {
    pub fn generate() -> Self {
        Self {
            radial_glow: make_texture(build_radial_glow_image()),
            vignette: make_texture(build_vignette_image()),
        }
    }
}
