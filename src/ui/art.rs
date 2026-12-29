//! Ilustrações em pixel: cada letra é um pixel, duas linhas viram uma de `▀`.
//! `.` é transparente. 16 pixels de largura por 12 de altura (6 linhas na tela).

pub struct Art {
    pub rows: [&'static str; 12],
    pub ink: &'static [(char, (u8, u8, u8))],
}

/// Frasco de veneno: a ilustração grande da tela inicial e dos estados vazios.
pub const VIAL: Art = Art {
    rows: [
        "......kkkk......",
        ".....kkkkkk.....",
        "......awla......",
        "......alla......",
        "....assssssa....",
        "...alllllllla...",
        "...awsssssssa...",
        "...asssbssssa...",
        "...assssdddda...",
        "....assdddda....",
        ".....aaaaaa.....",
        "......aaaa......",
    ],
    ink: &[
        ('a', (0x2a, 0x45, 0x33)),
        ('k', (0x8a, 0x5a, 0x33)),
        ('w', (0xe9, 0xf6, 0xec)),
        ('l', (0xc7, 0xef, 0x5f)),
        ('s', (0x56, 0xd1, 0x7a)),
        ('d', (0x33, 0x9a, 0x5c)),
        ('b', (0xe3, 0xf7, 0x9a)),
    ],
};

/// Ícones do menu, na ordem de `Sec::ALL`: 10 por 8 pixels (10x4 na tela). As
/// letras são papéis do tema: `a` cor do grupo, `b` sombra, `w` texto, `d`
/// fundo, `s` verde, `y` destaque, `r` vermelho.
pub const MENU: [[&str; 8]; 5] = [
    // Início: caveira
    [
        "..aaaaaa..",
        ".aaaaaaaa.",
        "aaaaaaaaaa",
        "aabbaabbaa",
        "aaaabbaaaa",
        ".aaaaaaaa.",
        ".a.aa.aa.a",
        "..a.aa.a..",
    ],
    // Busca: mira sobre alvo
    [
        "....aa....",
        "..aaaaaa..",
        ".aa.aa.aa.",
        "aa.awwa.aa",
        "aa.awwa.aa",
        ".aa.aa.aa.",
        "..aaaaaa..",
        "....aa....",
    ],
    // Favoritos: estrela
    [
        "....aa....",
        "...aaaa...",
        "aaaaaaaaaa",
        ".aawaaaaa.",
        "..aaaaaa..",
        "..aaaaaa..",
        ".aaa..aaa.",
        ".a......a.",
    ],
    // Gerar: bomba com pavio aceso
    [
        ".......yy.",
        "......ry..",
        ".....r....",
        "...bbbb...",
        "..aaaaaa..",
        ".aaaaaaaa.",
        ".aawaaaaa.",
        "..aaaaaa..",
    ],
    // Saídas: bandeja de saída
    [
        ".aw....wa.",
        ".aw....wa.",
        ".aw.ss.wa.",
        ".awssssaw.",
        ".aaaaaaaa.",
        "..a....a..",
        "..aaaaaa..",
        "..........",
    ],
];

/// Letras do logo: 6 linhas de pixels, `1` aceso (3 linhas de `▀` na tela).
pub fn glyph(c: char) -> [&'static str; 6] {
    match c {
        'V' => ["10001", "10001", "10001", "01010", "00100", "00000"],
        'E' => ["1111", "1000", "1110", "1000", "1111", "0000"],
        'N' => ["1001", "1101", "1011", "1001", "1001", "0000"],
        'O' => ["0110", "1001", "1001", "1001", "0110", "0000"],
        'M' => ["10001", "11011", "10101", "10001", "10001", "00000"],
        'S' => ["0111", "1000", "0110", "0001", "1110", "0000"],
        'C' => ["0111", "1000", "1000", "1000", "0111", "0000"],
        'P' => ["1110", "1001", "1110", "1000", "1000", "0000"],
        _ => [""; 6],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_icons_are_10_wide_and_known() {
        for icon in &MENU {
            for r in icon {
                assert_eq!(r.len(), 10, "{r}");
                assert!(r.chars().all(|c| ".abwdsyr".contains(c)), "{r}");
            }
        }
    }

    #[test]
    fn vial_rows_are_16_wide_and_known() {
        for r in VIAL.rows {
            assert_eq!(r.len(), 16, "{r}");
            assert!(
                r.chars()
                    .all(|c| c == '.' || c == ' ' || VIAL.ink.iter().any(|i| i.0 == c))
            );
        }
    }

    #[test]
    fn logo_covers_venomscope() {
        for c in "VENOMSCOPE".chars() {
            assert!(!glyph(c)[0].is_empty(), "sem glifo para {c}");
        }
    }
}
