use crate::logo::{Corner, Logo, V};
use eframe::egui::epaint::Hsva;
use eframe::egui::{Color32, ColorImage};

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn mix(a: V, b: V, t: f32) -> V {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

fn scale(a: V, k: f32) -> V {
    a.map(|x| x * k)
}

const EYE: V = [0.0, 1.15, -4.3];
const HALF: V = [0.95, 0.95, 0.32];
const TALL: f32 = 1.0;

fn spin(v: V, angle: f32) -> V {
    let (s, c) = angle.sin_cos();
    [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s]
}

fn hit(from: V, dir: V) -> Option<(f32, usize, V)> {
    let (mut near, mut far, mut axis) = (f32::MIN, f32::MAX, 0);
    for i in 0..3 {
        let inv = 1.0 / if dir[i].abs() < 1e-6 { 1e-6 } else { dir[i] };
        let (a, b) = ((-HALF[i] - from[i]) * inv, (HALF[i] - from[i]) * inv);
        let (a, b) = (a.min(b), a.max(b));
        if a > near {
            (near, axis) = (a, i);
        }
        far = far.min(b);
    }
    (near > 0.0 && near < far).then(|| (near, axis, std::array::from_fn(|i| from[i] + dir[i] * near)))
}

fn ray(x: f32, y: f32, angle: f32, smooth: bool) -> V {
    let len = (x * x + y * y + 3.2f32).sqrt();
    let dir = [x / len, (y - 0.12) / len, 1.79 / len];
    let from = [EYE[0], EYE[1] - TALL, EYE[2]];
    let (o, d) = (spin(from, angle), spin(dir, angle));
    if let Some((_, axis, at)) = hit(o, d) {
        let mut normal = [0.0; 3];
        normal[axis] = if o[axis] > 0.0 { 1.0 } else { -1.0 };
        let sun = spin([0.45, 0.72, -0.53], angle);
        let shade = 0.34 + 0.66 * dot(normal, sun).max(0.0);
        let face = if axis == 2 {
            let r = (at[0] * at[0] + at[1] * at[1]).sqrt();
            let ring = (0.34..0.46).contains(&r) || (0.62..0.74).contains(&r) || r < 0.16;
            if ring { [0.93, 0.97, 0.86] } else { [0.42, 0.70, 0.08] }
        } else {
            [0.36, 0.60, 0.07]
        };
        return scale(face, shade);
    }
    if dir[1] < -0.004 {
        let t = -EYE[1] / dir[1];
        let (gx, gz) = (dir[0] * t, EYE[2] + dir[2] * t);
        let odd = ((gx * 1.4).floor() + (gz * 1.4).floor()) as i32 & 1 == 1;
        let (a, b) = ([0.60, 0.62, 0.66], [0.30, 0.32, 0.36]);
        let tile = if odd { a } else { b };
        let far = ((t - 9.0) / 22.0).clamp(0.0, 1.0);
        let tile = if smooth { mix(tile, mix(a, b, 0.5), far) } else { tile };
        let under = (gx * gx + gz * gz).sqrt();
        let tile = scale(tile, 0.55 + 0.45 * (under / 1.5).clamp(0.0, 1.0));
        return mix(tile, [0.70, 0.76, 0.86], (t - 10.0) / 60.0);
    }
    mix([0.72, 0.79, 0.90], [0.20, 0.33, 0.60], dir[1] * 2.2)
}

pub fn cube(width: usize, height: usize, angle: f32, samples: usize, zoom: f32, aim: (f32, f32)) -> ColorImage {
    let n = samples.max(1);
    let mut pixels = Vec::with_capacity(width * height);
    let unit = 2.0 / height as f32 / zoom;
    for py in 0..height {
        for px in 0..width {
            let mut sum = [0.0; 3];
            for s in 0..n * n {
                let (sx, sy) = ((s % n) as f32 + 0.5, (s / n) as f32 + 0.5);
                let x = (px as f32 + sx / n as f32 - width as f32 / 2.0) * unit + aim.0;
                let y = (height as f32 / 2.0 - py as f32 - sy / n as f32) * unit + aim.1;
                let c = ray(x, y, angle, n > 1);
                (0..3).for_each(|i| sum[i] += c[i]);
            }
            let [r, g, b] = sum.map(|c| ((c / (n * n) as f32).clamp(0.0, 1.0).powf(0.88) * 255.0) as u8);
            pixels.push(Color32::from_rgb(r, g, b));
        }
    }
    ColorImage::new([width, height], pixels)
}

const DISTANCE: f32 = 4.4;
const FOCUS: f32 = 2.3;
const LEVEL: f32 = -0.15;
const HORIZON: f32 = -0.12;
const GROUND: f32 = -1.2;
const TILES: f32 = 0.3;
const GREEN: V = [0.463, 0.725, 0.03];

pub struct Stage {
    width: usize,
    height: usize,
    samples: usize,
    unit: f32,
    aim: (f32, f32),
    back: Vec<V>,
}

fn behind(logo: &Logo, x: f32, y: f32, unit: f32, wide: f32, smooth: bool) -> V {
    let sky = |x: f32, y: f32| {
        let s = &logo.sky;
        let (u, v) = ((x / wide * 0.5 + 0.5).clamp(0.0, 1.0), (1.0 - y / (1.0 - HORIZON)).clamp(0.0, 1.0));
        let row = 2 + (v * (s.height - 3) as f32) as usize;
        s.pixels[row * s.width + (u * (s.width - 1) as f32) as usize]
    };
    let down = HORIZON - y;
    if down <= 0.002 {
        return sky(x, y - HORIZON);
    }
    let t = (LEVEL - GROUND) / down;
    let (gx, gz) = (x * t, FOCUS * t - DISTANCE);
    let near = logo.floor[0].width as f32 * TILES * t * unit;
    let level = if smooth { (near * (FOCUS * t / (LEVEL - GROUND)).sqrt()).log2().max(0.0) as usize } else { 0 };
    let f = &logo.floor[level.min(logo.floor.len() - 1)];
    let cell = |v: f32, n: usize| (((v * TILES).rem_euclid(1.0) * n as f32) as usize).min(n - 1);
    let stone = f.pixels[cell(gz, f.height) * f.width + cell(gx, f.width)];
    let shade = 0.5 + 0.42 * ((gx * gx * 0.45 + gz * gz) / 2.6).clamp(0.0, 1.0);
    mix(scale(stone, shade), sky(x, 0.0), (FOCUS * t - 9.0) / 60.0)
}

impl Stage {
    pub fn new(logo: &Logo, size: (usize, usize), samples: usize, zoom: f32, aim: (f32, f32)) -> Self {
        let (width, height) = size;
        let unit = 2.0 / (height * samples) as f32 / zoom;
        let mut s = Stage { width, height, samples, unit, aim, back: Vec::new() };
        let (w, h) = (width * samples, height * samples);
        let wide = width as f32 / height as f32;
        s.back = (0..w * h)
            .map(|i| {
                let x = ((i % w) as f32 + 0.5 - w as f32 / 2.0) * unit + aim.0;
                let y = (h as f32 / 2.0 - (i / w) as f32 - 0.5) * unit + aim.1;
                behind(logo, x, y, unit, wide, samples > 1)
            })
            .collect();
        s
    }

    fn project(&self, c: &Corner, angle: f32) -> [f32; 4] {
        let (at, normal) = (spin(c.at, angle), spin(c.normal, angle));
        let near = 1.0 / (at[2] + DISTANCE);
        let x = at[0] * near * FOCUS - self.aim.0;
        let y = (at[1] - LEVEL) * near * FOCUS + HORIZON - self.aim.1;
        let light = dot(normal, [-0.42, 0.55, -0.72]).max(0.0);
        let side = dot(normal, [0.8, 0.1, -0.59]).max(0.0);
        let (w, h) = ((self.width * self.samples) as f32, (self.height * self.samples) as f32);
        let glare = light.powi(24) * 0.35;
        [x / self.unit + w / 2.0, h / 2.0 - y / self.unit, near, 0.34 + 0.72 * light + 0.16 * side + glare]
    }

    fn band(&self, faces: &[[[f32; 4]; 3]], first: usize, out: &mut [Color32]) {
        let n = self.samples;
        let w = self.width * n;
        let top = first * n;
        let rows = out.len() / self.width * n;
        let mut color = self.back[top * w..(top + rows) * w].to_vec();
        let mut depth = vec![0f32; color.len()];
        for [a, b, c] in faces {
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let low = |i: usize| a[i].min(b[i]).min(c[i]).floor().max(0.0) as usize;
            let high = |i: usize| a[i].max(b[i]).max(c[i]).ceil().max(0.0) as usize;
            for y in low(1).max(top)..high(1).min(top + rows) {
                for x in low(0)..high(0).min(w) {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let edge = |p: &[f32; 4], q: &[f32; 4]| {
                        ((q[0] - p[0]) * (py - p[1]) - (q[1] - p[1]) * (px - p[0])) / area
                    };
                    let (ka, kb, kc) = (edge(b, c), edge(c, a), edge(a, b));
                    if ka < 0.0 || kb < 0.0 || kc < 0.0 {
                        continue;
                    }
                    let blend = |i: usize| ka * a[i] + kb * b[i] + kc * c[i];
                    let at = (y - top) * w + x;
                    if blend(2) > depth[at] {
                        depth[at] = blend(2);
                        let light = blend(3);
                        color[at] = GREEN.map(|g| g * light.min(1.0) + (light - 1.0).max(0.0));
                    }
                }
            }
        }
        let part = 1.0 / (n * n) as f32;
        for (i, pixel) in out.iter_mut().enumerate() {
            let (x, y) = (i % self.width * n, i / self.width * n);
            let mut sum = [0.0; 3];
            for row in 0..n {
                for c in &color[(y + row) * w + x..][..n] {
                    (0..3).for_each(|k| sum[k] += c[k]);
                }
            }
            let [r, g, b] = sum.map(|c| (c * part * 255.0) as u8);
            *pixel = Color32::from_rgb(r, g, b);
        }
    }

    pub fn draw(&self, logo: &Logo, angle: f32) -> ColorImage {
        let faces: Vec<_> = logo.faces.iter().map(|f| f.each_ref().map(|c| self.project(c, angle))).collect();
        let mut pixels = vec![Color32::BLACK; self.width * self.height];
        let rows = self.height.div_ceil(8);
        std::thread::scope(|s| {
            for (i, part) in pixels.chunks_mut(rows * self.width).enumerate() {
                let faces = &faces;
                s.spawn(move || self.band(faces, i * rows, part));
            }
        });
        ColorImage::new([self.width, self.height], pixels)
    }
}

pub fn reference() -> ColorImage {
    const W: usize = 252;
    const H: usize = 168;
    let mut pixels = Vec::with_capacity(W * H);
    for y in 0..H {
        for x in 0..W {
            let step = (x / (W / 12)).min(11);
            pixels.push(if y < 96 {
                let (u, v) = (x as f32 / W as f32, y as f32 / 96.0);
                Hsva::new(u, (v * 1.7).min(1.0) * 0.9, (2.0 - v * 1.45).min(1.0), 1.0).into()
            } else if y < 132 {
                Color32::from_gray((step * 255 / 11) as u8)
            } else {
                Color32::from_gray(step as u8 * 5)
            });
        }
    }
    ColorImage::new([W, H], pixels)
}
