# venomscope — padrão de design

Irmão do msfscope para o `msfvenom`. TUI em Rust/ratatui que busca payloads,
explica cada um e monta a linha do `msfvenom` para gerar o arquivo. A navegação
e as dicas de tecla são em português; tudo que vem do Metasploit (nomes,
descrições, formatos, encoders) fica em inglês, como no `msfvenom`.

Este arquivo é o contrato de aparência e estrutura. Mudou o padrão, muda aqui
primeiro.

## De onde vêm os dados

- **Catálogo de payloads:** `~/.msf4/store/modules_metadata.json`, lido direto
  do disco na partida. Filtramos para `type == "payload"`. Abre sem esperar o
  Metasploit.
- **Motor:** o próprio `/usr/bin/msfvenom`. A tela Gerar monta a lista de
  argumentos e, no `g`, suspende a TUI e chama o binário herdando o stdio, para
  você ver a saída e os avisos do `msfvenom`.
- **Estado salvo:** favoritos, recentes e tema em `Documentos/venomscope`, em
  arquivos de texto. Os arquivos gerados ficam em `Documentos/venomscope/saida/`.

## Cores

Três temas, trocados com `T` e salvos: **veneno** (padrão, verde sobre fundo
escuro), **ameixa** e **papel** (claro). As telas pedem uma tinta (`Ink`),
nunca um RGB; os valores ficam em `ui/theme.rs`. Só as ilustrações têm cor
própria.

| Tinta | Papel |
|---|---|
| `Acc` | foco, tecla, cursor |
| `Hi` | valor em destaque, mensagem do rodapé |
| `Sec` | título de grupo, valor preenchido |
| `Ok` / `Warn` / `Bad` | sucesso, falta algo, falha |
| `Fg` / `Dim` / `Line` | texto, apoio, moldura |
| `Bg` / `Pan` / `Sel` | fundo, barras, linha escolhida |

`COLORTERM` sem truecolor cai para 256 cores. Com `NO_COLOR`, só negrito e
inverso. Estado nunca depende só da cor: há sempre um sinal (`✓ ! · ★`).

## Ilustrações

Desenhadas célula a célula no `Canvas`, em meio-bloco (`▀▄█`), a 16×12 pixels
(16 colunas por 6 linhas). As cores de cada arte ficam na sua tabela `ink`, o
único lugar com RGB fora do tema.

- `art::VIAL`: o frasco de veneno, na tela inicial e nos estados vazios.
- `art::MENU`: os cinco ícones do menu (caveira, mira, estrela, bomba,
  bandeja).
- `canvas::logo`: `VENOMSCOPE` em blocos.

## Menu em blocos

As cinco seções aparecem como blocos em pixel art no topo quando o terminal tem
pelo menos `MENU_W`×`MENU_H`; abaixo disso, caem para um trilho à esquerda. O
bloco ativo fica colorido e com um brilho diagonal animado pelo `tick`; os
outros ficam apagados. `z` amplia a coluna em foco.

## Seções

| Nº | Seção | O que mostra |
|---|---|---|
| 1 | Início | logo, o frasco, os recentes e a contagem do catálogo por plataforma |
| 2 | Busca | lista de payloads com a caixa de busca, e o painel de detalhe ao lado |
| 3 | Favoritos | os payloads marcados com `f`, com os mesmos filtros |
| 4 | Gerar | o formulário do payload escolhido e a prévia da linha do `msfvenom` |
| 5 | Saídas | os arquivos já gerados, com tamanho e idade |

## Modelo do comando

A tela Gerar monta:

```
msfvenom -p <payload> OPT=val ... -f <formato> -e <encoder> -i <n> \
         -b <badchars> -a <arch> --platform <plataforma> \
         -s <espaço> --encoder-space <n> -n <nops> --pad-nops \
         -x <template> -k -c <addcode> -v <var> \
         --encrypt <tipo> --encrypt-key <k> --encrypt-iv <iv> \
         --service-name <nome> --sec-name <seção> --smallest -o <arquivo>
```

O formulário agora cobre todas as flags de geração do `msfvenom`, agrupadas em
opções do payload, formato e codificação, evasão e tamanho, template e injeção,
criptografia, binário de serviço e arquivo. As flags booleanas (`--smallest`,
`--pad-nops`, `-k`) são campos de ciclo (sim/não); as demais são texto.

Regras do `Build` (`venom.rs`):

- O payload entra sem o prefixo `payload/`.
- As opções saem do tipo do payload: reverse pede `LHOST` e `LPORT`, bind pede
  `LPORT`, exec pede `CMD`.
- O formato tem um palpite pela plataforma do nome; arch e plataforma começam
  no padrão do payload (índice 0) e só entram na linha quando você escolhe.
- `argv` pula os campos vazios e os que estão no padrão. `command_line` põe
  aspas em qualquer argumento com caractere especial, inclusive a `\` dos
  badchars.
- `missing` lista o que falta preencher antes de rodar.

## Regra de dependência

Cada módulo depende só do que está abaixo dele:

```
main → ui → app → {venom, store, catalog} → util
```

`util` não conhece ninguém. `catalog` só lê o JSON. `venom` monta o comando.
`store` lê e escreve em disco. `app` guarda o estado e as teclas. `ui` só
desenha a partir do `app`. `main` tem o loop e chama o `msfvenom`.

## Segurança

Use só em sistemas seus ou com autorização por escrito. O venomscope monta a
linha do `msfvenom` e chama o binário que já está na máquina; ele não adiciona
nenhuma técnica de evasão além das opções que o próprio `msfvenom` documenta.
