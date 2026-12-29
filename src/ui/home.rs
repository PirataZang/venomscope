//! Tela inicial: logo, frasco, payloads recentes e um retrato do catálogo.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::canvas::{Canvas, width};
use super::theme::Ink;
use super::{art, short};
use crate::app::{App, Focus, Hit};
use crate::util::{truncate, truncate_left};

pub fn draw(c: &mut Canvas, app: &mut App, r: Rect) {
    let tall = r.height >= 28;
    let bh = if tall { 10 } else { 5 };
    let total = app.modules.len();
    let foot = format!("{total} payloads no catálogo do Metasploit");
    let i = c.pane(
        Rect::new(r.x, r.y, r.width, bh),
        "",
        "msfvenom",
        false,
        &foot,
    );
    c.logo(i.x + i.width.saturating_sub(50) / 2, i.y + u16::from(tall));
    if tall && i.width >= 16 {
        c.art(i.x + (i.width - 16) / 2, i.y + 4, &art::VIAL);
    }

    let left = r.width * 54 / 100;
    let (y, h) = (r.y + bh, r.height - bh);
    recents(c, app, Rect::new(r.x, y, left, h));
    catalog(c, app, Rect::new(r.x + left, y, r.width - left, h));
}

fn recents(c: &mut Canvas, app: &App, r: Rect) {
    let on = app.foc == Focus::Main;
    let i = c.pane(r, "Recentes", "", on, "");
    let list = app.recent_payloads();
    if list.is_empty() {
        c.put(i.x, i.y, "O que você montar em Gerar", Ink::Dim, false);
        c.put(i.x, i.y + 1, "aparece aqui.", Ink::Dim, false);
    }
    for (n, &idx) in list.iter().enumerate() {
        if n as u16 >= i.height.saturating_sub(6) {
            break;
        }
        let m = &app.modules[idx];
        let line = Rect::new(i.x, i.y + n as u16, i.width, 1);
        let sel = n == app.cursor();
        if sel {
            c.selected(line, on);
        }
        c.put(i.x, line.y, "▌", Ink::Hi, false);
        let room = i.width.saturating_sub(10) as usize;
        c.put(
            i.x + 2,
            line.y,
            &truncate_left(short(&m.fullname), room),
            Ink::Fg,
            sel,
        );
        c.hit(line, Hit::Row(n));
    }
    let y = i.y + 7;
    if i.height < 12 {
        return;
    }
    c.put(i.x, y, "Atalhos", Ink::Sec, true);
    for (n, (key, code, what)) in [
        ("/", '/', "buscar payload"),
        ("2", '2', "lista completa"),
        (":", ':', "ir para qualquer coisa"),
        ("?", '?', "todas as teclas"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = y + 1 + n as u16;
        c.put(i.x, y, key, Ink::Acc, true);
        c.put(
            i.x + 8,
            y,
            &truncate(what, i.width.saturating_sub(8) as usize),
            Ink::Dim,
            false,
        );
        c.hit(Rect::new(i.x, y, i.width, 1), Hit::Key(KeyCode::Char(code)));
    }
}

/// Quantos payloads há por plataforma, em barras.
fn catalog(c: &mut Canvas, app: &App, r: Rect) {
    let i = c.pane(r, "Catálogo", &app.modules.len().to_string(), false, "");
    if app.modules.is_empty() {
        let msg = "Catálogo vazio. Rode o msfconsole uma vez para gerar o cache dos módulos.";
        for (n, l) in crate::util::wrap(msg, i.width as usize).iter().enumerate() {
            c.put(i.x, i.y + n as u16, l, Ink::Warn, false);
        }
        return;
    }
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for m in &app.modules {
        let plat = m.fullname.split('/').nth(1).unwrap_or("outros");
        match counts.iter_mut().find(|x| x.0 == plat) {
            Some(x) => x.1 += 1,
            None => counts.push((plat, 1)),
        }
    }
    counts.sort_by_key(|x| std::cmp::Reverse(x.1));
    counts.truncate(i.height as usize / 2);
    let max = counts.first().map_or(1, |x| x.1) as f32;
    for (n, (t, q)) in counts.iter().enumerate() {
        let y = i.y + n as u16 * 2;
        if y >= i.bottom() {
            break;
        }
        c.put(i.x, y, &truncate(t, 10), Ink::Sec, false);
        c.bar(i.x + 11, y, i.width.saturating_sub(17), *q as f32 / max);
        c.right(i.right(), y, &q.to_string(), Ink::Fg, false);
    }
    let _ = width;
}
