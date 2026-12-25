use eframe::egui::epaint::Hsva;
use eframe::egui::{Color32, ColorImage};

type V = [f32; 3];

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
