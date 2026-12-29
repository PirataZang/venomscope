//! O que o venomscope guarda em Documentos/venomscope: favoritos (lista de
//! payloads), recentes e os arquivos gerados em `saida/`. Sem pasta (testes),
//! favoritos e recentes ficam só na memória.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::util;

const FAVS: &str = "favoritos.txt";
const RECENTS: &str = "recentes.txt";
const PREFS: &str = "preferencias.txt";

/// Acesso a Documentos/venomscope. `dir` None = sem disco (testes).
#[derive(Clone, Debug, Default)]
pub struct Store {
    pub dir: Option<PathBuf>,
}

fn lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .map(|s| {
            s.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn write_lines(dir: &Path, file: &str, list: &[String]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(file);
    fs::write(&path, list.join("\n"))?;
    util::give_back(&path);
    util::give_back(dir);
    Ok(())
}

impl Store {
    /// Abre (sem criar nada) a pasta Documentos/venomscope do usuário.
    pub fn open() -> Store {
        Store {
            dir: util::venom_dir(),
        }
    }

    pub fn favorites(&self) -> Vec<String> {
        self.dir
            .as_ref()
            .map(|d| lines(&d.join(FAVS)))
            .unwrap_or_default()
    }

    /// Liga/desliga o favorito; devolve o novo estado (true = agora favorito).
    pub fn toggle_favorite(&self, fullname: &str) -> bool {
        let mut list = self.favorites();
        let now = match list.iter().position(|x| x == fullname) {
            Some(i) => {
                list.remove(i);
                false
            }
            None => {
                list.push(fullname.to_string());
                true
            }
        };
        if let Some(dir) = &self.dir {
            let _ = write_lines(dir, FAVS, &list);
        }
        now
    }

    pub fn recents(&self) -> Vec<String> {
        self.dir
            .as_ref()
            .map(|d| lines(&d.join(RECENTS)))
            .unwrap_or_default()
    }

    /// Põe `fullname` no topo dos recentes (sem repetir), até 20.
    pub fn push_recent(&self, fullname: &str) {
        let mut list = self.recents();
        list.retain(|x| x != fullname);
        list.insert(0, fullname.to_string());
        list.truncate(20);
        if let Some(dir) = &self.dir {
            let _ = write_lines(dir, RECENTS, &list);
        }
    }

    pub fn theme(&self) -> usize {
        self.dir
            .as_ref()
            .and_then(|d| lines(&d.join(PREFS)).into_iter().next())
            .and_then(|l| l.strip_prefix("tema ").map(str::to_string))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0)
    }

    pub fn save_theme(&self, pal: usize) {
        if let Some(dir) = &self.dir {
            let _ = write_lines(dir, PREFS, &[format!("tema {pal}")]);
        }
    }

    /// Caminho absoluto de um arquivo gerado, dentro de `saida/`.
    pub fn output_path(&self, name: &str) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join("saida").join(name))
    }

    /// Garante que a pasta `saida/` existe.
    pub fn ensure_output_dir(&self) -> io::Result<()> {
        if let Some(dir) = &self.dir {
            let out = dir.join("saida");
            fs::create_dir_all(&out)?;
            util::give_back(&out);
            util::give_back(dir);
        }
        Ok(())
    }

    /// Arquivos gerados: (nome, bytes, mtime), do mais novo para o mais velho.
    pub fn outputs(&self) -> Vec<Output> {
        let Some(dir) = &self.dir else {
            return Vec::new();
        };
        let Ok(rd) = fs::read_dir(dir.join("saida")) else {
            return Vec::new();
        };
        let mut v: Vec<Output> = rd
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                if !m.is_file() {
                    return None;
                }
                Some(Output {
                    name: e.file_name().into_string().ok()?,
                    bytes: m.len(),
                    mtime: m.modified().ok()?,
                })
            })
            .collect();
        v.sort_by(|a, b| b.mtime.cmp(&a.mtime).then(a.name.cmp(&b.name)));
        v
    }
}

/// Um arquivo gerado, para a tela Saídas.
#[derive(Clone, Debug)]
pub struct Output {
    pub name: String,
    pub bytes: u64,
    pub mtime: std::time::SystemTime,
}

/// Tamanho curto: 1.2 KB, 3.4 MB.
pub fn human_size(bytes: u64) -> String {
    const U: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> Store {
        let dir = std::env::temp_dir().join(format!(
            "venomscope-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        Store { dir: Some(dir) }
    }

    #[test]
    fn favorites_round_trip() {
        let s = tmp();
        let p = "payload/windows/x64/meterpreter/reverse_tcp";
        assert!(s.toggle_favorite(p));
        assert_eq!(s.favorites(), vec![p.to_string()]);
        assert!(!s.toggle_favorite(p));
        assert!(s.favorites().is_empty());
        let _ = fs::remove_dir_all(s.dir.unwrap());
    }

    #[test]
    fn recents_dedup_and_cap() {
        let s = tmp();
        for i in 0..25 {
            s.push_recent(&format!("payload/p{i}"));
        }
        s.push_recent("payload/p0");
        let r = s.recents();
        assert_eq!(r.len(), 20);
        assert_eq!(r[0], "payload/p0");
        let _ = fs::remove_dir_all(s.dir.unwrap());
    }

    #[test]
    fn lists_generated_files_newest_first() {
        let s = tmp();
        s.ensure_output_dir().unwrap();
        let out = s.dir.as_ref().unwrap().join("saida");
        fs::write(out.join("a.exe"), b"aaaa").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(out.join("b.elf"), b"bbbbbb").unwrap();
        let o = s.outputs();
        assert_eq!(o.len(), 2);
        assert_eq!(o[0].name, "b.elf");
        assert_eq!(o[0].bytes, 6);
        let _ = fs::remove_dir_all(s.dir.unwrap());
    }

    #[test]
    fn human_size_reads_right() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(2048), "2.0 KB");
    }
}
