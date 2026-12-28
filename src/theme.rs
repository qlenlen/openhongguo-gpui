use gpui::{Hsla, rgb};

/// 红果影院（Hongguo Cinema）暗色主题色板
pub struct Theme;

impl Theme {
    pub fn bg_base() -> Hsla {
        rgb(0x111216).into()
    }

    pub fn bg_sidebar() -> Hsla {
        rgb(0x16181e).into()
    }

    pub fn bg_surface() -> Hsla {
        rgb(0x1d2028).into()
    }

    pub fn bg_surface_hover() -> Hsla {
        rgb(0x262a35).into()
    }

    pub fn bg_elevated() -> Hsla {
        rgb(0x232732).into()
    }

    pub fn bg_input() -> Hsla {
        rgb(0x191c23).into()
    }

    pub fn border() -> Hsla {
        rgb(0x2b303d).into()
    }

    pub fn border_focus() -> Hsla {
        rgb(0xff4d5a).into()
    }

    pub fn accent() -> Hsla {
        rgb(0xff4d5a).into()
    }

    pub fn accent_hover() -> Hsla {
        rgb(0xff6470).into()
    }

    pub fn accent_soft() -> Hsla {
        rgb(0x361c22).into()
    }

    pub fn gold() -> Hsla {
        rgb(0xf5b942).into()
    }

    pub fn text_primary() -> Hsla {
        rgb(0xf3f4f6).into()
    }

    pub fn text_secondary() -> Hsla {
        rgb(0xa0a8b8).into()
    }

    pub fn text_muted() -> Hsla {
        rgb(0x6b7280).into()
    }

    pub fn success() -> Hsla {
        rgb(0x34d399).into()
    }

    pub fn danger() -> Hsla {
        rgb(0xf87171).into()
    }

    pub fn danger_bg() -> Hsla {
        rgb(0x351b1e).into()
    }
}
