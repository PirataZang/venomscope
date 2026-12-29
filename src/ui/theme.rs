//! Cores: três paletas em RGB. Sem truecolor, caem para a escala de 256; com
//! NO_COLOR sobram só negrito, apagado e inverso.

use ratatui::style::{Color, Modifier};

/// Papel de cada cor na tela. `Rgb` é para as ilustrações e degradês.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Bg,
    Pan,
    Sel,
    Fg,
    Dim,
    Line,
    Acc,
    Hi,
    Sec,
    Ok,
    Warn,
    Bad,
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    True,
    Indexed,
    Mono,
}

pub const THEMES: [&str; 3] = ["veneno", "ameixa", "papel"];

// bg, pan, sel, fg, dim, line, acc, hi, sec, ok, warn, bad
const PALETTES: [[u32; 12]; 3] = [
    // veneno: verde-ácido sobre verde-escuro
    [
        0x0c130e, 0x141e16, 0x1e3a26, 0xe9f6ec, 0x8db79b, 0x37543f, 0x56d17a, 0xc7ef5f, 0x63d3c0,
        0x7fe39a, 0xf2c75c, 0xff6f7a,
    ],
    // ameixa: coral sobre roxo-escuro
    [
        0x18111c, 0x221828, 0x46294a, 0xf6eaf0, 0xb8a2b8, 0x5f4763, 0xff8f70, 0xffd27a, 0x7fd6c6,
        0xa5d76e, 0xf2c75c, 0xff7f94,
    ],
    // papel: claro
    [
        0xf3e9ef, 0xffffff, 0xd8f0d0, 0x1a2219, 0x586a56, 0xb4c6b0, 0x1f7a3c, 0x6a7a12, 0x0b6f64,
        0x3b6d12, 0x7a5500, 0xb3213e,
    ],
];

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub depth: Depth,
    /// Índice em [`THEMES`].
    pub pal: usize,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::from_env()
    }
}

impl Theme {
    pub fn from_env() -> Theme {
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        let depth = if !var("NO_COLOR").is_empty() {
            Depth::Mono
        } else if matches!(var("COLORTERM").as_str(), "truecolor" | "24bit") {
            Depth::True
        } else {
            Depth::Indexed
        };
        Theme { depth, pal: 0 }
    }

    pub fn mono(&self) -> bool {
        self.depth == Depth::Mono
    }

    pub fn rgb(&self, ink: Ink) -> (u8, u8, u8) {
        let i = match ink {
            Ink::Bg => 0,
            Ink::Pan => 1,
            Ink::Sel => 2,
            Ink::Fg => 3,
            Ink::Dim => 4,
            Ink::Line => 5,
            Ink::Acc => 6,
            Ink::Hi => 7,
            Ink::Sec => 8,
            Ink::Ok => 9,
            Ink::Warn => 10,
            Ink::Bad => 11,
            Ink::Rgb(r, g, b) => return (r, g, b),
        };
        let [_, r, g, b] = PALETTES[self.pal % PALETTES.len()][i].to_be_bytes();
        (r, g, b)
    }

    pub fn color(&self, ink: Ink) -> Color {
        let (r, g, b) = self.rgb(ink);
        Color::Rgb(r, g, b)
    }

    /// Mistura de `a` (t = 0) para `b` (t = 1).
    pub fn mix(&self, a: Ink, b: Ink, t: f32) -> Ink {
        let (a, b) = (self.rgb(a), self.rgb(b));
        let m = |x: u8, y: u8| (f32::from(x) * (1.0 - t) + f32::from(y) * t).round() as u8;
        Ink::Rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
    }

    /// No modo sem cor, o que resta do papel de cada tinta.
    pub fn mono_mod(ink: Ink) -> Modifier {
        match ink {
            Ink::Acc | Ink::Hi => Modifier::BOLD,
            Ink::Dim | Ink::Line => Modifier::DIM,
            _ => Modifier::empty(),
        }
    }
}

/// Cor mais próxima na escala de 256 (cubo 6x6x6 ou os 24 cinzas).
pub fn indexed(c: Color) -> Color {
    let Color::Rgb(r, g, b) = c else { return c };
    let level = |i: u8| if i == 0 { 0 } else { 55 + 40 * i32::from(i) };
    let near = |v: u8| {
        (0..6u8)
            .min_by_key(|&i| (level(i) - i32::from(v)).abs())
            .unwrap_or(0)
    };
    let dist = |x: i32, y: i32, z: i32| {
        (x - i32::from(r)).pow(2) + (y - i32::from(g)).pow(2) + (z - i32::from(b)).pow(2)
    };
    let (cr, cg, cb) = (near(r), near(g), near(b));
    let avg = (i32::from(r) + i32::from(g) + i32::from(b)) / 3;
    let gray = ((avg - 8 + 5) / 10).clamp(0, 23);
    let gv = 8 + 10 * gray;
    if dist(gv, gv, gv) < dist(level(cr), level(cg), level(cb)) {
        Color::Indexed(232 + gray as u8)
    } else {
        Color::Indexed(16 + 36 * cr + 6 * cg + cb)
    }
}

/// Cor do rank do módulo (por confiabilidade).
pub fn rank_ink(rank: i64) -> Ink {
    match rank {
        500.. => Ink::Ok,
        400 => Ink::Fg,
        300 => Ink::Dim,
        100 | 200 => Ink::Warn,
        _ => Ink::Bad,
    }
}

pub fn type_ink(mtype: &str) -> Ink {
    match mtype {
        "exploit" => Ink::Bad,
        "auxiliary" => Ink::Sec,
        "post" => Ink::Ok,
        "payload" => Ink::Warn,
        "encoder" => Ink::Hi,
        "evasion" => Ink::Acc,
        _ => Ink::Dim,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_hits_known_colors() {
        assert_eq!(indexed(Color::Rgb(0, 0, 0)), Color::Indexed(16));
        assert_eq!(indexed(Color::Rgb(255, 255, 255)), Color::Indexed(231));
        assert_eq!(indexed(Color::Rgb(255, 0, 0)), Color::Indexed(196));
        assert_eq!(indexed(Color::Rgb(128, 128, 128)), Color::Indexed(244));
    }
}
