//! Estado e teclado do venomscope. Lógica pura: nada aqui toca o terminal nem
//! roda o msfvenom; `main` lê `App::generate` e executa.

use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;

use crate::catalog::{self, Module};
use crate::store::{Output, Store};
use crate::ui::theme::{THEMES, Theme};
use crate::venom::{self, Build, FieldId};

/// Opções dos dois filtros da Busca (índice 0 = todas).
pub const PLATFORMS: [&str; 10] = [
    "todas", "windows", "linux", "osx", "unix", "php", "python", "java", "android", "cmd",
];
pub const ARCHS: [&str; 9] = [
    "todas", "x86", "x64", "armle", "aarch64", "cmd", "php", "python", "java",
];
pub const FILTERS: [&str; 2] = ["Plataforma", "Arch"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sec {
    #[default]
    Inicio,
    Busca,
    Favoritos,
    Gerar,
    Saidas,
}

impl Sec {
    pub const ALL: [Sec; 5] = [
        Sec::Inicio,
        Sec::Busca,
        Sec::Favoritos,
        Sec::Gerar,
        Sec::Saidas,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }
    pub fn label(self) -> &'static str {
        match self {
            Sec::Inicio => "Início",
            Sec::Busca => "Busca",
            Sec::Favoritos => "Favoritos",
            Sec::Gerar => "Gerar",
            Sec::Saidas => "Saídas",
        }
    }
    pub fn group(self) -> &'static str {
        match self {
            Sec::Inicio => "GERAL",
            Sec::Busca | Sec::Favoritos => "PAYLOADS",
            Sec::Gerar => "CRIAR",
            Sec::Saidas => "ARQUIVOS",
        }
    }
    pub fn is_list(self) -> bool {
        matches!(self, Sec::Busca | Sec::Favoritos)
    }
    pub fn has_detail(self) -> bool {
        matches!(self, Sec::Busca | Sec::Favoritos | Sec::Gerar)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug, Default)]
pub enum Focus {
    Rail,
    #[default]
    Main,
    Detail,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    Query,
    Field,
    /// Escolhendo entre opções com ←→ (tela Gerar).
    Choice,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overlay {
    Menu,
    Palette,
    Help,
    Filters,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dest {
    Section(usize),
    Theme(usize),
    Payload(usize),
}

#[derive(Clone, Copy, Debug)]
pub enum Hit {
    Section(usize),
    Row(usize),
    Detail,
    MenuRow(usize),
    PaletteRow(usize),
    FilterRow(usize),
    Key(KeyCode),
    Close,
    Nothing,
}

/// Uma ação do momento: alimenta o rodapé e o menu do Espaço.
#[derive(Clone, Copy, Debug)]
pub struct Action {
    pub key: &'static str,
    pub code: KeyCode,
    pub what: &'static str,
}

#[derive(Default)]
pub struct App {
    pub modules: Vec<Module>, // só payloads
    pub store: Store,
    pub favs: Vec<String>,
    pub recents: Vec<String>,

    pub sec: Sec,
    pub foc: Focus,
    hist: Vec<(Sec, Focus)>,
    pub theme: Theme,
    pub zoom: bool,
    pub menu: bool,
    pub tick: usize,

    pub query: String,
    pub filters: [usize; 2],
    pub filter_cursor: usize,

    pub sel: [usize; 5],
    pub off: [usize; 5],
    pub detail_scroll: usize,

    /// Formulário da tela Gerar (quando um payload foi escolhido).
    pub build: Option<Build>,
    pub gerar_sel: usize,

    pub outputs: Vec<Output>,

    pub edit: Option<Edit>,
    pub edit_field: Option<FieldId>,
    /// Formulário de antes da escolha, para o Esc desfazer.
    before_choice: Option<Build>,
    pub input: String,
    pub overlay: Option<Overlay>,
    pub overlay_cursor: usize,
    pub palette: Vec<Dest>,

    status: Option<(String, Instant)>,
    pub clip: Option<String>,
    /// Pasta que `main` deve abrir no explorador de arquivos.
    pub open_dir: Option<std::path::PathBuf>,
    /// Argumentos do msfvenom a rodar; `main` suspende a TUI e executa.
    pub generate: Option<Vec<String>>,
    /// Caminho do último arquivo que `main` mandou gerar (para registrar).
    pub pending_output: Option<String>,

    pub hits: Vec<(Rect, Hit)>,
    pub should_quit: bool,
}

fn clamp_move(cur: usize, d: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (cur as isize + d).clamp(0, len as isize - 1) as usize
}

/// Arch escrito no nome do payload, para mostrar e filtrar.
pub fn arch_of(fullname: &str) -> &'static str {
    let f = fullname.to_lowercase();
    for a in [
        "aarch64", "armle", "armbe", "mipsle", "mipsbe", "x64", "x86", "ppc", "sparc",
    ] {
        if f.contains(a) {
            return match a {
                "x64" => "x64",
                "x86" => "x86",
                "aarch64" => "aarch64",
                "armle" => "armle",
                "armbe" => "armbe",
                "mipsle" => "mipsle",
                "mipsbe" => "mipsbe",
                "ppc" => "ppc",
                _ => "sparc",
            };
        }
    }
    let seg = fullname.split('/').next().unwrap_or("");
    match seg {
        "php" => "php",
        "python" => "python",
        "java" => "java",
        "cmd" => "cmd",
        "nodejs" => "nodejs",
        _ => "—",
    }
}

impl App {
    pub fn new(cache_json: &str, store: Store) -> App {
        let modules: Vec<Module> = catalog::load_cache(cache_json)
            .into_iter()
            .filter(|m| m.mtype == "payload")
            .collect();
        let theme = Theme {
            pal: store.theme() % THEMES.len(),
            ..Theme::from_env()
        };
        App {
            favs: store.favorites(),
            recents: store.recents(),
            outputs: store.outputs(),
            modules,
            store,
            theme,
            ..Default::default()
        }
    }

    // ---- mensagens ----

    pub fn say(&mut self, s: impl Into<String>) {
        self.status = Some((s.into(), Instant::now()));
    }

    pub fn status(&self) -> Option<&str> {
        self.status
            .as_ref()
            .filter(|(_, at)| at.elapsed() < Duration::from_secs(5))
            .map(|(s, _)| s.as_str())
    }

    // ---- listas e payload atual ----

    fn keeps(&self, m: &Module) -> bool {
        let plat = PLATFORMS[self.filters[0]];
        if self.filters[0] != 0
            && !m.platform.to_lowercase().contains(plat)
            && !m.fullname.contains(plat)
        {
            return false;
        }
        let arch = ARCHS[self.filters[1]];
        if self.filters[1] != 0 && !m.fullname.to_lowercase().contains(arch) {
            return false;
        }
        self.query.to_lowercase().split_whitespace().all(|w| {
            m.fullname.to_lowercase().contains(w)
                || m.name.to_lowercase().contains(w)
                || m.description.to_lowercase().contains(w)
        })
    }

    /// Índices (em `modules`) visíveis na seção atual, já na ordem de exibição.
    pub fn visible(&self) -> Vec<usize> {
        let favs = self.sec == Sec::Favoritos;
        let mut v: Vec<usize> = self
            .modules
            .iter()
            .enumerate()
            .filter(|(_, m)| self.keeps(m))
            .filter(|(_, m)| !favs || self.favs.iter().any(|f| f == &m.fullname))
            .map(|(i, _)| i)
            .collect();
        v.sort_by(|&a, &b| self.modules[a].fullname.cmp(&self.modules[b].fullname));
        v
    }

    /// Payloads recentes que ainda existem no catálogo, na ordem salva.
    pub fn recent_payloads(&self) -> Vec<usize> {
        self.recents
            .iter()
            .filter_map(|full| self.modules.iter().position(|m| &m.fullname == full))
            .collect()
    }

    pub fn is_fav(&self, fullname: &str) -> bool {
        self.favs.iter().any(|f| f == fullname)
    }

    /// Payload sob o cursor da seção atual.
    pub fn current(&self) -> Option<&Module> {
        let i = match self.sec {
            Sec::Inicio => *self.recent_payloads().get(self.cursor())?,
            Sec::Busca | Sec::Favoritos => *self.visible().get(self.cursor())?,
            _ => return None,
        };
        self.modules.get(i)
    }

    pub fn sec_index(&self) -> usize {
        self.sec.index()
    }
    pub fn cursor(&self) -> usize {
        self.sel[self.sec_index()]
    }

    pub fn rows_len(&self) -> usize {
        match self.sec {
            Sec::Inicio => self.recent_payloads().len(),
            Sec::Busca | Sec::Favoritos => self.visible().len(),
            Sec::Gerar => self.gerar_fields().len(),
            Sec::Saidas => self.outputs.len(),
        }
    }

    fn can_detail(&self) -> bool {
        match self.sec {
            Sec::Gerar => self.build.is_some(),
            s => s.has_detail() && self.rows_len() > 0,
        }
    }

    // ---- favoritos ----

    pub fn toggle_fav(&mut self) {
        if let Some(full) = self.current().map(|m| m.fullname.clone()) {
            let now = self.store.toggle_favorite(&full);
            self.favs = self.store.favorites();
            self.say(if now {
                "Favoritado"
            } else {
                "Removido dos favoritos"
            });
            if self.sec == Sec::Favoritos {
                self.sel[self.sec_index()] = self.cursor().min(self.rows_len().saturating_sub(1));
            }
        }
    }

    // ---- gerar ----

    /// As linhas do formulário; vazio quando nenhum payload foi escolhido.
    pub fn gerar_fields(&self) -> Vec<venom::Item> {
        self.build.as_ref().map(Build::items).unwrap_or_default()
    }

    /// FieldId da linha sob o cursor da tela Gerar (pula cabeçalhos).
    fn gerar_field_at(&self, n: usize) -> Option<FieldId> {
        match self.gerar_fields().get(n) {
            Some(venom::Item::Field { id, .. }) => Some(*id),
            _ => None,
        }
    }

    /// Entrada por linha de comando (msfscope -> venomscope): abre `fullname`
    /// no Gerar e preenche as opções passadas que o payload tem (LHOST, LPORT...).
    pub fn prefill(&mut self, fullname: &str, sets: &[(String, String)]) {
        self.use_payload(fullname);
        if let Some(b) = &mut self.build {
            for (k, v) in sets {
                if let Some(opt) = b.opts.iter_mut().find(|(n, _)| n == k) {
                    opt.1 = v.clone();
                }
            }
        }
    }

    /// Começa a montar `fullname` na tela Gerar.
    pub fn use_payload(&mut self, fullname: &str) {
        self.build = Some(Build::new(fullname));
        self.store.push_recent(fullname);
        self.recents = self.store.recents();
        self.gerar_sel = 1; // primeiro campo, pulando o cabeçalho
        self.go(Sec::Gerar, Focus::Main);
    }

    /// Enter num campo: abre a escolha ou a edição do texto.
    fn gerar_activate(&mut self) {
        let Some(id) = self.gerar_field_at(self.gerar_sel) else {
            return;
        };
        self.edit_field = Some(id);
        if id.is_choice() {
            self.before_choice = self.build.clone();
            self.edit = Some(Edit::Choice);
        } else {
            self.input = self
                .build
                .as_ref()
                .map(|b| b.text_of(id))
                .unwrap_or_default();
            self.edit = Some(Edit::Field);
        }
    }

    fn cycle_choice(&mut self, dir: isize) {
        if let (Some(id), Some(b)) = (self.edit_field, &mut self.build) {
            b.cycle(id, dir);
        }
    }

    fn choice_key(&mut self, code: KeyCode) {
        use KeyCode::*;
        match code {
            Left | Char('h') => self.cycle_choice(-1),
            Right | Char('l') => self.cycle_choice(1),
            Enter => self.commit_edit(),
            Esc => {
                self.build = self.before_choice.take();
                self.edit = None;
            }
            _ => {}
        }
    }

    /// Prepara os argumentos do msfvenom; `main` roda e grava o arquivo.
    fn start_generate(&mut self) {
        let Some(b) = &self.build else { return };
        let miss = b.missing();
        if !miss.is_empty() {
            self.say(format!("Falta preencher: {}", miss.join(", ")));
            return;
        }
        let name = venom::safe_name(&b.outfile, "payload.bin");
        let Some(path) = self.store.output_path(&name) else {
            self.say("Sem pasta Documentos/venomscope para gravar.");
            return;
        };
        if self.store.ensure_output_dir().is_err() {
            self.say("Não consegui criar a pasta saida/.");
            return;
        }
        let path = path.to_string_lossy().to_string();
        self.generate = Some(b.argv(&path));
        self.pending_output = Some(path);
    }

    /// Chamado por `main` depois que o msfvenom roda. `ok` = saiu com sucesso.
    pub fn generated(&mut self, ok: bool) {
        let path = self.pending_output.take();
        self.outputs = self.store.outputs();
        match (ok, path) {
            (true, Some(p)) => self.say(format!("Gerado: {p}")),
            (false, _) => self.say("msfvenom falhou (veja a saída acima)."),
            _ => {}
        }
    }

    fn copy_command(&mut self) {
        if let Some(b) = &self.build {
            let name = venom::safe_name(&b.outfile, "payload.bin");
            let shown = self
                .store
                .output_path(&name)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("saida/{name}"));
            self.clip = Some(b.command_line(&shown));
        }
    }

    fn copy_output_path(&mut self) {
        if let Some(o) = self.outputs.get(self.cursor())
            && let Some(p) = self.store.output_path(&o.name)
        {
            self.clip = Some(p.to_string_lossy().to_string());
        }
    }

    fn open_output_dir(&mut self) {
        let Some(dir) = self.store.output_path("") else {
            self.say("Sem pasta Documentos/venomscope para abrir.");
            return;
        };
        if self.store.ensure_output_dir().is_err() {
            self.say("Não consegui criar a pasta saida/.");
            return;
        }
        self.open_dir = Some(dir);
    }

    fn delete_output(&mut self) {
        if let Some(o) = self.outputs.get(self.cursor()).cloned()
            && let Some(p) = self.store.output_path(&o.name)
        {
            match std::fs::remove_file(&p) {
                Ok(()) => self.say(format!("Apagado: {}", o.name)),
                Err(e) => self.say(format!("Não apaguei: {e}")),
            }
            self.outputs = self.store.outputs();
            self.sel[self.sec_index()] = self.cursor().min(self.rows_len().saturating_sub(1));
        }
    }

    // ---- navegação ----

    fn go(&mut self, sec: Sec, foc: Focus) {
        if sec != self.sec && self.foc != Focus::Rail {
            self.hist.push((self.sec, self.foc));
        }
        self.sec = sec;
        self.foc = foc;
        self.detail_scroll = 0;
    }

    pub fn go_section(&mut self, i: usize) {
        if let Some(&s) = Sec::ALL.get(i) {
            self.hist.clear();
            self.sec = s;
            self.foc = Focus::Main;
            self.detail_scroll = 0;
            if s == Sec::Saidas {
                self.outputs = self.store.outputs();
            }
        }
    }

    fn back(&mut self) {
        self.detail_scroll = 0;
        match self.foc {
            Focus::Detail => self.foc = Focus::Main,
            Focus::Main => match self.hist.pop() {
                Some((s, f)) => (self.sec, self.foc) = (s, f),
                None => self.foc = Focus::Rail,
            },
            Focus::Rail => {}
        }
    }

    fn open_payload_in_busca(&mut self, module_idx: usize) {
        let full = self.modules[module_idx].fullname.clone();
        self.filters = [0, 0];
        self.query.clear();
        self.go(Sec::Busca, Focus::Detail);
        self.sel[Sec::Busca.index()] = self
            .visible()
            .iter()
            .position(|&v| self.modules[v].fullname == full)
            .unwrap_or(0);
    }

    fn enter(&mut self) {
        match (self.foc, self.sec) {
            (Focus::Rail, _) => {
                self.foc = Focus::Main;
                self.hist.clear();
            }
            (_, Sec::Inicio) => {
                if let Some(&i) = self.recent_payloads().get(self.cursor()) {
                    self.open_payload_in_busca(i);
                }
            }
            (Focus::Main, Sec::Busca | Sec::Favoritos) => {
                if self.can_detail() {
                    self.foc = Focus::Detail;
                }
            }
            (Focus::Detail, Sec::Busca | Sec::Favoritos) => {
                if let Some(full) = self.current().map(|m| m.fullname.clone()) {
                    self.use_payload(&full);
                }
            }
            (Focus::Main, Sec::Gerar) => self.gerar_activate(),
            (Focus::Main, Sec::Saidas) => self.copy_output_path(),
            _ => {}
        }
    }

    fn move_by(&mut self, d: isize) {
        let i = self.sec_index();
        match (self.foc, self.sec) {
            (Focus::Rail, _) => {
                self.sec = Sec::ALL[clamp_move(i, d, Sec::ALL.len())];
                self.detail_scroll = 0;
            }
            (Focus::Detail, _) => {
                self.detail_scroll = self.detail_scroll.saturating_add_signed(d);
            }
            (Focus::Main, Sec::Gerar) => {
                let len = self.gerar_fields().len();
                let mut n = clamp_move(self.gerar_sel, d, len);
                // pula cabeçalhos na direção do movimento
                while matches!(self.gerar_fields().get(n), Some(venom::Item::Group(_))) {
                    let nn = n as isize + if d >= 0 { 1 } else { -1 };
                    if nn < 0 || nn >= len as isize {
                        break;
                    }
                    n = nn as usize;
                }
                self.gerar_sel = n;
            }
            (Focus::Main, _) => {
                self.sel[i] = clamp_move(self.sel[i], d, self.rows_len());
                self.detail_scroll = 0;
            }
        }
    }

    pub fn wheel(&mut self, d: isize) {
        if self.edit == Some(Edit::Choice) {
            return;
        }
        self.move_by(d);
    }

    fn next_theme(&mut self) {
        self.theme.pal = (self.theme.pal + 1) % THEMES.len();
        self.store.save_theme(self.theme.pal);
        self.say(format!("Tema: {}", THEMES[self.theme.pal]));
    }

    // ---- filtros ----

    pub fn filter_options(&self, k: usize) -> &'static [&'static str] {
        if k == 0 { &PLATFORMS } else { &ARCHS }
    }

    pub fn cycle_filter(&mut self, k: usize, d: isize) {
        let len = self.filter_options(k).len();
        self.filters[k] = ((self.filters[k] as isize + d).rem_euclid(len as isize)) as usize;
        self.sel[self.sec_index()] = 0;
    }

    pub fn clear_filters(&mut self) {
        self.filters = [0, 0];
        self.query.clear();
        self.sel[self.sec_index()] = 0;
    }

    pub fn filters_active(&self) -> bool {
        self.filters != [0, 0] || !self.query.is_empty()
    }

    // ---- overlays e paleta ----

    pub fn open(&mut self, o: Overlay) {
        self.overlay = Some(o);
        self.overlay_cursor = 0;
        if o == Overlay::Palette {
            self.refresh_palette();
        }
        if o == Overlay::Filters {
            self.filter_cursor = 0;
        }
    }

    fn close(&mut self) {
        self.overlay = None;
        self.edit = None;
    }

    fn refresh_palette(&mut self) {
        self.palette.clear();
        for i in 0..Sec::ALL.len() {
            self.palette.push(Dest::Section(i));
        }
        for i in 0..THEMES.len() {
            self.palette.push(Dest::Theme(i));
        }
        if !self.input.is_empty() {
            let q = self.input.to_lowercase();
            for (i, m) in self.modules.iter().enumerate() {
                if m.fullname.to_lowercase().contains(&q) {
                    self.palette.push(Dest::Payload(i));
                }
                if self.palette.len() > 60 {
                    break;
                }
            }
        }
    }

    pub fn dest_label(&self, d: Dest) -> (String, String) {
        match d {
            Dest::Section(i) => ("seção".into(), Sec::ALL[i].label().into()),
            Dest::Theme(i) => ("tema".into(), THEMES[i].into()),
            Dest::Payload(i) => (
                "payload".into(),
                self.modules[i]
                    .fullname
                    .trim_start_matches("payload/")
                    .into(),
            ),
        }
    }

    fn go_dest(&mut self) {
        let Some(&d) = self.palette.get(self.overlay_cursor) else {
            self.close();
            return;
        };
        self.close();
        self.input.clear();
        self.edit = None;
        match d {
            Dest::Section(i) => self.go_section(i),
            Dest::Theme(i) => {
                self.theme.pal = i;
                self.store.save_theme(i);
            }
            Dest::Payload(i) => self.open_payload_in_busca(i),
        }
    }

    fn overlay_move(&mut self, d: isize) {
        let len = match self.overlay {
            Some(Overlay::Palette) => self.palette.len(),
            Some(Overlay::Menu) => self.menu_actions().len(),
            Some(Overlay::Filters) => FILTERS.len(),
            _ => 0,
        };
        if len > 0 {
            self.overlay_cursor = clamp_move(self.overlay_cursor, d, len);
        }
    }

    fn run_menu(&mut self) {
        if let Some(a) = self.menu_actions().get(self.overlay_cursor).copied() {
            self.close();
            self.normal_key(a.code);
        }
    }

    // ---- ações (rodapé e menu) ----

    pub fn actions(&self) -> Vec<Action> {
        let ch = KeyCode::Char;
        let mut v: Vec<Action> = Vec::new();
        let mut add = |key, code, what| v.push(Action { key, code, what });
        let inside = self.foc != Focus::Rail;
        let what = match (self.foc, self.sec) {
            (Focus::Rail, _) => Some("abrir"),
            (Focus::Main, Sec::Inicio) if self.rows_len() == 0 => None,
            (Focus::Main, Sec::Inicio) => Some("abrir"),
            (Focus::Main, Sec::Busca | Sec::Favoritos) if self.rows_len() == 0 => None,
            (Focus::Main, Sec::Busca | Sec::Favoritos) => Some("detalhe"),
            (Focus::Detail, Sec::Busca | Sec::Favoritos) => Some("montar payload"),
            (Focus::Main, Sec::Gerar) => match self.gerar_field_at(self.gerar_sel) {
                Some(id) if id.is_choice() => Some("escolher"),
                Some(_) => Some("editar"),
                None => None,
            },
            (Focus::Main, Sec::Saidas) if self.rows_len() == 0 => None,
            (Focus::Main, Sec::Saidas) => Some("copiar caminho"),
            _ => None,
        };
        if let Some(w) = what {
            add("Enter", KeyCode::Enter, w);
        }
        if inside {
            add("Esc", KeyCode::Esc, "voltar");
            match self.sec {
                Sec::Busca | Sec::Favoritos => {
                    add("/", ch('/'), "buscar");
                    if self.current().is_some() {
                        add("f", ch('f'), "favoritar");
                    }
                    add("t", ch('t'), "filtros");
                    if self.filters_active() {
                        add("x", ch('x'), "limpar");
                    }
                }
                Sec::Gerar if self.build.is_some() => {
                    add("g", ch('g'), "gerar arquivo");
                    add("y", ch('y'), "copiar comando");
                }
                Sec::Saidas => {
                    add("E", ch('E'), "abrir pasta");
                    if self.rows_len() > 0 {
                        add("y", ch('y'), "copiar caminho");
                        add("d", ch('d'), "apagar");
                    }
                }
                _ => {}
            }
        }
        if !inside && self.menu {
            add("←→", KeyCode::Right, "seção");
        }
        add(":", ch(':'), "ir para");
        if inside && self.sec.has_detail() {
            add("z", ch('z'), if self.zoom { "dividir" } else { "ampliar" });
        }
        add("T", ch('T'), "tema");
        add("?", ch('?'), "ajuda");
        add("Espaço", ch(' '), "ações");
        add("q", ch('q'), "sair");
        v
    }

    pub fn menu_actions(&self) -> Vec<Action> {
        self.actions()
            .into_iter()
            .filter(|a| a.code != KeyCode::Char(' '))
            .collect()
    }

    // ---- teclado ----

    pub fn on_key(&mut self, key: KeyEvent) {
        if self.edit == Some(Edit::Choice) {
            self.choice_key(key.code);
            return;
        }
        if self.edit.is_some() {
            self.edit_key(key);
            return;
        }
        if let Some(o) = self.overlay {
            self.overlay_key(o, key.code);
            return;
        }
        if key.code == KeyCode::Char('c')
            && key
                .modifiers
                .contains(ratatui::crossterm::event::KeyModifiers::CONTROL)
        {
            self.should_quit = true;
            return;
        }
        self.normal_key(key.code);
    }

    fn edit_key(&mut self, key: KeyEvent) {
        use KeyCode::*;
        use ratatui::crossterm::event::KeyModifiers;
        // AltGr chega como Ctrl+Alt no Windows e precisa continuar digitando.
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            Esc => {
                self.input.clear();
                self.edit = None;
                if self.overlay == Some(Overlay::Palette) {
                    self.close();
                }
            }
            Enter => self.commit_edit(),
            Backspace => {
                self.input.pop();
                self.after_typing();
            }
            // Alguns terminais mandam Backspace como 0x08, que é Ctrl+H.
            Char('h') if ctrl => {
                self.input.pop();
                self.after_typing();
            }
            Char('u') if ctrl => {
                self.input.clear();
                self.after_typing();
            }
            Char(c) if !ctrl => {
                self.input.push(c);
                self.after_typing();
            }
            Up => self.overlay_move(-1),
            Down => self.overlay_move(1),
            _ => {}
        }
    }

    fn after_typing(&mut self) {
        match self.edit {
            Some(Edit::Query) => {
                self.query = self.input.clone();
                self.sel[self.sec_index()] = 0;
            }
            _ if self.overlay == Some(Overlay::Palette) => {
                self.overlay_cursor = 0;
                self.refresh_palette();
            }
            _ => {}
        }
    }

    fn commit_edit(&mut self) {
        match self.edit {
            Some(Edit::Query) => {
                self.query = self.input.clone();
                self.edit = None;
            }
            Some(Edit::Field) => {
                if self.overlay == Some(Overlay::Palette) {
                    self.go_dest();
                    return;
                }
                if let (Some(id), Some(b)) = (self.edit_field, &mut self.build) {
                    b.set_text(id, self.input.trim().to_string());
                }
                self.edit = None;
                self.input.clear();
            }
            Some(Edit::Choice) => {
                self.before_choice = None;
                self.edit = None;
            }
            None => {}
        }
    }

    fn overlay_key(&mut self, o: Overlay, code: KeyCode) {
        use KeyCode::*;
        match (o, code) {
            (_, Esc | Char('q')) => self.close(),
            (Overlay::Help, _) => self.close(),
            (_, Up | Char('k')) => self.overlay_move(-1),
            (_, Down | Char('j')) => self.overlay_move(1),
            (Overlay::Palette, Enter) => self.go_dest(),
            (Overlay::Menu, Enter) => self.run_menu(),
            (Overlay::Filters, Left | Char('h')) => {
                self.cycle_filter(self.filter_cursor, -1);
            }
            (Overlay::Filters, Right | Char('l') | Enter) => {
                self.cycle_filter(self.filter_cursor, 1);
            }
            (Overlay::Filters, Char('x')) => self.clear_filters(),
            _ => {}
        }
        if o == Overlay::Filters {
            self.filter_cursor = clamp_move(
                self.filter_cursor,
                match code {
                    Up | Char('k') => -1,
                    Down | Char('j') => 1,
                    _ => 0,
                },
                FILTERS.len(),
            );
        }
    }

    /// Devolve true quando a tecla fez algo (o teste do rodapé usa isso).
    pub fn normal_key(&mut self, code: KeyCode) -> bool {
        use KeyCode::*;
        let inside = self.foc != Focus::Rail;
        let list = inside && self.sec.is_list();
        let gerar = inside && self.sec == Sec::Gerar && self.build.is_some();
        let saidas = inside && self.sec == Sec::Saidas;
        let menu = self.menu && self.foc == Focus::Rail;
        let i = self.sec_index();
        match code {
            Char('q') => self.should_quit = true,
            Left | Char('h') if menu => self.move_by(-1),
            Right | Char('l') if menu => self.move_by(1),
            Down | Char('j') if menu => self.enter(),
            Up | Char('k') if menu => {}
            Up | Char('k') => self.move_by(-1),
            Down | Char('j') => self.move_by(1),
            PageUp => self.move_by(-10),
            PageDown => self.move_by(10),
            Home | Char('g') if !gerar => self.move_by(-1_000_000),
            End | Char('G') => self.move_by(1_000_000),
            Enter => self.enter(),
            Esc | Left | Char('h') => self.back(),
            Right | Char('l') => match (self.foc, self.sec) {
                (Focus::Rail, _) => self.enter(),
                (Focus::Main, Sec::Inicio) => self.enter(),
                (Focus::Main, Sec::Gerar) => return false,
                (Focus::Main, _) if self.can_detail() => self.foc = Focus::Detail,
                _ => return false,
            },
            Char(d @ '1'..='9') => self.go_section(d as usize - '1' as usize),
            Tab => self.go_section((i + 1) % Sec::ALL.len()),
            BackTab => self.go_section((i + Sec::ALL.len() - 1) % Sec::ALL.len()),
            Char('/') => {
                if !self.sec.is_list() {
                    self.go_section(1);
                }
                self.foc = Focus::Main;
                self.edit = Some(Edit::Query);
                self.input = self.query.clone();
            }
            Char(' ') => self.open(Overlay::Menu),
            Char(':') => {
                self.open(Overlay::Palette);
                self.edit = Some(Edit::Field);
                self.input.clear();
            }
            Char('?') => self.open(Overlay::Help),
            Char('T') => self.next_theme(),
            Char('z') if inside && self.sec.has_detail() => self.zoom = !self.zoom,

            Char('f') if list && self.current().is_some() => self.toggle_fav(),
            Char('t') if list => self.open(Overlay::Filters),
            Char('x') if list && self.filters_active() => self.clear_filters(),

            Char('g') if gerar => self.start_generate(),
            Char('y') if gerar => self.copy_command(),

            Char('E') if saidas => self.open_output_dir(),
            Char('y') if saidas && self.rows_len() > 0 => self.copy_output_path(),
            Char('d') if saidas && self.rows_len() > 0 => self.delete_output(),
            _ => return false,
        }
        true
    }

    // ---- mouse ----

    pub fn on_hit(&mut self, hit: Hit) {
        if self.edit == Some(Edit::Choice) {
            // clicar de novo no campo aberto passa para a próxima opção
            if matches!(hit, Hit::Row(n) if n == self.gerar_sel) {
                self.cycle_choice(1);
                return;
            }
            self.commit_edit();
        }
        if self.edit == Some(Edit::Field) && self.overlay != Some(Overlay::Palette) {
            self.commit_edit();
        }
        match hit {
            Hit::Section(i) => self.go_section(i),
            Hit::Row(n) => {
                let i = self.sec_index();
                if self.sec == Sec::Gerar {
                    self.gerar_sel = n;
                    self.foc = Focus::Main;
                    self.gerar_activate();
                } else if self.sel[i] == n && self.foc == Focus::Main {
                    self.enter();
                } else {
                    self.sel[i] = n;
                    self.foc = Focus::Main;
                    self.detail_scroll = 0;
                }
            }
            Hit::Detail => {
                if self.can_detail() {
                    self.foc = Focus::Detail;
                }
            }
            Hit::MenuRow(i) => {
                self.overlay_cursor = i;
                self.run_menu();
            }
            Hit::PaletteRow(i) => {
                self.overlay_cursor = i;
                self.go_dest();
            }
            Hit::FilterRow(k) => {
                self.filter_cursor = k;
                self.cycle_filter(k, 1);
            }
            Hit::Key(c) => {
                self.normal_key(c);
            }
            Hit::Close => self.close(),
            Hit::Nothing => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App::new(include_str!("../fixtures/cache_min.json"), Store::default())
    }

    fn keys(a: &mut App, s: &str) {
        for c in s.chars() {
            a.on_key(KeyEvent::from(match c {
                '\n' => KeyCode::Enter,
                '\t' => KeyCode::Tab,
                '\x1b' => KeyCode::Esc,
                c => KeyCode::Char(c),
            }));
        }
    }

    #[test]
    fn loads_only_payloads() {
        let a = app();
        assert!(a.modules.len() >= 5);
        assert!(a.modules.iter().all(|m| m.mtype == "payload"));
    }

    #[test]
    fn search_filters_live() {
        let mut a = app();
        keys(&mut a, "2"); // Busca
        keys(&mut a, "/bind");
        assert!(
            a.visible()
                .iter()
                .all(|&i| a.modules[i].fullname.contains("bind"))
        );
        assert!(!a.visible().is_empty());
    }

    #[test]
    fn ctrl_h_erases_and_ctrl_letters_are_not_typed() {
        use ratatui::crossterm::event::KeyModifiers;
        let mut a = app();
        keys(&mut a, "2/bind");
        a.on_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL));
        assert_eq!(a.query, "bin");
        a.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL));
        assert_eq!(a.query, "bin");
        a.on_key(KeyEvent::from(KeyCode::Backspace));
        assert_eq!(a.query, "bi");
        keys(&mut a, "h");
        assert_eq!(a.query, "bih");
    }

    #[test]
    fn platform_filter_keeps_only_that_platform() {
        let mut a = app();
        keys(&mut a, "2");
        a.filters[0] = PLATFORMS.iter().position(|p| *p == "windows").unwrap();
        for &i in &a.visible() {
            let m = &a.modules[i];
            assert!(
                m.platform.to_lowercase().contains("windows") || m.fullname.contains("windows")
            );
        }
    }

    #[test]
    fn enter_builds_payload_and_fills_form() {
        let mut a = app();
        keys(&mut a, "2\n\n"); // Busca -> detalhe -> montar
        assert_eq!(a.sec, Sec::Gerar);
        let b = a.build.as_ref().unwrap();
        assert!(!b.payload.starts_with("payload/"));
        assert!(b.missing().contains(&"LHOST".to_string()));
    }

    #[test]
    fn prefill_opens_gerar_with_options_set() {
        let mut a = app();
        a.prefill(
            "windows/x64/meterpreter/reverse_tcp",
            &[("LHOST".into(), "10.0.0.1".into())],
        );
        assert_eq!(a.sec, Sec::Gerar);
        let b = a.build.as_ref().unwrap();
        assert_eq!(b.payload, "windows/x64/meterpreter/reverse_tcp");
        assert!(b.opts.iter().any(|(k, v)| k == "LHOST" && v == "10.0.0.1"));
        assert!(b.argv("out.exe").contains(&"LHOST=10.0.0.1".to_string()));
    }

    #[test]
    fn generate_blocks_when_required_missing() {
        let mut a = app();
        keys(&mut a, "2\n\ng");
        assert!(a.generate.is_none(), "sem LHOST não deveria gerar");
        assert!(a.status().unwrap().contains("Falta"));
    }

    #[test]
    fn generate_builds_argv_when_complete() {
        let mut a = app();
        a.store = Store {
            dir: Some(std::env::temp_dir().join(format!("venomscope-gen-{}", std::process::id()))),
        };
        keys(&mut a, "2\n\n");
        // edita o primeiro campo (LHOST)
        a.gerar_sel = 1;
        keys(&mut a, "\n"); // abre edição
        keys(&mut a, "10.0.0.5\n"); // digita e confirma
        a.normal_key(KeyCode::Char('g'));
        let argv = a.generate.as_ref().expect("deveria ter argumentos");
        assert_eq!(argv[0], "-p");
        assert!(argv.iter().any(|x| x == "LHOST=10.0.0.5"));
        assert!(argv.contains(&"-o".to_string()));
        let _ = std::fs::remove_dir_all(a.store.dir.unwrap());
    }

    #[test]
    fn choice_needs_enter_and_arrows_go_both_ways() {
        let mut a = app();
        keys(&mut a, "2\n\n");
        a.gerar_sel = a
            .gerar_fields()
            .iter()
            .position(|i| {
                matches!(
                    i,
                    venom::Item::Field {
                        id: FieldId::Format,
                        ..
                    }
                )
            })
            .unwrap();
        let (start, name) = {
            let b = a.build.as_ref().unwrap();
            (b.format, b.outfile.clone())
        };
        let len = venom::FORMATS.len();
        let fmt = |a: &App| a.build.as_ref().unwrap().format;
        let press = |a: &mut App, k| a.on_key(KeyEvent::from(k));

        press(&mut a, KeyCode::Right);
        assert_eq!((fmt(&a), a.foc), (start, Focus::Main), "sem Enter não muda");

        press(&mut a, KeyCode::Enter);
        press(&mut a, KeyCode::Left);
        assert_eq!(fmt(&a), (start + len - 1) % len);
        assert_eq!((a.sec, a.foc), (Sec::Gerar, Focus::Main));
        press(&mut a, KeyCode::Esc);
        assert_eq!(fmt(&a), start, "Esc desfaz");
        assert_eq!(a.build.as_ref().unwrap().outfile, name);

        press(&mut a, KeyCode::Enter);
        press(&mut a, KeyCode::Right);
        press(&mut a, KeyCode::Enter);
        assert_eq!((fmt(&a), a.edit), ((start + 1) % len, None));

        // mouse: abre, avança e confirma ao clicar em outro lugar
        let row = Hit::Row(a.gerar_sel);
        a.on_hit(row);
        a.on_hit(row);
        assert_eq!((fmt(&a), a.edit), ((start + 2) % len, Some(Edit::Choice)));
        a.on_hit(Hit::Nothing);
        assert_eq!((fmt(&a), a.edit), ((start + 2) % len, None));
    }

    #[test]
    fn shift_e_opens_output_dir_only_in_saidas() {
        let mut a = app();
        let dir = std::env::temp_dir().join(format!("venomscope-open-{}", std::process::id()));
        a.store = Store {
            dir: Some(dir.clone()),
        };
        keys(&mut a, "2E");
        assert!(a.open_dir.is_none());
        keys(&mut a, "5E"); // funciona mesmo sem nenhum arquivo gerado
        let opened = a.open_dir.take().unwrap();
        assert_eq!(opened, dir.join("saida"));
        assert!(opened.is_dir());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn favorites_show_only_favs() {
        let mut a = app();
        a.store = Store {
            dir: Some(std::env::temp_dir().join(format!("venomscope-fav-{}", std::process::id()))),
        };
        let _ = std::fs::remove_dir_all(a.store.dir.as_ref().unwrap());
        keys(&mut a, "2"); // Busca
        a.toggle_fav(); // favorita o primeiro visível
        keys(&mut a, "3"); // Favoritos
        assert_eq!(a.visible().len(), 1);
        let _ = std::fs::remove_dir_all(a.store.dir.clone().unwrap());
    }

    #[test]
    fn enter_retraces_with_esc() {
        let mut a = app();
        keys(&mut a, "2\n"); // Busca -> detalhe
        assert_eq!(a.foc, Focus::Detail);
        keys(&mut a, "\x1b"); // volta para a lista
        assert_eq!((a.sec, a.foc), (Sec::Busca, Focus::Main));
        keys(&mut a, "\x1b"); // volta para o menu
        assert_eq!(a.foc, Focus::Rail);
    }

    #[test]
    fn every_listed_action_has_a_key() {
        for s in 0..Sec::ALL.len() {
            for foc in [Focus::Rail, Focus::Main, Focus::Detail] {
                let mk = || {
                    let mut a = app();
                    keys(&mut a, "2\n\n"); // garante um build para a tela Gerar
                    a.go_section(s);
                    a.foc = foc;
                    a
                };
                if foc == Focus::Detail && !mk().can_detail() {
                    continue;
                }
                for act in mk().actions() {
                    assert!(mk().normal_key(act.code), "{s} {foc:?} {:?}", act.what);
                }
            }
        }
    }

    #[test]
    fn menu_moves_sideways_and_down_enters() {
        let mut a = app();
        a.menu = true;
        a.foc = Focus::Rail;
        a.on_key(KeyEvent::from(KeyCode::Right));
        assert_eq!((a.sec, a.foc), (Sec::Busca, Focus::Rail));
        a.on_key(KeyEvent::from(KeyCode::Down));
        assert_eq!((a.sec, a.foc), (Sec::Busca, Focus::Main));
    }
}
