<div align="center">

<img src="assets/venomscope.png" alt="venomscope" width="132">

# venomscope

TUI para montar payloads do `msfvenom` sem decorar formato, encoder e opção de
cada um.

![Rust 1.88+](https://img.shields.io/badge/Rust-1.88%2B-ce422b?logo=rust&logoColor=white)
![ratatui](https://img.shields.io/badge/TUI-ratatui-56d17a)
![Licença MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-c7ef5f)

</div>

Busca o catálogo local do Metasploit, explica cada payload e monta a linha do
`msfvenom` pra gerar o arquivo. Irmão do
[msfscope](https://github.com/PirataZang/msfscope), que faz o mesmo para os
módulos do Metasploit.

A navegação e as dicas de tecla são em português. Tudo que vem do Metasploit
(nomes de payload, descrições, formatos, encoders) fica em inglês, igual ao
`msfvenom`.

## O que já dá para fazer

- **Busca**: lê o catálogo local do Metasploit e lista só os payloads. Cada
  linha mostra o nome, a plataforma e o arch. A busca casa nome, plataforma e
  arch, com os operadores `platform:` e `arch:`. O painel ao lado explica para
  que serve o payload, com a descrição original embaixo.
- **Favoritos**: marque um payload com `f` e ele fica salvo em disco, com os
  mesmos filtros da Busca.
- **Gerar**: `Enter` no payload abre o detalhe e `Enter` de novo leva para o
  formulário. O venomscope já sugere as
  opções pelo tipo (`LHOST`/`LPORT` para reverse, `LPORT` para bind, `CMD` para
  exec) e um formato pela plataforma. O formulário traz todas as flags de
  geração do `msfvenom`, agrupadas: formato e codificação, evasão e tamanho
  (`--smallest`, `-s`, `-n`), template e injeção (`-x`, `-k`, `-c`, `-v`),
  criptografia (`--encrypt` com chave e IV) e o binário de serviço. Preencha o
  que precisa e veja a linha do `msfvenom` montada na hora. `g` roda: o venomscope suspende a TUI, mostra o comando, chama o
  `msfvenom` de verdade e salva o arquivo em `Documentos/venomscope/saida/`.
  `y` copia o comando em vez de rodar.
- **Saídas**: lista os arquivos já gerados, com tamanho e idade. `y` copia o
  caminho, `d` apaga e `Shift+E` abre a pasta no explorador de arquivos.

Tudo é salvo em `Documentos/venomscope`: os favoritos e os recentes em arquivos
de texto, os payloads gerados em `saida/`.

## Requisitos

- [Rust](https://rustup.rs) 1.88 ou mais novo (`rustup` instala o `cargo`).
- O [Metasploit Framework](https://www.metasploit.com) instalado, para o
  `msfvenom` e para o catálogo de payloads.

O venomscope lê o catálogo de `~/.msf4/store/modules_metadata.json`. Esse
arquivo é gerado pelo próprio Metasploit na primeira vez que você abre o
console:

```sh
msfconsole -q -x exit
```

Espere ele terminar de indexar (pode levar um ou dois minutos na primeira vez).
Sem esse arquivo, a Busca abre vazia e avisa.

## Instalação

Com o [Rust](https://rustup.rs) instalado (1.88 ou mais novo), um comando
compila e instala:

```sh
cargo install --git https://github.com/PirataZang/venomscope --locked
```

A compilação leva um ou dois minutos. O executável fica em
`~/.cargo/bin/venomscope`; se esse diretório está no seu `PATH` (o `rustup`
costuma deixar), o comando `venomscope` já funciona.

### Atualizar e desinstalar

| | Comando |
|---|---|
| Atualizar para a versão mais nova | `cargo install --git https://github.com/PirataZang/venomscope --locked --force` |
| Desinstalar | `cargo uninstall venomscope` |

### Sem instalar no sistema

Para compilar e rodar de dentro do repositório:

```sh
git clone https://github.com/PirataZang/venomscope
cd venomscope
cargo run --release
```

## Uso

```sh
venomscope
```

Dentro da TUI:

| Tecla           | O que faz                                        |
| --------------- | ------------------------------------------------ |
| `→` ou `Enter`  | entra na próxima coluna                           |
| `←` ou `Esc`    | volta por onde você veio                          |
| `↑` `↓`         | move ou rola (ou `j` / `k`)                       |
| `1` a `5`       | pula para a seção (`Tab` vai para a próxima)      |
| `←` `→` no menu | troca de seção; `↓` ou `Enter` entra              |
| `Enter` em Gerar | abre o campo; `←` `→` trocam a opção, `Enter` confirma, `Esc` desfaz |
| `Espaço`        | lista o que dá para fazer naquele momento         |
| `Ctrl+P` ou `:` | vai direto a um payload, seção ou tema            |
| `/`             | busca por nome, plataforma ou arch                |
| `t` `x`         | filtros, limpar                                   |
| `f`             | favorita o payload                                |
| `g` `y`         | em Gerar: roda o `msfvenom`, copia o comando      |
| `y` `d`         | em Saídas: copia o caminho, apaga o arquivo       |
| `Shift+E`       | em Saídas: abre a pasta no explorador de arquivos |
| `z`             | amplia a coluna em foco                           |
| `T`             | troca o tema (veneno, ameixa, papel)              |
| `?`             | ajuda                                             |
| `q` ou `Ctrl+C` | sai                                               |

A busca aceita `platform:` e `arch:`. Exemplo: `platform:windows arch:x64 meterpreter`.

O mouse funciona nas seções, listas, abas e dicas do rodapé. As cores pedem um
terminal truecolor; sem ele, o venomscope usa 256 cores, e com `NO_COLOR`,
nenhuma.

Linha de comando:

```sh
venomscope --version
venomscope --help
```

## Segurança

Use só em sistemas seus ou com autorização por escrito. O venomscope monta a
linha do `msfvenom` e chama o binário que já está na sua máquina; ele não
adiciona nenhuma técnica de evasão além das opções que o próprio `msfvenom`
documenta.

## Licença

MIT.
