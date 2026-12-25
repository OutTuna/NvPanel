use crate::lang::{t, tr, Text};
use crate::nvapi::{Error, Handle, Res, Session, Source, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub enum Kind {
    Choice(&'static [(u32, Text)]),
    Fps,
    Aniso,
    Latency,
}

pub struct Def {
    pub id: u32,
    pub name: Text,
    pub hint: Text,
    pub usage: Text,
    pub kind: Kind,
}

pub const ANISO_LEVEL: u32 = 0x101E61A9;
const ULTRA: u32 = 0x10835000;
const LATENCY_SHOWN: u32 = 0x0005F543;
const QUEUE: u32 = 100;
pub const FPS_MIN: u32 = 20;
pub const FPS_MAX: u32 = 1000;

const OFF: Text = ("Выкл", "Off");
const ON: Text = ("Вкл", "On");
const APP: Text = ("Управление от приложения", "Application-controlled");
const OFF_ON: &[(u32, Text)] = &[(0, OFF), (1, ON)];

pub const DEFS: &[Def] = &[
    Def {
        id: 0x10D2BB16,
        name: ("Анизотропная фильтрация", "Anisotropic filtering"),
        hint: (
            "Делает чётче текстуры, которые видны под углом: дороги, полы, стены.",
            "Sharpens textures seen at an angle, such as roads, floors and walls.",
        ),
        usage: (
            "16x, если важна чёткость. FPS при этом немного снизится.",
            "Pick 16x for the sharpest picture. It costs a little FPS.",
        ),
        kind: Kind::Aniso,
    },
    Def {
        id: 0x1074C972,
        name: ("Сглаживание - FXAA", "Antialiasing - FXAA"),
        hint: (
            "Быстрое сглаживание поверх готового кадра. Слегка мылит картинку.",
            "Fast antialiasing over the finished frame. Blurs the picture slightly.",
        ),
        usage: (
            "Включи, если в игре нет своего сглаживания, а края режут глаз.",
            "Turn it on when a game has no antialiasing of its own.",
        ),
        kind: Kind::Choice(OFF_ON),
    },
    Def {
        id: 0x107D639D,
        name: ("Сглаживание - гамма-коррекция", "Antialiasing - Gamma correction"),
        hint: (
            "Учитывает гамму, когда смешивает цвета на сглаженных краях.",
            "Takes gamma into account when blending colors on smoothed edges.",
        ),
        usage: (
            "Вкл даёт более ровные края, если работает сглаживание MSAA.",
            "On gives more even edges when MSAA is in use.",
        ),
        kind: Kind::Choice(&[(0, OFF), (2, ON)]),
    },
    Def {
        id: 0x0098C1AC,
        name: ("Многокадровое сглаживание (MFAA)", "Multi-Frame Sampled AA (MFAA)"),
        hint: (
            "Меняет точки сглаживания от кадра к кадру: качество выше при той же нагрузке.",
            "Varies the sample points between frames for better quality at the same cost.",
        ),
        usage: (
            "Только для игр, где включено сглаживание MSAA.",
            "Only for games that have MSAA turned on.",
        ),
        kind: Kind::Choice(OFF_ON),
    },
    Def {
        id: 0x10835002,
        name: ("Макс. частота кадров", "Max Frame Rate"),
        hint: (
            "Не даёт игре рисовать больше заданного числа кадров в секунду.",
            "Keeps a game from drawing more than the chosen number of frames per second.",
        ),
        usage: (
            "Меньше нагрев и шум, либо FPS чуть ниже частоты монитора с G-SYNC.",
            "Less heat and noise, or staying just below a G-SYNC monitor's refresh rate.",
        ),
        kind: Kind::Fps,
    },
    Def {
        id: 0x007BA09E,
        name: ("Режим низкой задержки", "Low Latency Mode"),
        hint: (
            "Вкл: в очереди не больше одного кадра. Ультра: кадр отправляется в последний момент.",
            "On: at most one frame in the queue. Ultra: frames are submitted just in time.",
        ),
        usage: (
            "Быстрее отклик, когда видеокарта загружена полностью. \
             Игры на DX12 и Vulkan управляют очередью сами.",
            "Faster response when the GPU is fully loaded. \
             DX12 and Vulkan games manage the queue themselves.",
        ),
        kind: Kind::Latency,
    },
    Def {
        id: 0x00A879CF,
        name: ("Вертикальный синхроимпульс", "Vertical sync"),
        hint: (
            "Ждёт обновления монитора перед показом кадра. Убирает разрывы, но добавляет задержку.",
            "Waits for the monitor before showing a frame. Removes tearing, adds latency.",
        ),
        usage: (
            "Выкл для соревновательных игр. Быстро, если FPS намного выше частоты монитора.",
            "Off for competitive games. Fast when FPS is far above the refresh rate.",
        ),
        kind: Kind::Choice(&[
            (0x60925292, ("Использовать настройку 3D-приложения", "Use the 3D application setting")),
            (0x08416747, OFF),
            (0x47814940, ON),
            (0x18888888, ("Быстро", "Fast")),
        ]),
    },
    Def {
        id: 0x20FDD1F9,
        name: ("Тройная буферизация", "Triple buffering"),
        hint: (
            "Третий буфер кадра сглаживает падения FPS при вертикальной синхронизации.",
            "A third frame buffer softens FPS drops while vertical sync is on.",
        ),
        usage: (
            "Только для игр на OpenGL и вместе с вертикальным синхроимпульсом.",
            "Only for OpenGL games, together with vertical sync.",
        ),
        kind: Kind::Choice(OFF_ON),
    },
    Def {
        id: 0x1057EB71,
        name: ("Режим управления электропитанием", "Power management mode"),
        hint: (
            "Определяет, снижает ли видеокарта частоты, когда нагрузка небольшая.",
            "Sets whether the GPU lowers its clocks under light load.",
        ),
        usage: (
            "Максимальная производительность для игр, где частоты скачут. Расход энергии вырастет.",
            "Maximum performance for games with jumping clocks. Uses more power.",
        ),
        kind: Kind::Choice(&[
            (5, ("Оптимальное энергопотребление", "Optimal power")),
            (0, ("Адаптивный", "Adaptive")),
            (1, ("Предпочтителен режим максимальной производительности", "Prefer maximum performance")),
        ]),
    },
    Def {
        id: 0x20C1221E,
        name: ("Потоковая оптимизация", "Threaded optimization"),
        hint: (
            "Позволяет драйверу работать на нескольких ядрах процессора.",
            "Lets the driver work on several CPU cores.",
        ),
        usage: (
            "Авто подходит почти всегда. Выкл, если старая игра дёргается.",
            "Auto suits almost everything. Try Off if an old game stutters.",
        ),
        kind: Kind::Choice(&[(0, ("Авто", "Auto")), (1, ON), (2, OFF)]),
    },
    Def {
        id: 0x00CE2691,
        name: ("Фильтрация текстур - качество", "Texture filtering - Quality"),
        hint: (
            "Общий баланс между качеством текстур и скоростью.",
            "Overall balance between texture quality and speed.",
        ),
        usage: (
            "Производительность, если не хватает FPS. Высокое качество, если текстуры рябят.",
            "Performance when FPS is short. High quality when textures shimmer.",
        ),
        kind: Kind::Choice(&[
            (0xFFFF_FFF6, ("Высокое качество", "High quality")),
            (0, ("Качество", "Quality")),
            (10, ("Производительность", "Performance")),
            (20, ("Высокая производительность", "High performance")),
        ]),
    },
    Def {
        id: 0x00E73211,
        name: (
            "Фильтрация текстур - анизотропная оптимизация по выборке",
            "Texture filtering - Anisotropic sample optimization",
        ),
        hint: (
            "Берёт меньше точек текстуры при анизотропной фильтрации.",
            "Takes fewer texture samples during anisotropic filtering.",
        ),
        usage: (
            "Вкл немного поднимает FPS. Выкл, если текстуры вдали мерцают.",
            "On gains a little FPS. Off if distant textures flicker.",
        ),
        kind: Kind::Choice(OFF_ON),
    },
    Def {
        id: 0x002ECAF2,
        name: (
            "Фильтрация текстур - трилинейная оптимизация",
            "Texture filtering - Trilinear optimization",
        ),
        hint: (
            "Упрощает переход между уровнями детализации текстур.",
            "Simplifies the transition between texture detail levels.",
        ),
        usage: (
            "Вкл быстрее, а разница в картинке почти незаметна.",
            "On is faster and the difference is hardly visible.",
        ),
        kind: Kind::Choice(&[(0, ON), (1, OFF)]),
    },
    Def {
        id: 0x0019BB68,
        name: (
            "Фильтрация текстур - отрицательное отклонение УД",
            "Texture filtering - Negative LOD bias",
        ),
        hint: (
            "Разрешает играм завышать чёткость текстур. УД – уровень детализации.",
            "Lets games push texture sharpness past normal. LOD is level of detail.",
        ),
        usage: (
            "Привязка убирает рябь, если включена анизотропная фильтрация.",
            "Clamp removes shimmering while anisotropic filtering is on.",
        ),
        kind: Kind::Choice(&[(0, ("Разрешить", "Allow")), (1, ("Привязка", "Clamp"))]),
    },
];
impl Def {
    pub fn label(&self, v: u32) -> String {
        let known = match self.kind {
            Kind::Choice(c) => c.iter().find(|(x, _)| *x == v).map(|(_, n)| t(*n).to_string()),
            Kind::Fps => Some(if v == 0 { t(OFF).into() } else { format!("{v} FPS") }),
            Kind::Aniso => Some(if v == 0 { t(APP).into() } else { format!("{v}x") }),
            Kind::Latency => Some(match v {
                0 => t(OFF).into(),
                1 => t(ON).into(),
                2 => t(("Ультра", "Ultra")).into(),
                n => {
                    let n = n.saturating_sub(QUEUE);
                    tr!("очередь кадров: {n}", "frames in queue: {n}")
                }
            }),
        };
        known.unwrap_or_else(|| tr!("другое (0x{v:X})", "other (0x{v:X})"))
    }

    pub fn read(&self, s: &Session, p: Handle) -> Res<Option<Value>> {
        let v = s.get(p, self.id)?;
        match (&self.kind, v) {
            (Kind::Aniso, Some(m)) if m.value == 1 => {
                Ok(Some(Value { value: s.get(p, ANISO_LEVEL)?.map_or(1, |l| l.value), ..m }))
            }
            (Kind::Latency, queue) => {
                let ultra = s.get(p, ULTRA)?;
                let value = match (queue.map_or(0, |q| q.value), ultra.is_some_and(|u| u.value == 1)) {
                    (_, true) => 2,
                    (n @ (0 | 1), _) => n,
                    (n, _) => QUEUE + n,
                };
                let parts = [queue, ultra];
                let own = parts.into_iter().flatten().find(|v| v.source == Source::Own);
                Ok(own.or(queue).or(ultra).map(|v| Value { value, source: v.source }))
            }
            _ => Ok(v),
        }
    }

    pub fn write(&self, s: &Session, p: Handle, v: Option<u32>) -> Res<()> {
        let extra: &[u32] = match self.kind {
            Kind::Aniso => &[ANISO_LEVEL],
            Kind::Latency => &[ULTRA, LATENCY_SHOWN],
            _ => &[],
        };
        let Some(v) = v else {
            return [self.id].iter().chain(extra).try_for_each(|id| s.clear(p, *id));
        };
        match self.kind {
            Kind::Aniso if v == 0 => {
                s.clear(p, ANISO_LEVEL)?;
                s.set(p, self.id, 0)
            }
            Kind::Aniso => {
                s.set(p, ANISO_LEVEL, v)?;
                s.set(p, self.id, 1)
            }
            Kind::Latency => {
                let mode = v.min(2);
                s.set(p, self.id, mode.min(1))?;
                s.set(p, ULTRA, u32::from(mode == 2))?;
                s.set(p, LATENCY_SHOWN, mode)
            }
            _ => s.set(p, self.id, v),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Target {
    Global,
    Profile(String),
}

impl Target {
    pub fn find(&self, s: &Session) -> Res<Handle> {
        match self {
            Target::Global => s.base(),
            Target::Profile(n) => s.by_name(n),
        }
    }
}

pub type Snapshot = Vec<Option<Value>>;

pub fn read_all(s: &Session, p: Handle) -> Res<Snapshot> {
    DEFS.iter().map(|d| d.read(s, p)).collect()
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("NvPanel")
}

pub fn backup(s: &Session) -> Res<PathBuf> {
    static DONE: Mutex<Option<PathBuf>> = Mutex::new(None);
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = done.as_ref().filter(|p| p.exists()) {
        return Ok(p.clone());
    }
    let dir = data_dir().join("backups");
    std::fs::create_dir_all(&dir).map_err(|e| Error::msg(tr!("Не создать папку бэкапа: {e}", "Cannot create the backup folder: {e}")))?;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let file = dir.join(format!("profiles-{secs}.nvdrs"));
    s.export(&file)?;
    if std::fs::metadata(&file).map_or(0, |m| m.len()) == 0 {
        return Err(Error::msg(tr!(
            "Бэкап получился пустым, изменения не применены",
            "The backup came out empty, nothing was applied"
        )));
    }
    *done = Some(file.clone());
    Ok(file)
}

pub fn apply(t: &Target, changes: &[(usize, Option<u32>)]) -> Res<Snapshot> {
    {
        let s = Session::open()?;
        backup(&s)?;
        let p = t.find(&s)?;
        for (i, v) in changes {
            DEFS[*i].write(&s, p, *v)?;
        }
        s.save()?;
    }
    let s = Session::open()?;
    let now = read_all(&s, t.find(&s)?)?;
    for (i, want) in changes {
        let got = now[*i];
        let ok = match want {
            Some(w) => got.is_some_and(|g| g.value == *w),
            None => got.is_none_or(|g| g.source != Source::Own),
        };
        if !ok {
            let name = crate::lang::t(DEFS[*i].name);
            return Err(Error::msg(tr!("Драйвер не сохранил «{name}»", "The driver did not keep “{name}”")));
        }
    }
    Ok(now)
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
}

pub fn lookup(s: &Session, path: &Path) -> Res<Option<Handle>> {
    match s.by_exe(&path.to_string_lossy().replace('\\', "/").to_lowercase())? {
        Some(p) => Ok(Some(p)),
        None => s.by_exe(&file_name(path)),
    }
}

pub fn profile_for_exe(path: &Path) -> Res<String> {
    let file = file_name(path);
    let s = Session::open()?;
    if let Some(p) = lookup(&s, path)? {
        return Ok(s.info(p)?.name);
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let name = if s.by_name(&stem).is_ok() { format!("{stem} ({file})") } else { stem };
    backup(&s)?;
    s.create(&name, &file)?;
    s.save()?;
    Ok(name)
}

pub fn remove(name: &str) -> Res<()> {
    let s = Session::open()?;
    let p = s.by_name(name)?;
    if s.info(p)?.predefined {
        return Err(Error::msg(tr!("Профиль NVIDIA удалить нельзя", "NVIDIA's own profiles cannot be removed")));
    }
    backup(&s)?;
    s.delete_profile(p)?;
    s.save()
}

pub fn restore(file: &Path) -> Res<()> {
    backup(&Session::open()?)?;
    let s = Session::open()?;
    s.import(file)?;
    s.save()
}
