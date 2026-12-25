use crate::lang::Text;
use crate::nvapi::{initialize, nvcall, Res, END_ENUMERATION};
use std::ffi::c_void;

const TIMING_WORDS: usize = 24;
const WORDS: usize = 36;
const TIMING_AT: usize = 11;
const VERSION: u32 = 1 << 16;
const COLOR: u32 = 21;

const AUTO: u32 = 1;
const DMT: u32 = 3;
const CVT: u32 = 5;
const CVT_SHORT: u32 = 6;
const GTF: u32 = 7;
pub const MANUAL: u32 = u32::MAX;

pub const STANDARDS: [(u32, Text); 6] = [
    (AUTO, ("Автоматически", "Automatic")),
    (GTF, ("GTF", "GTF")),
    (DMT, ("DMT", "DMT")),
    (CVT, ("CVT", "CVT")),
    (CVT_SHORT, ("CVT с уменьшенным гашением", "CVT reduced blank")),
    (MANUAL, ("Вручную", "Manual")),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Timing([u32; TIMING_WORDS]);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Line {
    pub active: i32,
    pub front: i32,
    pub sync: i32,
    pub total: i32,
    pub negative: bool,
}

impl Timing {
    fn line(&self, at: usize) -> Line {
        let half = |i: usize, high: bool| (if high { self.0[i] >> 16 } else { self.0[i] & 0xFFFF }) as i32;
        Line {
            active: half(at, false),
            front: half(at + 1, false),
            sync: half(at + 1, true),
            total: half(at + 2, false),
            negative: half(at + 2, true) & 0xFF != 0,
        }
    }

    pub fn lines(&self) -> [Line; 2] {
        [self.line(0), self.line(3)]
    }

    pub fn millihertz(&self) -> u32 {
        self.0[10]
    }

    pub fn megahertz(&self) -> f32 {
        self.0[7] as f32 / 100.0
    }

    pub fn active(&self) -> (u32, u32) {
        (self.0[0] & 0xFFFF, self.0[3] & 0xFFFF)
    }

    pub fn by_hand(lines: [Line; 2], hz: f32) -> Option<Self> {
        let fits = |l: &Line| l.active > 0 && l.front > 0 && l.sync > 0 && l.total > l.active + l.front + l.sync;
        if !lines.iter().all(fits) || lines.iter().any(|l| l.total > 0xFFFF) {
            return None;
        }
        let mut w = [0u32; TIMING_WORDS];
        for (at, l) in [0, 3].into_iter().zip(&lines) {
            w[at] = l.active as u32;
            w[at + 1] = l.front as u32 | (l.sync as u32) << 16;
            w[at + 2] = l.total as u32 | u32::from(l.negative) << 16;
        }
        let area = lines[0].total as f64 * lines[1].total as f64;
        w[7] = (area * hz as f64 / 10_000.0).round() as u32;
        let real = w[7] as f64 * 10_000.0 / area;
        w[9] = real.round() as u32;
        w[10] = (real * 1000.0).round() as u32;
        w[12] = 1;
        Some(Timing(w))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Custom([u32; WORDS]);

impl Custom {
    pub fn new(width: u32, height: u32, timing: Timing) -> Self {
        let mut w = [0; WORDS];
        w[0] = size_of::<Self>() as u32 | VERSION;
        (w[1], w[2], w[3], w[4]) = (width, height, 32, COLOR);
        w[7..11].fill(1f32.to_bits());
        w[TIMING_AT..TIMING_AT + TIMING_WORDS].copy_from_slice(&timing.0);
        Custom(w)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.0[1], self.0[2])
    }

    pub fn timing(&self) -> Timing {
        Timing(self.0[TIMING_AT..TIMING_AT + TIMING_WORDS].try_into().unwrap_or([0; TIMING_WORDS]))
    }

    pub fn hz(&self) -> u32 {
        (self.timing().millihertz() + 500) / 1000
    }

    pub fn same(&self, o: &Custom) -> bool {
        self.size() == o.size() && self.timing().0[..11] == o.timing().0[..11]
    }
}

fn ask(id: u32, (width, height): (u32, u32), hz: f32, standard: u32) -> Res<Timing> {
    initialize()?;
    let mut input = [0u32; 8];
    (input[0], input[1], input[2], input[3]) = (32 | VERSION, width, height, hz.to_bits());
    input[7] = standard;
    let mut out = Timing([0; TIMING_WORDS]);
    nvcall!(
        0x175167E9,
        "GetTiming",
        (u32, *mut c_void, *mut c_void),
        id,
        input.as_mut_ptr().cast(),
        out.0.as_mut_ptr().cast()
    )?;
    Ok(out)
}

pub fn timing(id: u32, size: (u32, u32), hz: f32, standard: u32) -> Res<Timing> {
    match ask(id, size, hz, standard) {
        Err(_) if standard == AUTO => ask(id, size, hz, CVT_SHORT),
        r => r,
    }
}

pub fn native_rate(id: u32, size: (u32, u32), hz: u32) -> Option<u32> {
    ask(id, size, hz as f32, AUTO).ok().map(|t| t.millihertz())
}

pub fn list(id: u32) -> Res<Vec<Custom>> {
    initialize()?;
    let mut out = Vec::new();
    for i in 0..256u32 {
        let mut c = Custom([0; WORDS]);
        c.0[0] = size_of::<Custom>() as u32 | VERSION;
        let r = nvcall!(0xA2072D59, "EnumCustomDisplay", (u32, u32, *mut c_void), id, i, c.0.as_mut_ptr().cast());
        match r {
            Ok(()) => out.push(c),
            Err(e) if e.code == END_ENUMERATION => break,
            Err(e) => return Err(e),
        }
    }
    Ok(out)
}

pub fn attempt(id: u32, c: &Custom) -> Res<()> {
    let (mut id, mut c) = (id, *c);
    nvcall!(
        0x1F7DB630,
        "TryCustomDisplay",
        (*mut u32, u32, *mut c_void),
        &mut id,
        1,
        c.0.as_mut_ptr().cast()
    )
}

pub fn keep(id: u32) -> Res<()> {
    let mut id = id;
    nvcall!(0x49882876, "SaveCustomDisplay", (*mut u32, u32, u32, u32), &mut id, 1, 1, 1)
}

pub fn undo(id: u32) -> Res<()> {
    let mut id = id;
    nvcall!(0xCBBD40F0, "RevertCustomDisplayTrial", (*mut u32, u32), &mut id, 1)
}

pub fn delete(id: u32, c: &Custom) -> Res<()> {
    let (mut id, mut c) = (id, *c);
    nvcall!(
        0x552E5B9B,
        "DeleteCustomDisplay",
        (*mut u32, u32, *mut c_void),
        &mut id,
        1,
        c.0.as_mut_ptr().cast()
    )
}
