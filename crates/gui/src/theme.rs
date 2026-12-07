//! The product theme: the colours of the approved mockup (`design/mockup/tokens.css`
//! and `app.css`). This is the only file with raw colour values. The OKLCH tokens of
//! the mockup are converted to sRGB hex.

use std::rc::Rc;
use std::sync::LazyLock;

use dclean_core::Safety;
use gpui_kit::component::{Theme, ThemeConfig};
use gpui_kit::{App, Hsla, Rgba, rgb};

/// The gpui-kit theme roles, filled from the mockup tokens.
const THEME: &str = r##"{
  "name": "dclean",
  "mode": "dark",
  "radius": 6,
  "radius.lg": 10,
  "shadow": false,
  "colors": {
    "background": "#0d1013",
    "foreground": "#eceff2",
    "border": "#2d3135",
    "input.border": "#2d3135",
    "ring": "#f7b83d",
    "caret": "#f7b83d",
    "selection.background": "#f7b83d40",
    "muted.background": "#06080b",
    "muted.foreground": "#9da2a8",
    "accent.background": "#2d3135",
    "accent.foreground": "#eceff2",
    "primary.background": "#f7b83d",
    "primary.hover.background": "#f9c868",
    "primary.active.background": "#e0a52f",
    "primary.foreground": "#1c0e00",
    "secondary.background": "#15191c",
    "secondary.hover.background": "#0d1013",
    "secondary.active.background": "#06080b",
    "secondary.foreground": "#eceff2",
    "button.background": "#15191c",
    "button.hover.background": "#0d1013",
    "button.active.background": "#06080b",
    "button.foreground": "#eceff2",
    "danger.background": "#f66d67",
    "danger.hover.background": "#f88a85",
    "danger.active.background": "#e05a54",
    "danger.foreground": "#06080b",
    "warning.background": "#f7b83d",
    "warning.foreground": "#1c0e00",
    "success.background": "#61cb7c",
    "success.foreground": "#06080b",
    "info.background": "#6ebcfc",
    "info.foreground": "#06080b",
    "popover.background": "#15191c",
    "popover.foreground": "#eceff2",
    "overlay": "#06080bb3",
    "list.background": "#15191c",
    "list.active.background": "#142e43",
    "list.active.border": "#6ebcfc",
    "list.hover.background": "#06080b8c",
    "tab_bar.background": "#06080b",
    "tab.background": "#06080b",
    "tab.active.background": "#06080b",
    "tab.foreground": "#9da2a8",
    "tab.active.foreground": "#eceff2",
    "switch.background": "#2d3135",
    "skeleton.background": "#2d3135",
    "scrollbar.thumb.background": "#484e54",
    "scrollbar.thumb.hover.background": "#9da2a8",
    "window.border": "#2d3135"
  }
}"##;

/// Installs the dark mockup theme. Call once after `gpui_kit::init`.
pub fn install(cx: &mut App) {
    let config: ThemeConfig = serde_json::from_str(THEME).expect("the built-in theme is valid");
    let config = Rc::new(config);
    Theme::update(cx, |theme| theme.apply_config(&config));
}

/// Mockup roles that gpui-kit has no semantic slot for.
pub struct Palette {
    pub paper_2: Hsla,
    pub paper_3: Hsla,
    pub ink: Hsla,
    pub ink_2: Hsla,
    pub muted: Hsla,
    pub rule: Hsla,
    pub rule_2: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub cool: Hsla,
    pub cool_soft: Hsla,
    pub ok: Hsla,
    pub ok_soft: Hsla,
    pub bad: Hsla,
    pub bad_soft: Hsla,
    pub mark_free: Hsla,
    pub mark_other: Hsla,
}

pub static PALETTE: LazyLock<Palette> = LazyLock::new(|| Palette {
    paper_2: rgb(0x15191c).into(),
    paper_3: rgb(0x06080b).into(),
    ink: rgb(0xeceff2).into(),
    ink_2: rgb(0xc3c8cc).into(),
    muted: rgb(0x9da2a8).into(),
    rule: rgb(0x2d3135).into(),
    rule_2: rgb(0x484e54).into(),
    accent: rgb(0xf7b83d).into(),
    accent_soft: rgb(0x38280a).into(),
    cool: rgb(0x6ebcfc).into(),
    cool_soft: rgb(0x142e43).into(),
    ok: rgb(0x61cb7c).into(),
    ok_soft: rgb(0x162519).into(),
    bad: rgb(0xf66d67).into(),
    bad_soft: rgb(0x2f1a18).into(),
    mark_free: rgb(0x25292e).into(),
    mark_other: rgb(0x50565c).into(),
});

pub fn palette() -> &'static Palette {
    &PALETTE
}

/// The ecosystems of the built-in rules, in display order: (id, name, colour).
pub const ECOSYSTEMS: [(&str, &str, u32); 7] = [
    ("js", "JavaScript", 0xb897f0),
    ("rust", "Rust", 0xea86af),
    ("go", "Go", 0x41bdd1),
    ("apple", "Apple", 0x8aace4),
    ("python", "Python", 0xafb151),
    ("jvm", "JVM", 0x51c1a7),
    ("brew", "Homebrew", 0xe5955d),
];

/// The colour of an ecosystem. A rule from rules.d with another ecosystem is grey.
pub fn eco_color(eco: &str) -> Hsla {
    ECOSYSTEMS
        .iter()
        .find(|(id, _, _)| *id == eco)
        .map(|(_, _, hex)| rgb(*hex).into())
        .unwrap_or(PALETTE.mark_other)
}

pub fn eco_name(eco: &str) -> &str {
    ECOSYSTEMS
        .iter()
        .find(|(id, _, _)| *id == eco)
        .map(|(_, name, _)| *name)
        .unwrap_or(eco)
}

pub fn safety_color(safety: Safety) -> Hsla {
    match safety {
        Safety::Safe => PALETTE.ok,
        Safety::Caution => PALETTE.accent,
        Safety::Dangerous => PALETTE.bad,
    }
}

pub fn safety_soft(safety: Safety) -> Hsla {
    match safety {
        Safety::Safe => PALETTE.ok_soft,
        Safety::Caution => PALETTE.accent_soft,
        Safety::Dangerous => PALETTE.bad_soft,
    }
}

/// A treemap tile colour: grey when nothing can be cleaned, amber when all of it can.
pub fn cleanable_share(share: f32) -> Hsla {
    let (a, b): (Rgba, Rgba) = (PALETTE.mark_other.into(), PALETTE.accent.into());
    let t = share.clamp(0.0, 1.0);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
    .into()
}
