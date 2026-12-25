use crate::driver;
use miniz_oxide::inflate::core::{decompress, inflate_flags, DecompressorOxide};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::FreeLibrary;
use windows_sys::Win32::System::LibraryLoader::{
    FindResourceW, LoadLibraryExW, LoadResource, LockResource, SizeofResource, LOAD_LIBRARY_AS_DATAFILE,
};

pub type V = [f32; 3];
type Matrix = [f32; 16];

#[derive(Clone, Copy)]
pub struct Corner {
    pub at: V,
    pub normal: V,
}

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<V>,
}

pub struct Logo {
    pub faces: Vec<[Corner; 3]>,
    pub sky: Picture,
    pub floor: Vec<Picture>,
}

const DATA: *const u16 = 10 as *const u16;

fn resources() -> Option<[Vec<u8>; 3]> {
    let path = driver::wide(&driver::file("nvgames.dll")?);
    unsafe {
        let lib = LoadLibraryExW(path.as_ptr(), null_mut(), LOAD_LIBRARY_AS_DATAFILE);
        if lib.is_null() {
            return None;
        }
        let model: Vec<u16> = "X\0".encode_utf16().collect();
        let read = |name: usize, kind: *const u16| {
            let r = FindResourceW(lib, name as *const u16, kind);
            if r.is_null() {
                return None;
            }
            let (size, data) = (SizeofResource(lib, r) as usize, LockResource(LoadResource(lib, r)));
            (!data.is_null()).then(|| std::slice::from_raw_parts(data.cast::<u8>(), size).to_vec())
        };
        let all = (|| Some([read(1000, model.as_ptr())?, read(1001, DATA)?, read(1002, DATA)?]))();
        FreeLibrary(lib);
        all
    }
}

fn unpack(b: &[u8]) -> Option<Vec<u8>> {
    if !b.starts_with(b"xof 0303bzip0032") {
        return None;
    }
    let total = u32::from_le_bytes(b.get(16..20)?.try_into().ok()?) as usize;
    let mut out = vec![0u8; total.min(1 << 24) + 65_536];
    let (mut p, mut at) = (20, 0);
    while p + 4 <= b.len() {
        let size = u16::from_le_bytes([b[p + 2], b[p + 3]]) as usize;
        let part = b.get(p + 6..p + 4 + size)?;
        let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
        let (status, _, n) = decompress(&mut DecompressorOxide::new(), part, &mut out, at, flags);
        if (status as i32) < 0 {
            return None;
        }
        p += 4 + size;
        at += n;
    }
    out.truncate(at);
    Some(out)
}

fn product(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| (0..4).map(|k| a[i / 4 * 4 + k] * b[k * 4 + i % 4]).sum())
}

fn moved(v: V, m: &Matrix, shift: f32) -> V {
    std::array::from_fn(|i| v[0] * m[i] + v[1] * m[4 + i] + v[2] * m[8 + i] + shift * m[12 + i])
}

#[derive(Default)]
struct Block {
    kind: String,
    matrix: Option<Matrix>,
    points: Vec<V>,
    faces: Vec<[usize; 3]>,
    normals: Option<(Vec<V>, Vec<[usize; 3]>)>,
}

fn triangles(list: &[u32]) -> Vec<[usize; 3]> {
    let mut out = Vec::new();
    let mut rest = list.get(1..).unwrap_or_default();
    while let Some((n, tail)) = rest.split_first() {
        let n = (*n as usize).min(tail.len());
        let corner = |i: usize| tail[i] as usize;
        (2..n).for_each(|i| out.push([corner(0), corner(i - 1), corner(i)]));
        rest = &tail[n..];
    }
    out
}

fn model(b: &[u8]) -> Option<Vec<[Corner; 3]>> {
    let mut p = 0;
    let mut stack = vec![Block::default()];
    let mut names: Vec<String> = Vec::new();
    let mut out = Vec::new();
    let word = |p: usize| b.get(p..p + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    while let Some(token) = b.get(p..p + 2) {
        p += 2;
        match token[0] {
            1 | 2 => {
                let n = word(p)? as usize;
                let text = String::from_utf8_lossy(b.get(p + 4..p + 4 + n)?).into_owned();
                p += 4 + n;
                if token[0] == 1 {
                    names.push(text);
                }
            }
            3 => p += 4,
            5 => p += 16,
            6 | 7 => {
                let n = word(p)? as usize;
                let list: Option<Vec<u32>> = b.get(p + 4..p + 4 + n * 4).map(|x| {
                    x.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
                });
                let list = list?;
                p += 4 + n * 4;
                let top = stack.last_mut()?;
                if token[0] == 7 {
                    let floats: Vec<f32> = list.iter().map(|x| f32::from_bits(*x)).collect();
                    if top.kind == "FrameTransformMatrix" {
                        top.matrix = floats.try_into().ok();
                    } else if top.points.is_empty() {
                        top.points = floats.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
                    }
                } else if n > 1 && top.faces.is_empty() {
                    top.faces = triangles(&list);
                }
            }
            10 => stack.push(Block { kind: names.first().cloned().unwrap_or_default(), ..Default::default() }),
            11 => {
                let done = stack.pop()?;
                let parent = stack.last_mut()?;
                match done.kind.as_str() {
                    "FrameTransformMatrix" => parent.matrix = done.matrix,
                    "MeshNormals" => parent.normals = Some((done.points, done.faces)),
                    "Mesh" => {
                        let chain = stack.iter().rev().filter_map(|b| b.matrix);
                        let place = chain.reduce(|a, b| product(&a, &b))?;
                        let (normals, sides) = done.normals?;
                        for (face, side) in done.faces.iter().zip(&sides) {
                            let mut tri = [Corner { at: [0.0; 3], normal: [0.0; 3] }; 3];
                            for i in 0..3 {
                                let normal = moved(*normals.get(side[i])?, &place, 0.0);
                                let len = normal.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                                tri[i] = Corner {
                                    at: moved(*done.points.get(face[i])?, &place, 1.0),
                                    normal: normal.map(|x| x / len),
                                };
                            }
                            out.push(tri);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if matches!(token[0], 6 | 7 | 10 | 11 | 20 | 31) {
            names.clear();
        }
    }
    (!out.is_empty()).then_some(out)
}

fn centred(mut faces: Vec<[Corner; 3]>) -> Vec<[Corner; 3]> {
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for c in faces.iter().flatten() {
        for i in 0..3 {
            low[i] = low[i].min(c.at[i]);
            high[i] = high[i].max(c.at[i]);
        }
    }
    let k = 2.0 / (high[1] - low[1]).max(1e-6);
    for c in faces.iter_mut().flatten() {
        c.at = std::array::from_fn(|i| (c.at[i] - (low[i] + high[i]) / 2.0) * k);
    }
    faces
}

fn picture(b: &[u8]) -> Option<Picture> {
    let image = image::load_from_memory(b).ok()?.into_rgb8();
    let (width, height) = (image.width() as usize, image.height() as usize);
    let pixels = image.pixels().map(|x| x.0.map(|c| c as f32 / 255.0)).collect();
    Some(Picture { width, height, pixels })
}

fn halves(first: Picture) -> Vec<Picture> {
    let mut all = vec![first];
    while let Some(big) = all.last().filter(|p| p.width > 1 && p.height > 1) {
        let (width, height) = (big.width / 2, big.height / 2);
        let at = |x: usize, y: usize| big.pixels[y * big.width + x];
        let mean = |i: usize| {
            let (x, y) = (i % width * 2, i / width * 2);
            let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            std::array::from_fn(|c| four.iter().map(|p| p[c]).sum::<f32>() / 4.0)
        };
        let pixels = (0..width * height).map(mean).collect();
        all.push(Picture { width, height, pixels });
    }
    all
}

pub fn load() -> Option<Logo> {
    let [shape, sky, floor] = resources()?;
    Some(Logo { faces: centred(model(&unpack(&shape)?)?), sky: picture(&sky)?, floor: halves(picture(&floor)?) })
}
