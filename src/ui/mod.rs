//! Desenho das telas. Só lê `App` (e ajusta rolagens); cada parte registra as
//! regiões clicáveis no `Canvas`.

mod art;
pub mod canvas;
mod home;
mod list;
mod overlay;
pub mod theme;

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use crate::app::{App, Edit, Focus, Hit, Sec};
use crate::util::truncate;
use canvas::{Canvas, width};
use theme::Ink;

pub const MIN_W: u16 = 80;
pub const MIN_H: u16 = 24;
/// A partir deste tamanho o menu fica no topo, em blocos; abaixo, no trilho.
const MENU_W: u16 = 110;
const MENU_H: u16 = 32;
/// Moldura, ícone de 4 linhas e nome.
const TILE_H: u16 = 7;

pub fn draw(f: &mut Frame, app: &mut App) {
    let mut c = Canvas {
        buf: f.buffer_mut(),
        t: app.theme,
        hits: Vec::new(),
    };
    let a = c.area();
    c.fill(a, Ink::Bg);
    if a.width < MIN_W || a.height < MIN_H {
        let msg = [
            "Janela pequena demais.".to_string(),
            format!("O venomscope precisa de ao menos {MIN_W}x{MIN_H}."),
            format!("Agora: {}x{}", a.width, a.height),
        ];
        for (y, l) in msg.iter().enumerate() {
            let k = if y == 0 { Ink::Warn } else { Ink::Fg };
            c.put(1, y as u16, l, k, y == 0);
        }
        c.finish();
        app.hits = c.hits;
        return;
    }
    header(&mut c, app);
    app.menu = a.width >= MENU_W && a.height >= MENU_H;
    let mut r = Rect::new(0, 1, a.width, a.height - 2);
    let zoomed = app.zoom && app.sec.has_detail() && app.foc != Focus::Rail;
    if app.menu && !zoomed {
        menu(&mut c, app, Rect::new(0, 1, a.width, TILE_H));
        r = Rect::new(0, 1 + TILE_H, a.width, r.height - TILE_H);
    }
    body(&mut c, app, r);
    footer(&mut c, app);
    overlay::draw(&mut c, app);
    c.finish();
    app.hits = c.hits;
}

/// Nome do payload sem o prefixo `payload/`.
pub fn short(fullname: &str) -> &str {
    fullname.strip_prefix("payload/").unwrap_or(fullname)
}

fn header(c: &mut Canvas, app: &App) {
    let w = c.area().width;
    c.fill(Rect::new(0, 0, w, 1), Ink::Pan);
    let x = c.pill(0, 0, "venomscope", Ink::Acc);
    let sec = app.sec.label();
    c.put(x, 0, sec, Ink::Fg, true);
    // nome do payload aberto, quando há um
    let name = match app.sec {
        Sec::Gerar => app.build.as_ref().map(|b| b.payload.clone()),
        Sec::Busca | Sec::Favoritos if app.foc == Focus::Detail => {
            app.current().map(|m| short(&m.fullname).to_string())
        }
        _ => None,
    };
    let right = format!("{} payloads ", app.modules.len());
    c.right(w, 0, &right, Ink::Dim, false);
    if let Some(n) = name {
        let x = x + width(sec);
        let room = (w - x).saturating_sub(width(&right) + 4);
        c.put(
            x,
            0,
            &format!(" › {}", truncate(&n, room as usize)),
            Ink::Fg,
            true,
        );
    }
}

// ─── menu em blocos ──────────────────────────────────────────────────────────

fn count(app: &App, s: Sec) -> usize {
    match s {
        Sec::Busca => app.modules.len(),
        Sec::Favoritos => app.favs.len(),
        Sec::Saidas => app.outputs.len(),
        _ => 0,
    }
}

/// Cor do grupo de cada seção.
fn group_ink(s: Sec) -> Ink {
    match s.group() {
        "GERAL" => Ink::Acc,
        "PAYLOADS" => Ink::Sec,
        "CRIAR" => Ink::Hi,
        _ => Ink::Ok,
    }
}

/// Menu em blocos: um por seção, ícone, número e contagem. Só o aberto tem cor.
fn menu(c: &mut Canvas, app: &App, r: Rect) {
    let n = Sec::ALL.len() as u16;
    for (i, s) in Sec::ALL.into_iter().enumerate() {
        let k = i as u16;
        let x = r.x + r.width * k / n;
        let t = Rect::new(x, r.y, r.x + r.width * (k + 1) / n - x, r.height);
        let cur = s == app.sec;
        let ink = if cur && app.foc == Focus::Rail {
            Ink::Acc
        } else {
            group_ink(s)
        };
        if cur && app.foc == Focus::Rail {
            c.pane(t, "", "", true, "");
        } else {
            c.frame(t, if cur { ink } else { Ink::Line });
        }
        let num = if cur { ink } else { Ink::Dim };
        c.put(t.x + 1, t.y, &format!(" {} ", i + 1), num, cur);
        if let q @ 1.. = count(app, s) {
            c.right(t.right() - 1, t.y, &format!(" {q} "), num, false);
        }
        icon(c, t.x + (t.width - 10) / 2, t.y + 1, i, ink, cur, app.tick);
        let pad = (t.width - 2 - width(s.label())) / 2;
        let y = t.y + 5;
        if cur {
            let room = (t.width - 2 - pad) as usize;
            let bar = format!("{:pad$}{:<room$}", "", s.label(), pad = pad as usize);
            c.bar_label(t.x + 1, y, &bar, ink);
        } else {
            c.put(t.x + 1 + pad, y, s.label(), Ink::Dim, false);
        }
        c.hit(t, Hit::Section(i));
    }
}

/// Ícone do menu. No da seção aberta, um brilho atravessa o desenho na diagonal.
fn icon(c: &mut Canvas, x: u16, y: u16, i: usize, group: Ink, cur: bool, tick: usize) {
    let t = c.t;
    c.pixels(x, y, &art::MENU[i], |p, diag| {
        let k = match p {
            b'a' if cur && (tick % 40).abs_diff(diag) < 2 => t.mix(group, Ink::Fg, 0.7),
            b'a' => group,
            b'b' => t.mix(group, Ink::Pan, 0.5),
            b'w' => Ink::Fg,
            b's' => Ink::Ok,
            b'y' => Ink::Hi,
            b'r' => Ink::Bad,
            b'd' if !t.mono() => return Some(Ink::Bg),
            _ => return None,
        };
        Some(if cur {
            k
        } else {
            t.mix(t.mix(k, Ink::Dim, 0.6), Ink::Pan, 0.45)
        })
    });
}

// ─── corpo ───────────────────────────────────────────────────────────────────

fn body(c: &mut Canvas, app: &mut App, r: Rect) {
    let has_detail = app.sec.has_detail();
    if app.zoom && has_detail && app.foc != Focus::Rail {
        match app.foc {
            Focus::Detail => detail(c, app, r),
            _ => main_column(c, app, r),
        }
        return;
    }
    let side = if app.menu { 0 } else { 20 };
    if side > 0 {
        rail(c, app, Rect::new(r.x, r.y, side, r.height));
    }
    let inner = Rect::new(r.x + side, r.y, r.width - side, r.height);
    if !has_detail {
        main_column(c, app, inner);
        return;
    }
    if inner.width < 86 {
        if app.foc == Focus::Detail {
            detail(c, app, inner);
        } else {
            main_column(c, app, inner);
        }
        return;
    }
    let share = if app.foc == Focus::Detail { 46 } else { 58 };
    let mw = inner.width * share / 100;
    main_column(c, app, Rect::new(inner.x, inner.y, mw, inner.height));
    detail(
        c,
        app,
        Rect::new(inner.x + mw, inner.y, inner.width - mw, inner.height),
    );
}

fn main_column(c: &mut Canvas, app: &mut App, r: Rect) {
    match app.sec {
        Sec::Inicio => home::draw(c, app, r),
        Sec::Busca | Sec::Favoritos => list::modules(c, app, r),
        Sec::Gerar => list::gerar(c, app, r),
        Sec::Saidas => list::saidas(c, app, r),
    }
}

fn detail(c: &mut Canvas, app: &mut App, r: Rect) {
    match app.sec {
        Sec::Gerar => list::gerar_pane(c, app, r),
        _ => list::detail(c, app, r),
    }
}

/// Trilho lateral (só quando o menu do topo não cabe).
fn rail(c: &mut Canvas, app: &App, r: Rect) {
    let on = app.foc == Focus::Rail;
    let i = c.pane(r, "venomscope", "", on, "");
    let mut y = i.y;
    let mut group = "";
    for (n, s) in Sec::ALL.into_iter().enumerate() {
        if s.group() != group {
            if !group.is_empty() {
                y += 1;
            }
            group = s.group();
            c.put(i.x, y, group, Ink::Sec, true);
            y += 1;
        }
        let line = Rect::new(i.x, y, i.width, 1);
        let cur = s == app.sec;
        if cur {
            c.selected(line, true);
        }
        let k = if cur { Ink::Fg } else { Ink::Dim };
        let num = if cur { Ink::Acc } else { Ink::Dim };
        c.put(i.x + 1, y, &(n + 1).to_string(), num, cur);
        c.put(i.x + 3, y, s.label(), k, cur);
        if let q @ 1.. = count(app, s) {
            c.right(i.right(), y, &q.to_string(), Ink::Dim, false);
        }
        c.hit(line, Hit::Section(n));
        y += 1;
    }
}

fn footer(c: &mut Canvas, app: &App) {
    let a = c.area();
    let y = a.height - 1;
    c.fill(Rect::new(0, y, a.width, 1), Ink::Pan);
    let (mode, k) = match (app.edit, app.foc) {
        (Some(Edit::Choice), _) => ("ESCOLHER", Ink::Hi),
        (Some(_), _) => ("ESCREVER", Ink::Hi),
        (_, Focus::Rail) if app.menu => ("MENU", Ink::Acc),
        (_, Focus::Rail) => ("TRILHO", Ink::Acc),
        (_, Focus::Main) => ("LISTA", Ink::Acc),
        (_, Focus::Detail) => ("DETALHE", Ink::Sec),
    };
    let mut x = c.pill(0, y, mode, k);
    if let Some(e) = app.edit {
        let hint: &[(&str, &str)] = match e {
            Edit::Query => &[
                ("digite", "filtra na hora"),
                ("Enter", "aplica"),
                ("Ctrl+U", "apaga"),
            ],
            Edit::Field => &[("Enter", "salva"), ("Esc", "desiste"), ("Ctrl+U", "apaga")],
            Edit::Choice => &[("←→", "troca"), ("Enter", "confirma"), ("Esc", "desiste")],
        };
        for (key, what) in hint {
            x = hint_at(c, x, y, key, what);
        }
        return;
    }
    if let Some(s) = app.status() {
        let s = truncate(s, a.width.saturating_sub(x) as usize);
        c.put(x, y, &s, Ink::Hi, true);
        return;
    }
    let fixed = |k: &KeyCode| matches!(k, KeyCode::Char(' ' | '?'));
    let (pinned, rest): (Vec<_>, Vec<_>) = app.actions().into_iter().partition(|a| fixed(&a.code));
    let mut end = a.width;
    for p in &pinned {
        let w = width(p.key) + width(p.what) + 2;
        end -= w;
        hint_at(c, end, y, p.key, p.what);
        c.hit(Rect::new(end, y, w - 1, 1), Hit::Key(p.code));
        end -= 1;
    }
    for p in &rest {
        let w = width(p.key) + width(p.what) + 1;
        if x + w > end {
            break;
        }
        c.hit(Rect::new(x, y, w, 1), Hit::Key(p.code));
        x = hint_at(c, x, y, p.key, p.what);
    }
}

pub fn hint_at(c: &mut Canvas, x: u16, y: u16, key: &str, what: &str) -> u16 {
    c.put(x, y, key, Ink::Acc, true);
    let x = x + width(key) + 1;
    c.put(x, y, what, Ink::Dim, false);
    x + width(what) + 2
}

/// Campo de texto com cursor; mostra o fim quando o valor não cabe.
pub fn input_at(c: &mut Canvas, x: u16, y: u16, w: u16, text: &str, ink: Ink) {
    let s = crate::util::truncate_left(text, w.saturating_sub(1) as usize);
    c.put(x, y, &s, ink, false);
    c.put(x + width(&s), y, "▏", Ink::Acc, true);
}
