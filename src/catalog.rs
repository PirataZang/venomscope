//! Catálogo de módulos: lê `~/.msf4/store/modules_metadata.json` (lógica pura).
//! Tudo que vem daqui é texto do MSF e fica em inglês, como no msfconsole.

use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct Module {
    pub name: String,        // título legível
    pub fullname: String,    // ex.: exploit/windows/smb/ms17_010_eternalblue
    pub mtype: String,       // exploit, auxiliary, payload, post, encoder, nop, evasion
    pub rank: i64,           // 0..600
    pub year: Option<i32>,   // ano do disclosure, quando houver
    pub check: bool,         // o módulo implementa check
    pub platform: String,    // "Windows", "Linux,Unix", ...
    pub description: String, // descrição original (inglês)
    pub references: Vec<String>,
    pub rport: Option<i64>,
    pub authors: Vec<String>,
    pub targets: Vec<String>,
}

impl Module {
    /// CVEs citados nas referências (ex.: "CVE-2017-0144").
    pub fn cve_list(&self) -> Vec<&str> {
        self.references
            .iter()
            .filter(|r| r.starts_with("CVE-"))
            .map(String::as_str)
            .collect()
    }
}

fn year_of(date: &str) -> Option<i32> {
    date.get(0..4)
        .and_then(|y| y.parse().ok())
        .filter(|y| *y > 1970)
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Lê o JSON do cache. Em erro de parsing (vazio, truncado) devolve lista vazia.
pub fn load_cache(json: &str) -> Vec<Module> {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(map.len());
    for m in map.values() {
        let s = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        out.push(Module {
            name: s("name"),
            fullname: s("fullname"),
            mtype: s("type"),
            rank: m.get("rank").and_then(Value::as_i64).unwrap_or(0),
            year: year_of(&s("disclosure_date")),
            check: m.get("check").and_then(Value::as_bool).unwrap_or(false),
            platform: s("platform"),
            description: s("description"),
            references: m.get("references").map(strings).unwrap_or_default(),
            // rport às vezes é string ("80"), às vezes inteiro
            rport: m
                .get("rport")
                .and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok())),
            authors: m.get("author").map(strings).unwrap_or_default(),
            targets: m.get("targets").map(strings).unwrap_or_default(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: &str = r#"{
      "exploit/windows/smb/ms17_010_eternalblue": {
        "name":"MS17-010 EternalBlue","fullname":"exploit/windows/smb/ms17_010_eternalblue",
        "type":"exploit","rank":200,"disclosure_date":"2017-03-14 00:00:00 -0300",
        "check":true,"platform":"Windows","description":"port of ETERNALBLUE",
        "references":["CVE-2017-0144","URL-https://x"],"rport":445,"author":["wvu"]
      },
      "auxiliary/scanner/ssh/ssh_login": {
        "name":"SSH Login","fullname":"auxiliary/scanner/ssh/ssh_login","type":"auxiliary",
        "rank":300,"disclosure_date":"1999-01-01 00:00:00 -0200","check":false,
        "platform":"","description":"ssh logins","references":["CVE-1999-0502"],"rport":22
      },
      "post/multi/gather/env": {
        "name":"Env","fullname":"post/multi/gather/env","type":"post","rank":500,
        "disclosure_date":"","check":false,"platform":"Linux,Unix,Windows",
        "description":"gather env","references":[],"rport":null
      }
    }"#;

    #[test]
    fn loads_three_modules() {
        let m = load_cache(MIN);
        assert_eq!(m.len(), 3);
    }

    #[test]
    fn dateless_module_has_no_year() {
        let m = load_cache(MIN);
        let env = m.iter().find(|x| x.mtype == "post").unwrap();
        assert_eq!(env.year, None);
        let eb = m.iter().find(|x| x.rank == 200).unwrap();
        assert_eq!(eb.year, Some(2017));
    }

    #[test]
    fn extracts_cves() {
        let m = load_cache(MIN);
        let eb = m
            .iter()
            .find(|x| x.fullname.contains("eternalblue"))
            .unwrap();
        assert_eq!(eb.cve_list(), vec!["CVE-2017-0144"]);
    }

    #[test]
    fn rport_and_nulls() {
        let m = load_cache(MIN);
        assert_eq!(
            m.iter().find(|x| x.rport == Some(445)).unwrap().name,
            "MS17-010 EternalBlue"
        );
        assert!(m.iter().any(|x| x.rport.is_none()));
    }

    #[test]
    fn bad_json_is_empty() {
        assert!(load_cache("").is_empty());
        assert!(load_cache("{bad").is_empty());
        assert!(load_cache("[]").is_empty());
    }

    /// Lê o cache real do usuário (quando existe). Rode com `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn loads_real_cache() {
        let path = crate::util::cache_path().expect("sem HOME");
        let json = std::fs::read_to_string(&path).expect("cache não encontrado");
        let mods = load_cache(&json);
        assert!(
            mods.len() > 5000,
            "esperava milhares de módulos, veio {}",
            mods.len()
        );
        assert!(mods.iter().any(|m| m.fullname.contains("eternalblue")));
    }
}
