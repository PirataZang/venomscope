//! Desenho direto na grade de células: texto, painéis, barras e ilustrações.
//! Tudo é cortado na borda da tela, então nenhuma tela precisa conferir largura.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::art::{self, Art};
use super::theme::{Depth, Ink, Theme, indexed};
use crate::app::Hit;
use crate::util::{clean_char, truncate};

/// Pedaço de texto de uma linha: texto, tinta e negrito.
pub type Seg = (String, Ink, bool);
pub type Row = Vec<Seg>;

pub fn width(s: &str) -> u16 {
    s.width() as u16
}

pub struct Canvas<'a> {
    pub buf: &'a mut Buffer,
    pub t: Theme,
    pub hits: Vec<(Rect, Hit)>,
}

impl Canvas<'_> {
    pub fn area(&self) -> Rect {
        self.buf.area
    }

    /// Escreve sem mexer no fundo. Controles viram `·`.
    pub fn put(&mut self, x: u16, y: u16, s: &str, ink: Ink, bold: bool) {
        self.write(x, y, s, ink, None, bold);
    }

    fn write(&mut self, mut x: u16, y: u16, s: &str, ink: Ink, bg: Option<Ink>, bold: bool) {
        let a = self.buf.area;
        if y >= a.bottom() {
            return;
        }
        for c in s.chars().map(clean_char) {
            let w = c.width().unwrap_or(0) as u16;
            if w == 0 {
                continue;
            }
            if x + w > a.right() {
                return;
            }
            let cell = &mut self.buf[(x, y)];
            cell.set_char(c);
            cell.modifier &= Modifier::REVERSED;
            if bold {
                cell.modifier |= Modifier::BOLD;
            }
            if self.t.mono() {
                cell.modifier |= Theme::mono_mod(ink);
                if bg.is_some() {
                    cell.modifier |= Modifier::REVERSED;
                }
            } else {
                cell.fg = self.t.color(ink);
                if let Some(b) = bg {
                    cell.bg = self.t.color(b);
                }
            }
            if w == 2 {
                self.buf[(x + 1, y)].set_symbol(" ");
            }
            x += w;
        }
    }

    /// Escreve uma linha de pedaços e corta em `w` colunas.
    pub fn row(&mut self, x: u16, y: u16, w: u16, row: &[Seg]) {
        let mut cx = x;
        for (s, ink, bold) in row {
            let left = (x + w).saturating_sub(cx);
            let s = truncate(s, left as usize);
            if left > 0 {
                self.put(cx, y, &s, *ink, *bold);
            }
            cx += width(&s);
        }
    }

    pub fn right(&mut self, end: u16, y: u16, s: &str, ink: Ink, bold: bool) {
        self.put(end.saturating_sub(width(s)), y, s, ink, bold);
    }

    pub fn fill(&mut self, r: Rect, bg: Ink) {
        let r = r.intersection(self.buf.area);
        for y in r.top()..r.bottom() {
            for x in r.left()..r.right() {
                let cell = &mut self.buf[(x, y)];
                cell.reset();
                if !self.t.mono() {
                    cell.fg = self.t.color(Ink::Fg);
                    cell.bg = self.t.color(bg);
                } else if bg == Ink::Sel {
                    cell.modifier = Modifier::REVERSED;
                }
            }
        }
    }

    pub fn hit(&mut self, r: Rect, h: Hit) {
        self.hits.push((r, h));
    }

    /// Etiqueta preenchida. Devolve a coluna logo depois dela.
    pub fn pill(&mut self, x: u16, y: u16, s: &str, ink: Ink) -> u16 {
        self.write(x, y, &format!(" {s} "), Ink::Bg, Some(ink), true);
        x + width(s) + 3
    }

    /// Texto numa barra cheia, sem respiro próprio.
    pub fn bar_label(&mut self, x: u16, y: u16, s: &str, ink: Ink) {
        self.write(x, y, s, Ink::Bg, Some(ink), true);
    }

    /// Fundo e marcador da linha selecionada; `r` é a linha dentro do painel.
    pub fn selected(&mut self, r: Rect, focused: bool) {
        let x = r.x.saturating_sub(1);
        self.fill(Rect::new(x, r.y, r.width + 2, 1), Ink::Sel);
        self.put(
            x,
            r.y,
            "▌",
            if focused { Ink::Acc } else { Ink::Dim },
            false,
        );
    }

    /// Barra horizontal em degradê, `frac` de 0 a 1.
    pub fn bar(&mut self, x: u16, y: u16, w: u16, frac: f32) {
        let n = (frac.clamp(0.0, 1.0) * f32::from(w)).round() as u16;
        for i in 0..w {
            if i < n {
                let k = self.t.mix(Ink::Acc, Ink::Hi, f32::from(i) / f32::from(w));
                self.put(x + i, y, "━", k, false);
            } else {
                self.put(x + i, y, "─", Ink::Line, false);
            }
        }
    }

    /// Caixa arredondada de uma cor só, com fundo de painel. `r` tem ao menos 2x2.
    pub fn frame(&mut self, r: Rect, ink: Ink) {
        self.fill(r, Ink::Pan);
        let (x, y, w, h) = (r.x, r.y, r.width, r.height);
        let bar = "─".repeat(w as usize - 2);
        self.put(x, y, &format!("╭{bar}╮"), ink, false);
        self.put(x, y + h - 1, &format!("╰{bar}╯"), ink, false);
        for i in 1..h - 1 {
            self.put(x, y + i, "│", ink, false);
            self.put(x + w - 1, y + i, "│", ink, false);
        }
    }

    /// Painel arredondado com título, contagem à direita e nota no rodapé.
    /// Devolve a área interna, com uma coluna de respiro de cada lado.
    pub fn pane(&mut self, r: Rect, title: &str, info: &str, on: bool, foot: &str) -> Rect {
        let r = r.intersection(self.buf.area);
        if r.width < 6 || r.height < 2 {
            return Rect::new(r.x, r.y, 0, 0);
        }
        self.frame(r, if on { Ink::Acc } else { Ink::Line });
        let (x, y, w, h) = (r.x, r.y, r.width, r.height);
        if on {
            for i in 1..w - 1 {
                let k = self.t.mix(Ink::Acc, Ink::Hi, f32::from(i) / f32::from(w));
                self.put(x + i, y, "─", k, false);
            }
        }
        let title = truncate(title, w as usize - 6);
        if !title.is_empty() {
            let k = if on { Ink::Acc } else { Ink::Fg };
            self.put(x + 2, y, &format!(" {title} "), k, true);
        }
        if !info.is_empty() && width(&title) + width(info) + 9 < w {
            let k = if on { Ink::Hi } else { Ink::Dim };
            self.right(x + w - 2, y, &format!(" {info} "), k, false);
        }
        if !foot.is_empty() {
            let foot = truncate(foot, w as usize - 6);
            self.put(x + 2, y + h - 1, &format!(" {foot} "), Ink::Sec, false);
        }
        Rect::new(x + 2, y + 1, w - 4, h - 2)
    }

    pub fn art(&mut self, x: u16, y: u16, a: &Art) {
        self.pixels(x, y, &a.rows, |c, _| {
            a.ink
                .iter()
                .find(|i| i.0 == char::from(c))
                .map(|&(_, (r, g, b))| Ink::Rgb(r, g, b))
        });
    }

    /// Junta duas linhas de pixels em cada linha da tela. `ink` recebe a letra e a
    /// diagonal (x + y) do pixel; `None` é transparente. Pede um número par de linhas.
    pub fn pixels(
        &mut self,
        x: u16,
        y: u16,
        rows: &[&str],
        ink: impl Fn(u8, usize) -> Option<Ink>,
    ) {
        for (n, pair) in rows.chunks(2).enumerate() {
            for (i, (&u, &d)) in pair[0]
                .as_bytes()
                .iter()
                .zip(pair[1].as_bytes())
                .enumerate()
            {
                let (cx, cy) = (x + i as u16, y + n as u16);
                match (ink(u, i + n * 2), ink(d, i + n * 2 + 1)) {
                    (Some(_), Some(_)) if self.t.mono() => self.put(cx, cy, "█", Ink::Fg, false),
                    (Some(u), Some(d)) => self.write(cx, cy, "▀", u, Some(d), false),
                    (Some(u), None) => self.put(cx, cy, "▀", u, false),
                    (None, Some(d)) => self.put(cx, cy, "▄", d, false),
                    _ => {}
                }
            }
        }
    }

    /// `VENOMSCOPE` em blocos, por 3 linhas.
    pub fn logo(&mut self, x: u16, y: u16) {
        let mut cx = x;
        for l in "VENOMSCOPE".chars() {
            let g = art::glyph(l);
            for i in 0..g[0].len() {
                let k = self.t.mix(Ink::Acc, Ink::Hi, f32::from(cx - x) / 50.0);
                for r in 0..3 {
                    let lit = |n: usize| g[n].as_bytes()[i] == b'1';
                    let s = match (lit(r * 2), lit(r * 2 + 1)) {
                        (true, true) => "█",
                        (true, false) => "▀",
                        (false, true) => "▄",
                        _ => continue,
                    };
                    self.put(cx, y + r as u16, s, k, false);
                }
                cx += 1;
            }
            cx += 1;
        }
    }

    /// Escurece o que já está na tela, para uma janela aparecer por cima.
    pub fn dim_all(&mut self) {
        for cell in &mut self.buf.content {
            if self.t.mono() {
                cell.modifier = Modifier::DIM;
                continue;
            }
            for c in [&mut cell.fg, &mut cell.bg] {
                if let Color::Rgb(r, g, b) = *c {
                    *c = self.t.color(self.t.mix(Ink::Rgb(r, g, b), Ink::Bg, 0.55));
                }
            }
        }
    }

    /// Último passo do quadro: adapta as cores ao que o terminal aguenta.
    pub fn finish(&mut self) {
        if self.t.depth == Depth::Indexed {
            for cell in &mut self.buf.content {
                cell.fg = indexed(cell.fg);
                cell.bg = indexed(cell.bg);
            }
        }
    }
}

/// Deslocamento de rolagem que mantém `selected` visível numa janela de `height`.
pub fn scroll_offset(offset: usize, selected: usize, height: usize, len: usize) -> usize {
    if len == 0 || height == 0 {
        return 0;
    }
    let mut off = offset.min(len.saturating_sub(1));
    if selected < off {
        off = selected;
    } else if selected >= off + height {
        off = selected + 1 - height;
    }
    off.min(len.saturating_sub(height.min(len)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_keeps_selection() {
        assert_eq!(scroll_offset(0, 0, 5, 20), 0);
        assert_eq!(scroll_offset(0, 7, 5, 20), 3);
        assert_eq!(scroll_offset(10, 2, 5, 20), 2);
        assert_eq!(scroll_offset(0, 0, 5, 0), 0);
    }
}
