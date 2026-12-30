//! Coluna principal: lista de payloads, formulário de Gerar e a tela de Saídas.

use ratatui::layout::Rect;

use super::canvas::{Canvas, scroll_offset, width};
use super::theme::Ink;
use super::{art, input_at, short};
use crate::app::{App, Focus, Hit, Sec, arch_of};
use crate::store::human_size;
use crate::util::{truncate, truncate_left, wrap};
use crate::venom::{self, FieldId, Item};

/// Cor de um payload pela plataforma (primeira parte do caminho).
fn plat_ink(fullname: &str) -> Ink {
    match fullname.split('/').next().unwrap_or("") {
        "windows" => Ink::Sec,
        "linux" | "bsd" | "solaris" => Ink::Ok,
        "osx" | "apple_ios" | "android" => Ink::Hi,
        "php" | "python" | "java" | "nodejs" => Ink::Acc,
        _ => Ink::Dim,
    }
}

// ─── Busca / Favoritos ───────────────────────────────────────────────────────

pub fn modules(c: &mut Canvas, app: &mut App, r: Rect) {
    // caixa de busca
    let editing = app.edit == Some(crate::app::Edit::Query);
    let foot = if app.filters_active() {
        "x limpa".to_string()
    } else {
        String::new()
    };
    let b = c.pane(
        Rect::new(r.x, r.y, r.width, 3),
        "",
        "t filtros",
        false,
        &foot,
    );
    if editing {
        c.put(b.x, b.y, "/ ", Ink::Acc, true);
        input_at(c, b.x + 2, b.y, b.width - 2, &app.input, Ink::Fg);
    } else if app.query.is_empty() {
        c.put(
            b.x,
            b.y,
            "/ buscar payload (nome, plataforma, descrição)",
            Ink::Dim,
            false,
        );
    } else {
        c.put(
            b.x,
            b.y,
            &format!("/ {}", truncate(&app.query, b.width as usize - 2)),
            Ink::Fg,
            false,
        );
    }

    let on = app.foc == Focus::Main;
    let vis = app.visible();
    let title = if app.sec == Sec::Favoritos {
        "Favoritos"
    } else {
        "Payloads"
    };
    let info = format!("{}", vis.len());
    let lr = Rect::new(r.x, r.y + 3, r.width, r.height.saturating_sub(3));
    let i = c.pane(lr, title, &info, on, "");
    if vis.is_empty() {
        let msg = if app.sec == Sec::Favoritos {
            "Nenhum favorito ainda. Em Busca, f marca um payload."
        } else {
            "Nada encontrado. Esc limpa a busca."
        };
        c.art(i.x, i.y + 1, &art::VIAL);
        for (n, l) in wrap(msg, i.width.saturating_sub(18) as usize)
            .iter()
            .enumerate()
        {
            c.put(i.x + 18, i.y + 1 + n as u16, l, Ink::Dim, false);
        }
        return;
    }
    let viewport = i.height as usize;
    let sec = app.sec_index();
    let off = scroll_offset(app.off[sec], app.cursor(), viewport, vis.len());
    app.off[sec] = off;
    for (row, &idx) in vis.iter().enumerate().skip(off).take(viewport) {
        let m = &app.modules[idx];
        let y = i.y + (row - off) as u16;
        let line = Rect::new(i.x, y, i.width, 1);
        let sel = row == app.cursor();
        if sel {
            c.selected(line, on);
        }
        c.put(i.x, y, "▌", plat_ink(&m.fullname), false);
        let fav = if app.is_fav(&m.fullname) { "★ " } else { "" };
        let room = i.width.saturating_sub(10) as usize;
        let name = format!("{fav}{}", short(&m.fullname));
        c.put(i.x + 2, y, &truncate_left(&name, room), Ink::Fg, sel);
        c.right(i.right(), y, arch_of(&m.fullname), Ink::Dim, false);
        c.hit(line, Hit::Row(row));
    }
}

/// Terceira coluna das listas: o que o payload é e o que ele pede.
pub fn detail(c: &mut Canvas, app: &mut App, r: Rect) {
    let on = app.foc == Focus::Detail;
    let Some(m) = app.current() else {
        c.pane(r, "Payload", "", on, "");
        return;
    };
    let i = c.pane(r, "Payload", "", on, "Enter monta");
    c.put(
        i.x,
        i.y,
        &truncate(short(&m.fullname), i.width as usize),
        Ink::Fg,
        true,
    );
    let mut y = i.y + 2;
    let put_kv = |c: &mut Canvas, y: u16, k: &str, v: &str, ink: Ink| {
        c.put(i.x, y, k, Ink::Dim, false);
        c.put(
            i.x + 12,
            y,
            &truncate(v, i.width.saturating_sub(12) as usize),
            ink,
            false,
        );
    };
    let plat = if m.platform.is_empty() {
        "—"
    } else {
        &m.platform
    };
    put_kv(c, y, "Plataforma", plat, Ink::Fg);
    y += 1;
    put_kv(c, y, "Arch", arch_of(&m.fullname), Ink::Fg);
    y += 1;
    let kind = if m.fullname.contains("reverse") {
        "reverse — o alvo conecta de volta (precisa de LHOST)"
    } else if m.fullname.contains("bind") {
        "bind — escuta uma porta no alvo (precisa de LPORT)"
    } else if m.fullname.contains("exec") {
        "exec — roda um comando no alvo"
    } else {
        "stageless ou utilitário"
    };
    put_kv(c, y, "Conexão", kind, Ink::Sec);
    y += 2;
    c.put(i.x, y, "Descrição (original)", Ink::Sec, true);
    y += 1;
    let scroll = app.detail_scroll;
    let lines = wrap(&m.description, i.width as usize);
    for l in lines
        .iter()
        .skip(scroll)
        .take(i.bottom().saturating_sub(y) as usize)
    {
        c.put(i.x, y, l, Ink::Dim, false);
        y += 1;
    }
    c.hit(r, Hit::Detail);
}

// ─── Gerar ───────────────────────────────────────────────────────────────────

pub fn gerar(c: &mut Canvas, app: &mut App, r: Rect) {
    let on = app.foc == Focus::Main;
    let Some(build) = app.build.clone() else {
        let i = c.pane(r, "Gerar", "", on, "");
        c.art(i.x, i.y + 1, &art::VIAL);
        let msg = "Escolha um payload na Busca e tecle Enter para montar aqui.";
        for (n, l) in wrap(msg, i.width.saturating_sub(18) as usize)
            .iter()
            .enumerate()
        {
            c.put(i.x + 18, i.y + 1 + n as u16, l, Ink::Dim, false);
        }
        return;
    };
    let miss = build.missing();
    let foot = if miss.is_empty() {
        "g gera o arquivo".to_string()
    } else {
        format!("falta {}", miss.join(", "))
    };
    let i = c.pane(r, "Gerar", short(&build.payload), on, &foot);
    let items = build.items();
    let mut y = i.y;
    for (n, it) in items.iter().enumerate() {
        if y >= i.bottom() {
            break;
        }
        match it {
            Item::Group(g) => {
                if n > 0 {
                    y += 1;
                }
                c.put(i.x, y, g, Ink::Sec, true);
            }
            Item::Field {
                id,
                label,
                value,
                choice,
                required,
            } => {
                let line = Rect::new(i.x, y, i.width, 1);
                let sel = n == app.gerar_sel;
                if sel {
                    c.selected(line, on);
                }
                let choosing =
                    app.edit == Some(crate::app::Edit::Choice) && app.edit_field == Some(*id);
                let lk = if choosing {
                    Ink::Hi
                } else if *required && value.trim().is_empty() {
                    Ink::Warn
                } else {
                    Ink::Fg
                };
                c.put(i.x, y, &truncate(label, 12), lk, sel);
                let vx = i.x + 13;
                let vw = i.right().saturating_sub(vx);
                let editing =
                    app.edit == Some(crate::app::Edit::Field) && app.edit_field == Some(*id);
                if editing {
                    input_at(c, vx, y, vw, &app.input, Ink::Fg);
                } else if choosing {
                    let v = truncate(value, vw.saturating_sub(6) as usize);
                    c.pill(vx, y, &format!("‹ {v} ›"), Ink::Hi);
                } else if *choice {
                    let v = truncate(value, vw.saturating_sub(2) as usize);
                    c.put(vx, y, &v, Ink::Hi, sel);
                    c.right(i.right(), y, "▾", Ink::Dim, false);
                } else {
                    let (txt, ink) = if value.trim().is_empty() {
                        (placeholder(*id, *required), Ink::Dim)
                    } else {
                        (value.clone(), Ink::Fg)
                    };
                    c.put(vx, y, &truncate(&txt, vw as usize), ink, false);
                }
                c.hit(line, Hit::Row(n));
            }
        }
        y += 1;
    }
    let _ = width;
}

fn placeholder(id: FieldId, required: bool) -> String {
    match id {
        FieldId::Bad => "nenhum (ex.: \\x00\\x0a)".into(),
        FieldId::Iter => "0".into(),
        FieldId::Nops | FieldId::Space | FieldId::EncSpace => "bytes".into(),
        FieldId::Template | FieldId::AddCode => "caminho do arquivo".into(),
        _ if required => "obrigatório".into(),
        _ => "opcional".into(),
    }
}

/// Painel da direita na tela Gerar: identidade e o comando do msfvenom.
pub fn gerar_pane(c: &mut Canvas, app: &mut App, r: Rect) {
    let Some(build) = app.build.clone() else {
        c.pane(r, "Comando", "", false, "");
        return;
    };
    // metade de cima: identidade
    let top = Rect::new(r.x, r.y, r.width, r.height.saturating_sub(r.height / 2));
    let i = c.pane(top, "Payload", arch_of(&build.payload), false, "");
    c.art(i.x, i.y, &art::VIAL);
    let tx = i.x + 18;
    let tw = i.right().saturating_sub(tx);
    c.put(
        tx,
        i.y,
        &truncate(&build.payload, tw as usize),
        Ink::Fg,
        true,
    );
    c.put(tx, i.y + 2, "Formato", Ink::Dim, false);
    c.put(tx, i.y + 3, venom::FORMATS[build.format].0, Ink::Hi, false);
    c.put(tx, i.y + 4, "Encoder", Ink::Dim, false);
    c.put(tx, i.y + 5, venom::ENCODERS[build.encoder], Ink::Sec, false);

    // metade de baixo: o comando pronto
    let name = venom::safe_name(&build.outfile, "payload.bin");
    let shown = app
        .store
        .output_path(&name)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("saida/{name}"));
    let bot = Rect::new(r.x, i.bottom() + 1, r.width, r.height / 2);
    let j = c.pane(
        bot,
        "Comando",
        "y copia",
        false,
        "grava em Documentos/venomscope/saida",
    );
    let line = build.command_line(&shown);
    for (n, l) in wrap(&line, j.width as usize).iter().enumerate() {
        if j.y + n as u16 >= j.bottom() {
            break;
        }
        c.put(j.x, j.y + n as u16, l, Ink::Fg, false);
    }
}

// ─── Saídas ──────────────────────────────────────────────────────────────────

pub fn saidas(c: &mut Canvas, app: &mut App, r: Rect) {
    let on = app.foc == Focus::Main;
    let i = c.pane(
        r,
        "Saídas",
        &app.outputs.len().to_string(),
        on,
        "Documentos/venomscope/saida",
    );
    if app.outputs.is_empty() {
        c.art(i.x, i.y + 1, &art::VIAL);
        let msg = "Nenhum arquivo ainda. Em Gerar, g cria o payload e ele aparece aqui.";
        for (n, l) in wrap(msg, i.width.saturating_sub(18) as usize)
            .iter()
            .enumerate()
        {
            c.put(i.x + 18, i.y + 1 + n as u16, l, Ink::Dim, false);
        }
        return;
    }
    let viewport = i.height as usize;
    let sec = app.sec_index();
    let off = scroll_offset(app.off[sec], app.cursor(), viewport, app.outputs.len());
    app.off[sec] = off;
    for (row, o) in app.outputs.iter().enumerate().skip(off).take(viewport) {
        let y = i.y + (row - off) as u16;
        let line = Rect::new(i.x, y, i.width, 1);
        let sel = row == app.cursor();
        if sel {
            c.selected(line, on);
        }
        c.put(i.x, y, "▌", Ink::Ok, false);
        let size = human_size(o.bytes);
        let age = ago(o.mtime);
        let room = i.width.saturating_sub(width(&size) + width(&age) + 6);
        c.put(
            i.x + 2,
            y,
            &truncate_left(&o.name, room as usize),
            Ink::Fg,
            sel,
        );
        c.right(i.right() - width(&size) - 2, y, &age, Ink::Dim, false);
        c.right(i.right(), y, &size, Ink::Sec, false);
        c.hit(line, Hit::Row(row));
    }
}

/// "há 3m", "há 2h", "há 4d" a partir do mtime.
fn ago(t: std::time::SystemTime) -> String {
    let Ok(d) = t.elapsed() else {
        return "agora".into();
    };
    let s = d.as_secs();
    if s < 60 {
        "agora".into()
    } else if s < 3600 {
        format!("há {}m", s / 60)
    } else if s < 86400 {
        format!("há {}h", s / 3600)
    } else {
        format!("há {}d", s / 86400)
    }
}
