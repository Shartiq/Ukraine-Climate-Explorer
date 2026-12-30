use eframe::egui::*;
#[derive(Clone, Copy)]
pub struct Tone {
    pub name: &'static str,
    pub light: bool,
    pub paper: Color32,
    pub surface: Color32,
    pub ink: Color32,
    pub mute: Color32,
    pub soft: Color32,
    pub a: Color32,
    pub b: Color32,
    pub hot: Color32,
    pub cold: Color32,
    pub button: Color32,
    pub btntext: Color32,
    pub tab: Color32,
    pub grid: Color32,
    pub map: Color32,
    pub edge: Color32,
}
const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub const THEMES: [Tone; 4] = [
    Tone {
        name: "Glacier",
        light: true,
        paper: rgb(0xedf4fc),
        surface: rgb(0xffffff),
        ink: rgb(0x152c4c),
        mute: rgb(0x506986),
        soft: rgb(0x647d99),
        a: rgb(0x2473d0),
        b: rgb(0xd87c0d),
        hot: rgb(0xdb733b),
        cold: rgb(0x457fc9),
        button: rgb(0x195fc1),
        btntext: rgb(0xffffff),
        tab: rgb(0x1759ac),
        grid: rgb(0xd7e2ed),
        map: rgb(0xc7dff7),
        edge: rgb(0xa5bed5),
    },
    Tone {
        name: "Terra",
        light: true,
        paper: rgb(0xf3eee3),
        surface: rgb(0xfffdf6),
        ink: rgb(0x232f2c),
        mute: rgb(0x57655d),
        soft: rgb(0x65726c),
        a: rgb(0xc3653d),
        b: rgb(0x27867b),
        hot: rgb(0xc4653f),
        cold: rgb(0x288e8a),
        button: rgb(0x205e53),
        btntext: rgb(0xfffff6),
        tab: rgb(0x17645a),
        grid: rgb(0xe2ded2),
        map: rgb(0xc6dfd2),
        edge: rgb(0xc8b699),
    },
    Tone {
        name: "Black Sea",
        light: false,
        paper: rgb(0x0a101a),
        surface: rgb(0x111822),
        ink: rgb(0xf3f6fd),
        mute: rgb(0xabbaCF),
        soft: rgb(0x94a7c1),
        a: rgb(0xf5bd4a),
        b: rgb(0x55d6ea),
        hot: rgb(0xf39a69),
        cold: rgb(0x69ace5),
        button: rgb(0xf3bd45),
        btntext: rgb(0x191b20),
        tab: rgb(0xf8c553),
        grid: rgb(0x2a3544),
        map: rgb(0x233d56),
        edge: rgb(0x4c6b86),
    },
    Tone {
        name: "Dusk",
        light: false,
        paper: rgb(0x17131e),
        surface: rgb(0x1b1720),
        ink: rgb(0xf9f4f9),
        mute: rgb(0xc1b3c6),
        soft: rgb(0xa99ab5),
        a: rgb(0xff9d77),
        b: rgb(0xbdabff),
        hot: rgb(0xff996e),
        cold: rgb(0xa797fa),
        button: rgb(0xffab8a),
        btntext: rgb(0x2a1922),
        tab: rgb(0xffb091),
        grid: rgb(0x39303e),
        map: rgb(0x40304e),
        edge: rgb(0x705781),
    },
];
// The same animation and drawing code is shared by the main and popup layers.
thread_local! {static CURRENT: std::cell::Cell<usize> = const { std::cell::Cell::new(2) };}
pub fn palette() -> usize {
    CURRENT.get()
}
pub fn tone() -> Tone {
    THEMES[palette()]
}
pub fn activate(i: usize, ctx: &Context) {
    CURRENT.set(i);
    let t = tone();
    ctx.set_theme(if t.light {
        ThemePreference::Light
    } else {
        ThemePreference::Dark
    });
    let mut v = if t.light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    v.panel_fill = t.surface;
    v.window_fill = t.surface;
    v.selection.bg_fill = t.tab.gamma_multiply(0.35);
    v.override_text_color = Some(t.ink);
    ctx.set_visuals(v);
}
pub fn colors() -> [Color32; 2] {
    [tone().a, tone().b]
}
pub fn success() -> Color32 {
    if tone().light {
        rgb(0x146553)
    } else {
        rgb(0x47d5ab)
    }
}
