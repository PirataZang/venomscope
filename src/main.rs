#![forbid(unsafe_code)]

use std::io::{self, IsTerminal, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, MouseButton, MouseEventKind,
};
use ratatui::crossterm::execute;
use venomscope::app::App;
use venomscope::store::Store;
use venomscope::{ui, util};

const HELP: &str = "venomscope — TUI para montar e gerar payloads do msfvenom

USO:
  venomscope            abre a interface
  venomscope --version  mostra a versão
  venomscope --help     mostra esta ajuda

Lê o catálogo de módulos de ~/.msf4/store/modules_metadata.json (gerado pelo
Metasploit) e chama o msfvenom para gerar os arquivos em Documentos/venomscope.
Use apenas em sistemas seus ou com autorização por escrito.";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            println!("venomscope {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("--help" | "-h") => {
            println!("{HELP}");
            return;
        }
        Some(other) => {
            eprintln!("Opção desconhecida: {other}\n\n{HELP}");
            std::process::exit(2);
        }
        None => {}
    }

    survive_interrupts();
    if let Err(e) = run() {
        eprintln!("venomscope: {e}");
        std::process::exit(1);
    }
}

/// Enquanto o msfvenom roda (fora do modo raw), o Ctrl+C vira SIGINT. Registrar
/// um sinalizador troca o padrão (matar o processo) por só marcar um flag.
#[cfg(unix)]
fn survive_interrupts() {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    let flag = Arc::new(AtomicBool::new(false));
    for sig in [signal_hook::consts::SIGINT, signal_hook::consts::SIGQUIT] {
        let _ = signal_hook::flag::register(sig, Arc::clone(&flag));
    }
}

#[cfg(not(unix))]
fn survive_interrupts() {}

fn load_cache() -> String {
    util::cache_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

fn run() -> io::Result<()> {
    if !io::stdout().is_terminal() {
        eprintln!("venomscope precisa de um terminal interativo.");
        std::process::exit(1);
    }

    let mut app = App::new(&load_cache(), Store::open());

    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = restore();
        hook(info);
    }));

    let mut term = ratatui::init();
    let _ = execute!(io::stdout(), EnableMouseCapture);

    let res = loop {
        if let Some(argv) = app.generate.take() {
            let ok = run_venom(&argv).unwrap_or(false);
            term = ratatui::init();
            let _ = execute!(io::stdout(), EnableMouseCapture);
            app.generated(ok);
            continue;
        }
        if let Err(e) = term.draw(|f| ui::draw(f, &mut app)) {
            break Err(e);
        }
        if let Some(text) = app.clip.take() {
            app.say(if copy(&text) {
                "Copiado"
            } else {
                "Enviado ao terminal para copiar (se ele aceitar OSC 52)"
            });
            continue;
        }
        if !event::poll(Duration::from_millis(200))? {
            app.tick = app.tick.wrapping_add(1);
            continue;
        }
        match event::read()? {
            Event::Key(k) if k.kind == event::KeyEventKind::Press => app.on_key(k),
            Event::Mouse(m) => handle_mouse(&mut app, m),
            Event::Resize(_, _) => {}
            _ => {}
        }
        if app.should_quit {
            break Ok(());
        }
    };

    restore()?;
    res
}

fn handle_mouse(app: &mut App, m: event::MouseEvent) {
    match m.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            if let Some(hit) = app
                .hits
                .iter()
                .rev()
                .find(|(r, _)| {
                    m.column >= r.x
                        && m.column < r.x + r.width
                        && m.row >= r.y
                        && m.row < r.y + r.height
                })
                .map(|(_, h)| *h)
            {
                app.on_hit(hit);
            }
        }
        MouseEventKind::ScrollDown => app.wheel(1),
        MouseEventKind::ScrollUp => app.wheel(-1),
        _ => {}
    }
}

/// Põe `text` na área de transferência pelo programa do sistema; sem nenhum,
/// pede ao terminal (OSC 52) e devolve false.
fn copy(text: &str) -> bool {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let tools: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["-ib"]),
        ("pbcopy", &[]),
    ];
    for (cmd, args) in tools.iter().skip(usize::from(!wayland)) {
        let child = Command::new(cmd)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else { continue };
        let sent = child
            .stdin
            .take()
            .is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
        if sent && child.wait().is_ok_and(|s| s.success()) {
            return true;
        }
    }
    let mut out = io::stdout();
    let _ = write!(out, "\x1b]52;c;{}\x07", util::base64(text.as_bytes()));
    let _ = out.flush();
    false
}

/// Suspende a TUI e roda o msfvenom em primeiro plano para o usuário ver a
/// saída. Volta `true` quando ele sai com sucesso.
fn run_venom(argv: &[String]) -> io::Result<bool> {
    restore()?;
    println!("\n$ msfvenom {}\n", argv.join(" "));
    let status = Command::new("msfvenom").args(argv).status();
    let ok = match &status {
        Ok(s) => s.success(),
        Err(e) => {
            eprintln!("Não consegui rodar o msfvenom: {e}");
            false
        }
    };
    // devolve o arquivo ao usuário do sudo, se for o caso
    if ok && let Some(out) = argv.iter().rev().nth(0) {
        util::give_back(std::path::Path::new(out));
    }
    print!("\nTecle Enter para voltar ao venomscope.");
    let _ = io::stdout().flush();
    let mut buf = String::new();
    let _ = io::stdin().read_line(&mut buf);
    Ok(ok)
}

fn restore() -> io::Result<()> {
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    Ok(())
}
