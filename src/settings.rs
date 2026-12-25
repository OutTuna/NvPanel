use crate::lang::{t, tr, Text};
use crate::nvapi::{setting_values, Error, Handle, Res, Session, Source, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub type Item = (u32, Text, &'static [u32]);

#[derive(Clone, Copy)]
pub struct Slider {
    pub min: u32,
    pub max: u32,
    pub start: u32,
    pub shift: u32,
    pub unit: &'static str,
}

pub enum Kind {
    Choice(&'static [(u32, Text)]),
    Combo(&'static [(u32, u32)], &'static [Item]),
    Slider(Slider),
    Aniso,
    Latency,
    Mode,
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
const SHARPEN: u32 = 0x00598928;
const SHARPNESS: u32 = 0x002ED8CD;
const OTHER: u32 = 0xFFFF_FFFE;
const AA_OFF: u32 = 3;
pub const AA_MODE: u32 = 0x107EFC5B;
pub const AA_LEVEL: u32 = 0x10D773D2;
pub const SHADER_CACHE: u32 = 0x00AC8497;
pub const MONITOR_TECH: u32 = 0x10A879CF;

const OFF: Text = ("Выкл", "Off");
const ON: Text = ("Вкл", "On");
const APP: Text = ("Управление от приложения", "Application-controlled");
const AUTO: Text = ("Авто", "Auto");
const AA_MODES: [(u32, Text); 4] = [
    (0, APP),
    (AA_OFF, OFF),
    (2, ("Увеличение настройки приложения", "Enhance the application setting")),
    (1, ("Замещение настроек приложения", "Override any application setting")),
];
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
        kind: Kind::Slider(Slider { min: 20, max: 1000, start: 144, shift: 0, unit: " FPS" }),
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
        kind: Kind::Combo(
            &[(0x00A879CF, 0x60925292), (0x005A375C, 0x96861077)],
            &[
                (0x60925292, ("Использовать настройку 3D-приложения", "Use the 3D application setting"), &[0x60925292, 0x96861077]),
                (0x08416747, OFF, &[0x08416747, 0x96861077]),
                (0x47814940, ON, &[0x47814940, 0x96861077]),
                (0x18888888, ("Быстро", "Fast"), &[0x18888888, 0x96861077]),
                (3, ("Адаптивный", "Adaptive"), &[0x47814940, 0x99941284]),
                (4, ("Адаптивный (половина частоты обновления)", "Adaptive (half refresh rate)"), &[0x32610244, 0x99941284]),
            ],
        ),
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
    Def {
        id: AA_MODE,
        name: ("Сглаживание - режим", "Antialiasing - Mode"),
        hint: (
            "Решает, кто управляет сглаживанием: сама игра или драйвер.",
            "Decides who controls antialiasing: the game itself or the driver.",
        ),
        usage: (
            "Увеличение улучшает сглаживание, включённое в игре. Замещение нужно, если в игре его нет. \
             В играх на DX11, DX12 и Vulkan обычно не действует.",
            "Enhance improves the antialiasing set in the game. Override is for games without any. \
             It usually has no effect in DX11, DX12 and Vulkan games.",
        ),
        kind: Kind::Mode,
    },
    Def {
        id: AA_LEVEL,
        name: ("Сглаживание - параметры", "Antialiasing - Setting"),
        hint: (
            "Число точек, по которым сглаживаются края. Больше точек, ровнее линии и ниже FPS.",
            "How many samples smooth the edges. More samples mean cleaner lines and lower FPS.",
        ),
        usage: (
            "Доступно, когда в строке «Сглаживание - режим» выбрано увеличение или замещение.",
            "Available when “Antialiasing - Mode” is set to enhance or override.",
        ),
        kind: Kind::Choice(&[(0, APP), (0x0E, ("2x", "2x")), (0x10, ("4x", "4x")), (0x25, ("8x", "8x"))]),
    },
    Def {
        id: 0x10D48A85,
        name: ("Сглаживание - прозрачность", "Antialiasing - Transparency"),
        hint: (
            "Сглаживает края у прозрачных текстур: сеток, листвы, заборов.",
            "Smooths the edges of transparent textures such as fences, leaves and grates.",
        ),
        usage: (
            "Множественная выборка быстрее, избыточная красивее. Нужно включённое сглаживание MSAA.",
            "Multisample is faster, supersample looks better. Needs MSAA to be on.",
        ),
        kind: Kind::Combo(
            &[(0x10D48A85, 0), (0x10FC2D9C, 0)],
            &[
                (0, OFF, &[0, 0]),
                (1, ("Множественная выборка", "Multisample"), &[0, 4]),
                (2, ("2x (избыточная выборка)", "2x (supersample)"), &[0x14, 4]),
                (4, ("4x (избыточная выборка)", "4x (supersample)"), &[0x24, 4]),
                (8, ("8x (избыточная выборка)", "8x (supersample)"), &[0x34, 4]),
            ],
        ),
    },
    Def {
        id: 0x00667329,
        name: ("Затенение фонового освещения", "Ambient Occlusion"),
        hint: (
            "Добавляет мягкие тени в углах и там, где предметы касаются друг друга.",
            "Adds soft shadows in corners and where objects touch.",
        ),
        usage: (
            "Для старых игр без своего затенения. Заметно снижает FPS и работает не везде.",
            "For older games without their own. Costs a lot of FPS and does not work everywhere.",
        ),
        kind: Kind::Combo(
            &[(0x00667329, 0), (0x00664339, 0)],
            &[
                (0, OFF, &[0, 0]),
                (1, ("Производительность", "Performance"), &[1, 1]),
                (2, ("Качество", "Quality"), &[2, 1]),
                (3, ("Высокое качество", "High quality"), &[3, 1]),
            ],
        ),
    },
    Def {
        id: 0x10835005,
        name: ("Макс. частота кадров фонового приложения", "Background Application Max Frame Rate"),
        hint: (
            "Ограничивает FPS игры, пока вы переключились в другое окно.",
            "Limits a game's FPS while you are in another window.",
        ),
        usage: (
            "Меньше шума и нагрева, когда игра свёрнута.",
            "Less noise and heat while the game is in the background.",
        ),
        kind: Kind::Slider(Slider { min: 20, max: 200, start: 30, shift: 0, unit: " FPS" }),
    },
    Def {
        id: 0x10444444,
        name: ("Масштабирование изображения", "Image Scaling"),
        hint: (
            "Растягивает картинку низкого разрешения до размеров экрана и повышает её резкость.",
            "Upscales a lower-resolution picture to the screen and sharpens it.",
        ),
        usage: (
            "Нужно больше FPS: в игре ставится разрешение ниже, чем у монитора.",
            "More FPS: set a resolution below the monitor's in the game.",
        ),
        kind: Kind::Slider(Slider { min: 1, max: 101, start: 51, shift: 1, unit: "%" }),
    },
    Def {
        id: 0x10ECECC9,
        name: ("CUDA: политика резерва системной памяти", "CUDA - Sysmem Fallback Policy"),
        hint: (
            "Что делать программе на CUDA, если видеопамять закончилась: занять обычную память или выдать ошибку.",
            "What a CUDA program does when video memory runs out: borrow system memory or fail.",
        ),
        usage: (
            "Без резерва быстрее видно нехватку памяти в нейросетях и рендере.",
            "No fallback shows at once that a model or render does not fit in memory.",
        ),
        kind: Kind::Choice(&[
            (0, ("По умолчанию для драйвера", "Driver Default")),
            (1, ("Предпочтительно без резерва", "Prefer No Sysmem Fallback")),
            (2, ("Предпочтительно с резервом", "Prefer Sysmem Fallback")),
        ]),
    },
    Def {
        id: 0x2072C5A3,
        name: ("Совместимость с OpenGL GDI", "OpenGL GDI compatibility"),
        hint: (
            "Выбирает между скоростью OpenGL и совместимостью со старым рисованием окон.",
            "Chooses between OpenGL speed and compatibility with old window drawing.",
        ),
        usage: (
            "Приоритет совместимости, если окно программы на OpenGL мерцает или пустое.",
            "Prefer compatible if an OpenGL program's window flickers or stays blank.",
        ),
        kind: Kind::Choice(&[
            (2, AUTO),
            (0, ("Приоритет производительности", "Prefer performance")),
            (1, ("Приоритет совместимости", "Prefer compatible")),
        ]),
    },
    Def {
        id: 0x20D690F8,
        name: ("Метод представления Vulkan/OpenGL", "Vulkan/OpenGL present method"),
        hint: (
            "Определяет, как готовый кадр Vulkan или OpenGL попадает на экран.",
            "Sets how a finished Vulkan or OpenGL frame reaches the screen.",
        ),
        usage: (
            "Цепочка DXGI помогает, если Alt+Tab, HDR или запись экрана работают с ошибками.",
            "DXGI swapchain helps when Alt+Tab, HDR or screen capture misbehave.",
        ),
        kind: Kind::Choice(&[
            (2, AUTO),
            (0, ("Использовать собственный", "Prefer native")),
            (1, ("Использовать цепочку буферов DXGI", "Prefer layered on DXGI Swapchain")),
        ]),
    },
    Def {
        id: 0x0064B541,
        name: ("Предпочтительная частота обновления", "Preferred refresh rate"),
        hint: (
            "Заставляет игру работать на самой высокой частоте монитора.",
            "Makes a game run at the highest refresh rate of the monitor.",
        ),
        usage: (
            "Старая игра в полном экране запускается на 60 Гц.",
            "An old full-screen game starts at 60 Hz.",
        ),
        kind: Kind::Choice(&[(0, APP), (1, ("Высшая доступная", "Highest available"))]),
    },
    Def {
        id: SHADER_CACHE,
        name: ("Размер кэша шейдеров", "Shader Cache Size"),
        hint: (
            "Сколько места на диске драйвер может занять готовыми шейдерами.",
            "How much disk space the driver may fill with compiled shaders.",
        ),
        usage: (
            "10 ГБ и больше, если игры подёргиваются при первом показе эффектов.",
            "10 GB or more if games stutter when effects appear for the first time.",
        ),
        kind: Kind::Choice(&[
            (0x4000, ("По умолчанию для драйвера", "Driver Default")),
            (0, ("Отключено", "Disabled")),
            (0x80, ("128 МБ", "128 MB")),
            (0x100, ("256 МБ", "256 MB")),
            (0x200, ("512 МБ", "512 MB")),
            (0x400, ("1 ГБ", "1 GB")),
            (0x1400, ("5 ГБ", "5 GB")),
            (0x2800, ("10 ГБ", "10 GB")),
            (0x19000, ("100 ГБ", "100 GB")),
            (0xFFFF_FFFF, ("Без ограничений", "Unlimited")),
        ]),
    },
    Def {
        id: 0x10111133,
        name: (
            "Заранее подготовленные кадры виртуальной реальности",
            "Virtual Reality pre-rendered frames",
        ),
        hint: (
            "Сколько кадров процессор готовит заранее для шлема.",
            "How many frames the CPU prepares ahead for a headset.",
        ),
        usage: (
            "1 даёт меньшую задержку. Больше кадров, если картинка в шлеме дёргается.",
            "1 gives the lowest latency. Use more if the picture in the headset stutters.",
        ),
        kind: Kind::Choice(&[
            (0, ("Использовать настройку 3D-приложения", "Use the 3D application setting")),
            (1, ("1", "1")),
            (2, ("2", "2")),
            (3, ("3", "3")),
            (4, ("4", "4")),
        ]),
    },
    Def {
        id: MONITOR_TECH,
        name: ("Технология монитора", "Monitor Technology"),
        hint: (
            "Разрешает G-SYNC или держит постоянную частоту обновления.",
            "Allows G-SYNC or keeps the refresh rate fixed.",
        ),
        usage: (
            "Фиксированная частота, если картинка с G-SYNC мерцает.",
            "Fixed refresh if the picture flickers with G-SYNC.",
        ),
        kind: Kind::Combo(
            &[(0x10A879CF, 0), (0x10A879AC, 0)],
            &[
                (0, ("G-SYNC", "G-SYNC"), &[0, 0]),
                (4, ("Фиксированная частота обновления", "Fixed Refresh"), &[4, 4]),
            ],
        ),
    },
];

pub const GSYNC: Def = Def {
    id: 0x1094F157,
    name: ("G-SYNC", "G-SYNC"),
    hint: (
        "Монитор подстраивает частоту обновления под FPS игры, поэтому картинка идёт без разрывов.",
        "The monitor follows the game's FPS, so the picture has no tearing.",
    ),
    usage: (
        "Полезнее всего, когда FPS ниже частоты монитора и постоянно меняется.",
        "Most useful when FPS is below the refresh rate and keeps changing.",
    ),
    kind: Kind::Combo(
        &[(0x1094F157, 1), (0x1094F1F7, 1), (0x1194F158, 1)],
        &[
            (0, OFF, &[0, 0, 0]),
            (1, ("Включить в полноэкранном режиме", "Enable for full screen mode"), &[1, 1, 1]),
            (
                2,
                ("Включить в оконном и полноэкранном режиме", "Enable for windowed and full screen mode"),
                &[1, 2, 2],
            ),
        ],
    ),
};

pub const PHYSX_SHOWN: Def = Def {
    id: 0x1094F16F,
    name: ("Показывать индикатор PhysX", "Show PhysX Visual Indicator"),
    hint: (
        "Подпись в углу игры: на чём сейчас считается PhysX.",
        "A label in the corner of a game that says what PhysX is running on.",
    ),
    usage: (
        "Проверить, использует ли игра видеокарту для PhysX.",
        "Checking whether a game uses the graphics card for PhysX.",
    ),
    kind: Kind::Choice(&[(0x34534064, OFF), (0x24545582, ON)]),
};

pub const GSYNC_SHOWN: Def = Def {
    id: 0x10029538,
    name: ("Индикатор G-SYNC", "G-SYNC Indicator"),
    hint: ("Подпись в углу экрана, когда G-SYNC работает.", "A label in the corner while G-SYNC is working."),
    usage: ("Проверить, что G-SYNC включился в игре.", "Checking that G-SYNC is active in a game."),
    kind: Kind::Choice(OFF_ON),
};

pub fn index(id: u32) -> usize {
    DEFS.iter().position(|d| d.id == id).unwrap_or(0)
}

pub fn all() -> impl Iterator<Item = &'static Def> {
    DEFS.iter().chain([&GSYNC, &PHYSX_SHOWN, &GSYNC_SHOWN])
}

pub fn read_global(d: &Def) -> Res<u32> {
    let s = Session::open()?;
    let now = d.read(&s, s.base()?)?.map(|v| v.value);
    Ok(now.or_else(|| d.default()).unwrap_or(0))
}

pub fn write_global(d: &Def, v: u32) -> Res<()> {
    let s = Session::open()?;
    backup(&s)?;
    d.write(&s, s.base()?, Some(v))?;
    s.save()?;
    if read_global(d)? != v {
        let name = t(d.name);
        return Err(Error::msg(tr!("Драйвер не сохранил «{name}»", "The driver did not keep “{name}”")));
    }
    Ok(())
}

pub struct Fixed {
    pub name: Text,
    pub value: Text,
    pub hint: Text,
    pub usage: Text,
}

pub const FIXED: &[Fixed] = &[
    Fixed {
        name: ("CUDA - графические процессоры", "CUDA - GPUs"),
        value: ("Все", "All"),
        hint: (
            "Какие видеокарты могут считать задачи CUDA.",
            "Which graphics cards may run CUDA work.",
        ),
        usage: ONE_GPU,
    },
    Fixed {
        name: ("ГП рендеринга OpenGL", "OpenGL rendering GPU"),
        value: ("Автоматический выбор", "Auto-select"),
        hint: (
            "Какая видеокарта рисует программы на OpenGL.",
            "Which graphics card draws OpenGL programs.",
        ),
        usage: ONE_GPU,
    },
];

const ONE_GPU: Text = (
    "Выбирать не из чего: видеокарта NVIDIA в этом компьютере одна.",
    "Nothing to choose: this computer has one NVIDIA card.",
);

fn pack(items: &[Item], raw: &[u32]) -> u32 {
    let exact = items.iter().find(|i| i.2 == raw);
    exact.or_else(|| items.iter().find(|i| i.2[0] == raw[0])).map_or(OTHER, |i| i.0)
}

fn known_default(id: u32, fallback: u32) -> u32 {
    setting_values(id).map_or(fallback, |v| v.0)
}

impl Def {
    pub fn label(&self, v: u32) -> String {
        let known = match self.kind {
            Kind::Choice(c) => c.iter().find(|(x, _)| *x == v).map(|(_, n)| t(*n).to_string()),
            Kind::Combo(_, items) => items.iter().find(|i| i.0 == v).map(|i| t(i.1).to_string()),
            Kind::Mode => AA_MODES.iter().find(|(x, _)| *x == v).map(|(_, n)| t(*n).to_string()),
            Kind::Slider(s) => Some(match v {
                0 => t(OFF).into(),
                v if s.shift == 0 => format!("{v}{}", s.unit),
                v => {
                    let n = v - s.shift;
                    tr!("Вкл, резкость {n}%", "On, sharpness {n}%")
                }
            }),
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
        known.unwrap_or_else(|| {
            if v == OTHER { t(("Другое", "Other")).into() } else { tr!("другое (0x{v:X})", "other (0x{v:X})") }
        })
    }

    pub fn items(&self) -> Vec<(u32, String)> {
        let list = |v: &[u32]| v.iter().map(|v| (*v, self.label(*v))).collect();
        match self.kind {
            Kind::Choice(c) => list(&c.iter().map(|x| x.0).collect::<Vec<_>>()),
            Kind::Combo(_, items) => list(&items.iter().map(|x| x.0).collect::<Vec<_>>()),
            Kind::Mode => list(&AA_MODES.map(|x| x.0)),
            Kind::Aniso => list(&[0, 2, 4, 8, 16]),
            Kind::Latency => list(&[0, 1, 2]),
            Kind::Slider(_) => list(&[0]),
        }
    }

    pub fn default(&self) -> Option<u32> {
        match self.kind {
            Kind::Combo(ids, items) => {
                Some(pack(items, &ids.iter().map(|(id, d)| known_default(*id, *d)).collect::<Vec<_>>()))
            }
            Kind::Mode => Some(0),
            Kind::Slider(_) => Some(0),
            _ => setting_values(self.id).ok().map(|v| v.0),
        }
    }

    pub fn read(&self, s: &Session, p: Handle) -> Res<Option<Value>> {
        let v = s.get(p, self.id)?;
        let first = |parts: &[Option<Value>]| {
            let own = parts.iter().flatten().find(|v| v.source == Source::Own);
            own.or(parts.iter().flatten().next()).map(|v| v.source)
        };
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
                Ok(first(&[queue, ultra]).map(|source| Value { value, source }))
            }
            (Kind::Mode, Some(m)) => {
                let off = m.value == 1 && s.get(p, AA_LEVEL)?.is_none_or(|l| l.value == 0);
                Ok(Some(Value { value: if off { AA_OFF } else { m.value }, ..m }))
            }
            (Kind::Combo(ids, items), _) => {
                let parts = ids.iter().map(|(id, _)| s.get(p, *id)).collect::<Res<Vec<_>>>()?;
                let raw: Vec<_> = parts.iter().zip(*ids).map(|(v, (_, d))| v.map_or(*d, |v| v.value)).collect();
                Ok(first(&parts).map(|source| Value { value: pack(items, &raw), source }))
            }
            (Kind::Slider(x), Some(m)) if x.shift > 0 => {
                let sharp = s.get(p, SHARPNESS)?.map_or(0, |v| v.value.min(100));
                Ok(Some(Value { value: if m.value == 0 { 0 } else { sharp + x.shift }, ..m }))
            }
            _ => Ok(v),
        }
    }

    pub fn write(&self, s: &Session, p: Handle, v: Option<u32>) -> Res<()> {
        let ids: Vec<u32> = match self.kind {
            Kind::Aniso => vec![self.id, ANISO_LEVEL],
            Kind::Latency => vec![self.id, ULTRA, LATENCY_SHOWN],
            Kind::Combo(ids, _) => ids.iter().map(|x| x.0).collect(),
            Kind::Mode => vec![self.id, AA_LEVEL],
            Kind::Slider(x) if x.shift > 0 => vec![self.id, SHARPEN, SHARPNESS],
            _ => vec![self.id],
        };
        let Some(v) = v else {
            return ids.iter().try_for_each(|id| s.clear(p, *id));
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
            Kind::Mode => {
                if matches!(v, 0 | AA_OFF) {
                    s.set(p, AA_LEVEL, 0)?;
                } else if s.get(p, AA_LEVEL)?.is_none_or(|l| l.value == 0) {
                    s.set(p, AA_LEVEL, 0x0E)?;
                }
                s.set(p, self.id, if v == AA_OFF { 1 } else { v })
            }
            Kind::Combo(ids, items) => {
                let Some(item) = items.iter().find(|i| i.0 == v) else { return Ok(()) };
                ids.iter().zip(item.2).try_for_each(|((id, _), raw)| s.set(p, *id, *raw))
            }
            Kind::Slider(x) if x.shift > 0 => {
                s.set(p, SHARPNESS, v.saturating_sub(x.shift))?;
                s.set(p, SHARPEN, u32::from(v > 0))?;
                s.set(p, self.id, u32::from(v > 0))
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
