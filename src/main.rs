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
  venomscope                    abre a interface
  venomscope -p <payload>       abre já montando o payload na tela Gerar
  venomscope -p <p> -s K=V      preenche a opção K (repetível, ex.: -s LHOST=10.0.0.1)
  venomscope --version          mostra a versão
  venomscope --help             mostra esta ajuda

Lê o catálogo de módulos de ~/.msf4/store/modules_metadata.json (gerado pelo
Metasploit) e chama o msfvenom para gerar os arquivos em Documentos/venomscope.
Use apenas em sistemas seus ou com autorização por escrito.";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut payload: Option<String> = None;
    let mut sets: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--version" | "-V" => {
                println!("venomscope {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!("{HELP}");
                return;
            }
            "--payload" | "-p" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    eprintln!("--payload exige um valor\n\n{HELP}");
                    std::process::exit(2);
                };
                payload = Some(p.clone());
            }
            "--set" | "-s" => {
                i += 1;
                match args.get(i).and_then(|kv| kv.split_once('=')) {
                    Some((k, v)) => sets.push((k.to_string(), v.to_string())),
                    None => {
                        eprintln!("--set exige KEY=VALOR\n\n{HELP}");
                        std::process::exit(2);
                    }
                }
            }
            other => {
                eprintln!("Opção desconhecida: {other}\n\n{HELP}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    survive_interrupts();
    if let Err(e) = run(payload.as_deref(), &sets) {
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

fn run(payload: Option<&str>, sets: &[(String, String)]) -> io::Result<()> {
    if !io::stdout().is_terminal() {
        eprintln!("venomscope precisa de um terminal interativo.");
        std::process::exit(1);
    }

    let mut app = App::new(&load_cache(), Store::open());
    if let Some(p) = payload {
        app.prefill(p, sets);
    }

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
        if let Some(dir) = app.open_dir.take() {
            app.say(match open_folder(&dir) {
                Ok(()) => format!("Abrindo {}", dir.display()),
                Err(e) => format!("Não consegui abrir a pasta: {e}"),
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

/// Abre `dir` no explorador de arquivos do sistema, sem travar a TUI.
fn open_folder(dir: &std::path::Path) -> io::Result<()> {
    let tool = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let mut cmd = Command::new(tool);
    cmd.arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // grupo próprio: o Ctrl+C dado no msfvenom não fecha o explorador
        cmd.process_group(0);
        // com sudo, o explorador abre como o usuário, sem privilégio de root
        let id = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok());
        if let (Some(u), Some(g)) = (id("SUDO_UID"), id("SUDO_GID")) {
            cmd.uid(u)
                .gid(g)
                .env("XDG_RUNTIME_DIR", format!("/run/user/{u}"))
                .env(
                    "DBUS_SESSION_BUS_ADDRESS",
                    format!("unix:path=/run/user/{u}/bus"),
                );
            if let Some(home) = util::user_home() {
                cmd.env("HOME", home);
            }
        }
    }
    let mut child = cmd.spawn()?;
    // recolhe o processo quando ele terminar, para não virar zumbi
    std::thread::spawn(move || child.wait());
    Ok(())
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
