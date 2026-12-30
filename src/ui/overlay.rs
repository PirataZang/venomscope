//! Janelas por cima da tela: menu de ações, "ir para", ajuda e filtros.

use ratatui::layout::Rect;

use super::canvas::{Canvas, width};
use super::input_at;
use super::theme::Ink;
use crate::app::{App, Dest, FILTERS, Hit, Overlay};

/// Centraliza uma janela de `w`x`h`, escurece o fundo e desenha a moldura.
fn window(c: &mut Canvas, w: u16, h: u16, title: &str, foot: &str) -> Rect {
    c.dim_all();
    let a = c.area();
    let w = w.min(a.width.saturating_sub(2));
    let h = h.min(a.height.saturating_sub(2));
    let x = (a.width - w) / 2;
    let y = (a.height - h) / 2;
    c.hit(a, Hit::Close);
    let r = Rect::new(x, y, w, h);
    c.pane(r, title, "", true, foot)
}

pub fn draw(c: &mut Canvas, app: &App) {
    match app.overlay {
        Some(Overlay::Menu) => menu(c, app),
        Some(Overlay::Palette) => palette(c, app),
        Some(Overlay::Help) => help(c),
        Some(Overlay::Filters) => filters(c, app),
        None => {}
    }
}

fn menu(c: &mut Canvas, app: &App) {
    let acts = app.menu_actions();
    let h = acts.len() as u16 + 2;
    let i = window(c, 44, h, "Ações", "Enter faz · Esc fecha");
    for (n, a) in acts.iter().enumerate() {
        let y = i.y + n as u16;
        let line = Rect::new(i.x, y, i.width, 1);
        if n == app.overlay_cursor {
            c.selected(line, true);
        }
        c.put(i.x, y, a.key, Ink::Acc, true);
        c.put(i.x + 8, y, a.what, Ink::Fg, n == app.overlay_cursor);
        c.hit(line, Hit::MenuRow(n));
    }
}

fn palette(c: &mut Canvas, app: &App) {
    let n = app.palette.len().min(12) as u16;
    let i = window(c, 60, n + 4, "Ir para", "digite · Enter vai · Esc fecha");
    c.put(i.x, i.y, ": ", Ink::Acc, true);
    input_at(c, i.x + 2, i.y, i.width - 2, &app.input, Ink::Fg);
    let start = app.overlay_cursor.saturating_sub(n as usize - 1);
    for (row, d) in app.palette.iter().enumerate().skip(start).take(n as usize) {
        let y = i.y + 2 + (row - start) as u16;
        let line = Rect::new(i.x, y, i.width, 1);
        if row == app.overlay_cursor {
            c.selected(line, true);
        }
        let (kind, label) = app.dest_label(*d);
        let ink = match d {
            Dest::Section(_) => Ink::Acc,
            Dest::Theme(_) => Ink::Hi,
            Dest::Payload(_) => Ink::Sec,
        };
        c.put(i.x, y, &format!("{kind:<8}"), ink, false);
        let room = i.width.saturating_sub(9) as usize;
        c.put(
            i.x + 9,
            y,
            &crate::util::truncate(&label, room),
            Ink::Fg,
            row == app.overlay_cursor,
        );
        c.hit(line, Hit::PaletteRow(row));
    }
}

fn filters(c: &mut Canvas, app: &App) {
    let i = window(
        c,
        56,
        FILTERS.len() as u16 + 3,
        "Filtros",
        "←→ troca · x limpa · Esc fecha",
    );
    for (k, name) in FILTERS.iter().enumerate() {
        let y = i.y + k as u16;
        let line = Rect::new(i.x, y, i.width, 1);
        if k == app.filter_cursor {
            c.selected(line, true);
        }
        c.put(i.x, y, name, Ink::Dim, k == app.filter_cursor);
        let val = app.filter_options(k)[app.filters[k]];
        let vk = if app.filters[k] == 0 {
            Ink::Dim
        } else {
            Ink::Hi
        };
        c.put(i.x + 14, y, "‹ ", Ink::Acc, false);
        c.put(i.x + 16, y, val, vk, true);
        c.right(i.right(), y, " ›", Ink::Acc, false);
        c.hit(line, Hit::FilterRow(k));
    }
    let n = app.visible().len();
    c.put(
        i.x,
        i.bottom() - 1,
        &format!("{n} payloads batem com os filtros"),
        Ink::Sec,
        false,
    );
}

fn help(c: &mut Canvas) {
    const ROWS: &[(&str, &str)] = &[
        ("→ Enter", "entra na próxima coluna / confirma"),
        ("← Esc", "volta por onde veio"),
        ("↑ ↓ j k", "move ou rola"),
        ("1 a 5", "pula para a seção (Tab: próxima)"),
        ("← → no menu", "troca de seção; ↓ entra"),
        ("Enter ← →", "em Gerar: abre o campo e troca a opção"),
        ("/ t x", "busca, filtros, limpa"),
        ("f", "favorita o payload"),
        ("g", "gera o arquivo com o msfvenom"),
        ("y", "copia o comando (Gerar) ou o caminho (Saídas)"),
        ("d", "apaga um arquivo gerado"),
        ("E", "abre a pasta de saída no explorador (Saídas)"),
        ("z", "amplia a coluna em foco"),
        (": Ctrl+P", "ir para payload, seção ou tema"),
        ("Espaço", "o que dá para fazer agora"),
        ("T", "troca o tema (veneno, ameixa, papel)"),
        ("q Ctrl+C", "sai"),
    ];
    let i = window(
        c,
        58,
        ROWS.len() as u16 + 2,
        "Ajuda",
        "qualquer tecla fecha",
    );
    for (n, (k, what)) in ROWS.iter().enumerate() {
        let y = i.y + n as u16;
        c.put(i.x, y, k, Ink::Acc, true);
        c.put(i.x + 13, y, what, Ink::Fg, false);
    }
    let _ = width;
}
