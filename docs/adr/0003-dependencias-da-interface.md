# ADR 0003: dependências da interface

Data: 25/12/2026. Situação: **aprovado pelo usuário em 25/12/2026**, as quatro bibliotecas, sem `bevy_text`, com as licenças novas abaixo.
O `winit` entrou como dependência direta em 26/12/2026, também com a aprovação do usuário: veja "`winit`, para o ícone da janela".

A conferência abaixo foi feita antes da aprovação, sem compilar nada: os `build.rs` e as macros não rodaram. As features foram conferidas pela leitura dos manifestos e do código das versões exatas. O que se mediu depois está em "Compilação" e em "Conferido com a janela pronta".

## Motivo de cada uma
| Biblioteca | Versão | Para quê | Por que não fazer à mão | Recomendação |
|---|---|---|---|---|
| `bevy` | 0.20.1 | Janela, laço de eventos e desenho do escritório | É um motor gráfico inteiro | aprovar |
| `bevy_egui` | 0.43.2 | Barras, painéis, botões e campos de texto | Interface com texto, foco, área de transferência e leitor de tela é difícil de acertar | aprovar |
| `rfd` | 0.18.0 | Janela do sistema para escolher a pasta do projeto | Exigiria `unsafe` nosso, que o projeto proíbe | aprovar |
| `jiff` | 1.1.1 | Mostrar a renovação dos limites no fuso do computador | Datas e fusos são fáceis de errar, e ler o fuso do Windows exigiria `unsafe` nosso | aprovar |

Só o pacote `desktop/` as usa. O núcleo (`src/`) continua com as cinco do ADR 0002.

## Features ligadas
```toml
bevy = { version = "0.20.1", default-features = false, features = [
    "std",
    "async_executor",
    "multi_threaded",
    "bevy_log",
    "bevy_winit",
    "bevy_sprite_render",
] }
bevy_egui = { version = "0.43.2", default-features = false, features = [
    "render",
    "default_fonts",
    "manage_clipboard",
    "accesskit",
] }
rfd = { version = "0.18.0", default-features = false, features = ["xdg-portal"] }
jiff = { version = "1.1.1", default-features = false, features = [
    "std",
    "tz-system",
    "tzdb-bundle-platform",
] }
```

| Feature | Por quê |
|---|---|
| `bevy/std`, `async_executor`, `multi_threaded` | Base usada pelo Bevy em programas de computador |
| `bevy/bevy_log` | Registro de falhas |
| `bevy/bevy_winit` | Janela e eventos; liga também `bevy_window` |
| `bevy/bevy_sprite_render` | Câmera 2D, retângulos (`Sprite`) e formas (`Mesh2d`) |
| `bevy_egui/render`, `default_fonts` | Desenhar os painéis, com fontes que têm os acentos do português |
| `bevy_egui/manage_clipboard` | Copiar e colar (11 pacotes no Windows) |
| `bevy_egui/accesskit` | Leitor de tela (nenhum pacote a mais) |
| `rfd/xdg-portal` | Só vale no Linux, onde o `build.rs` do `rfd` exige uma opção. O Windows não precisa de nenhuma |
| `jiff/tz-system`, `tzdb-bundle-platform` | Ler o fuso do sistema. O Windows não tem o banco de fusos: sem a segunda, o fuso não é encontrado |

Ficaram de fora: som, controle de jogo, web, 3D, cenas, `sysinfo_plugin`, `wayland`, `bevy_gizmos`, `bevy_picking`
e `open_url` (texto de agente não abre link).

### O texto do escritório
A lista acima **não** liga `bevy_text`. Os nomes e estados das mesas são escritos pelo egui, por cima das formas
que o Bevy desenha.

| | Sem `bevy_text` (escolhido) | Com `bevy_text` |
|---|---|---|
| Pacotes no Windows | 323 | 363 |
| Pacotes no `Cargo.lock` | 486 | 524 |
| Acentos | As fontes do egui têm | A fonte padrão do Bevy só tem 96 caracteres, sem acentos: seria preciso trazer outra |
| Licenças novas | as mesmas | as mesmas |

O clique em uma mesa é um teste próprio de retângulo, com `EguiWantsInput` dizendo se o clique é de um painel.
A arte do escritório de hoje é desenhada no código, como imagens em memória, e não precisa de feature nenhuma. Imagens
em arquivo vão precisar da feature `png`.

## O que foi conferido
| | `bevy` | `bevy_egui` | `rfd` | `jiff` |
|---|---|---|---|---|
| Licença | MIT ou Apache-2.0 | MIT | MIT | Unlicense ou MIT |
| Quem mantém | organização bevyengine | vladbat00 | PolyMeilex | BurntSushi |
| Último lançamento | 28/10/2026 | 11/12/2026 | 07/11/2026 | 09/12/2026 |
| Último push no GitHub | 25/12/2026 | 21/12/2026 | 28/11/2026 | 24/12/2026 |
| Issues / PRs abertos | 2982 / 735 | 38 / 7 | 73 / 16 | 13 / 0 |
| MSRV | 1.97.1 | 1.95.0 | 1.92 | 1.85 |
| Pacote no crates.io | 904 KiB (só a fachada) | 184 KiB | 63 KiB | 704 KiB |
| `build.rs` no próprio pacote | não | não | sim (só confere o sistema e a feature) | não |
| Macro procedural no próprio pacote | não (vêm nas partes, como `bevy_derive`) | não | não | não |
| Linhas com `unsafe` | 0 (`bevy_ecs`: 2.336) | 2 (nenhuma vale no Windows) | 276, de todos os sistemas | 79 |
| Pacotes que só ela traz, no Windows | 5 | 35 | 1 | 4 |

`bevy` e `bevy_egui` dividem quase todos os pacotes, por isso o número próprio de cada uma é pequeno.
`bevy_egui` 0.43 é a linha do Bevy 0.20, segundo a tabela do projeto, e resolve com o 0.20.1.

### Problemas abertos que nos tocam
- `rfd` 375: no Windows, `set_directory` ignora um caminho escrito com `/`. O programa passa o caminho com `\`
  (`desktop/src/screen/project_picker.rs`).
- `rfd` 276: um relato de um núcleo do processador em 100% com a janela de pastas aberta (versão 0.15.4). Não aconteceu na
  nossa: a medida está em "Conferido com a janela pronta".

## O grafo inteiro
| | Antes | Depois |
|---|---|---|
| Pacotes de terceiros no Windows | 33 | 323 |
| Pacotes no `Cargo.lock` (com os nossos dois) | 39 | 486 |

- As versões do núcleo no `Cargo.lock` não mudam.
- MSRV: o maior declarado é 1.97.1 (`bevy` e as partes do `wesl`), abaixo do nosso 1.101. Dos pacotes do Windows,
  78 não declaram MSRV.
- `build.rs`: 32 pacotes no Windows. O do `blake3` (vem do `bevy_asset`) monta arquivos `.asm` com as ferramentas do Visual Studio.
- Macros procedurais: 27 pacotes no Windows.
- `unsafe` no grafo do Windows, por busca de texto: cerca de 29 mil linhas, mais 682 mil geradas nos pacotes `windows*`.
  Não foi auditado.
- Download: cerca de 54 MB compactados.
- Duplicatas: 17 nomes no Windows, `syn` incluído. A maior parte é o `windows` 0.62 (`wgpu`) ao lado do 0.101 (`process-wrap`).
  Continuam só como aviso.

## Licenças novas
| Licença | Quem traz | Onde | O que pede |
|---|---|---|---|
| Zlib | `foldhash`, `slotmap`, `const_panic`, `typewit`; `tracing-oslog` | Windows; o último só na Apple | Não dizer que o original é seu e marcar alterações no código |
| MIT-0 | `encase`, `encase_derive`, `encase_derive_impl` | Windows | Nada. É a MIT sem a obrigação do aviso |
| BSL-1.0 | `clipboard-win`, `error-code` | Windows | Manter o aviso ao distribuir o código-fonte. O programa compilado não precisa |
| ISC | `libloading` | Windows | Manter o aviso de autoria, como a MIT |
| OFL-1.1 e Ubuntu-font-1.0 | `epaint_default_fonts` (fontes do egui) | Windows | Entregar o aviso e a licença junto; não vender a fonte sozinha (OFL); não usar o nome em fonte modificada |

Nenhuma obriga a abrir o nosso código. **Antes de entregar o programa compilado a outra pessoa, é preciso um arquivo com
os avisos de licença:** as fontes, a MIT e a ISC pedem isso. O instalador leva esse arquivo (ADR 0004).

Mudança no `deny.toml`: `MIT-0` e `Zlib` na lista geral, por virem de vários pacotes e pedirem pouco; as outras
só para o pacote que as traz.
```toml
allow = [
    "Apache-2.0",
    "MIT",
    "MIT-0",
    "Unicode-3.0",
    "Zlib",
]
exceptions = [
    { crate = "clipboard-win", allow = ["BSL-1.0"] },
    { crate = "epaint_default_fonts", allow = ["OFL-1.1", "Ubuntu-font-1.0"] },
    { crate = "error-code", allow = ["BSL-1.0"] },
    { crate = "libloading", allow = ["ISC"] },
]
```

## Resultado do `cargo deny check`
cargo-deny 0.22.3, base de avisos de 24/12/2026.
- Com o `deny.toml` atual: `advisories ok, bans ok, licenses FAILED, sources ok` (12 pacotes, os da tabela acima).
- Com a mudança proposta: `advisories ok, bans ok, licenses ok, sources ok`.
- Nenhum aviso de vulnerabilidade, abandono, `unsound` ou versão retirada, também com `unsound = "all"`.

- Depois da aprovação, com o pacote `desktop/` e o `deny.toml` novo, `cargo deny --workspace check`:
  `advisories ok, bans ok, licenses ok, sources ok`. Sem `--workspace`, o Bevy fica fora da conferência, sem aviso.

Evitado pela escolha de features: a feature `2d` completa liga `wayland`, que traz o `ttf-parser` 0.25.1, sem manutenção
(RUSTSEC-2026-0192, sem correção). Só entra no Linux, mas reprovaria o `cargo deny`.

## Compilação
Medida em 25/12/2026, no Windows, com 28 threads, 32 GB de memória e os pacotes já baixados. Uma medição só.

| | Pacotes compilados | Tempo | Pasta `target` |
|---|---|---|---|
| `cargo build -p botbullpen-desktop`, do zero, perfil de desenvolvimento | 323 | 70 s | 4,5 GB |
| `cargo test --no-run` na raiz (só o núcleo), do zero | 34 | 15 s | não medida |

- O conjunto de features compila no Windows, com `unsafe_code = "forbid"` no nosso pacote.
- Os 486 pacotes do `Cargo.lock` são os previstos, e nenhum dos 39 que já havia mudou de versão.
- Essa medição é de um pacote que ainda não usava o Bevy nem o egui. A da janela pronta vem a seguir.

## Conferido com a janela pronta
Em 26/12/2026, no Windows 11, com um Core i7-14700 (28 threads), 32 GB de memória e os pacotes já baixados. Cada
compilação começou em uma pasta `target` vazia, apagada depois. Uma medição só de cada.

"Pacotes compilados" é o número de linhas `Compiling` que o Cargo escreveu, com os nossos dois pacotes. Para contar de novo, no
PowerShell e com a pasta `target` vazia (sem `--release`, a outra linha da tabela):

```powershell
(cargo build --release -p botbullpen-desktop --locked 2>&1 | Select-String '^\s*Compiling').Count
```

| | Pacotes compilados | Tempo | Pasta `target` | Programa |
|---|---|---|---|---|
| `cargo build --release -p botbullpen-desktop --locked` | 323 | 7 min 17 s | 1,5 GB | 48.321.536 bytes (46 MiB) |
| `cargo build -p botbullpen-desktop --locked` | 323 | 1 min 38 s | 6,0 GB | 123.941.376 bytes (118 MiB) |

- Este conjunto de features abre a janela no Windows, também na compilação final.
- `rfd` 276, no Windows: a janela de pastas aberta usou em média 2,1 % de um núcleo, com pico de 22 %. Antes de abrir, o
  programa usava 0,6 %, e depois de fechar, 0,3 %.

## `winit`, para o ícone da janela
Acrescentado em 26/12/2026. É a biblioteca que o Bevy já usa para abrir a janela.

- **Por que existe:** sem ela, o canto da barra de título fica com o ícone genérico do Windows. O Bevy 0.20.1 não tem como pôr o
  ícone, e não repassa o tipo que a janela dele pede (`winit::window::Icon`). À mão, exigiria `unsafe` nosso.
- **Onde:** só em `desktop/src/screen/window_icon.rs`.
- **Custo:** nenhum pacote a mais e nenhuma feature ligada por nós (`default-features = false`). O `Cargo.lock` ganhou uma linha: o
  nome dela na lista do nosso pacote. O que custa é a versão, que acompanha a do Bevy. Com outra, o ícone seria de um tipo que a
  janela do Bevy não aceita, e o programa não compila: não passa sem ser visto.

| | `winit` 0.30.13 |
|---|---|
| Licença | Apache-2.0, já aceita no `deny.toml` |
| Quem mantém | organização rust-windowing |
| Lançamento | 02/03/2026, a última estável. A 0.31 está em beta, a mais nova de 08/12/2026 |
| Último push no GitHub | 26/12/2026 |
| Issues / PRs abertos | 552 / 260 |
| MSRV | 1.70 |
| Pacote no crates.io | 591 KiB |

## Fontes da tela
Acrescentadas em 27/12/2026. São dois arquivos em `desktop/fonts/`, e não um pacote: nada mudou no `Cargo.toml`.

- **Por que existem:** a fonte padrão do egui é fina e sem personalidade, e não combina com a arte. O usuário escolheu este par
  entre quatro fontes, vendo imagens da própria janela.
- **Onde:** só `desktop/src/screen/lettering.rs` as usa. Vão dentro do programa (`include_bytes!`), que nunca baixa uma fonte.
- **Custo:** 188 KiB no programa.
- **A `default_fonts` do egui continua:** dela vêm os ícones, que as duas não têm, e a fonte de largura fixa de código, comando,
  diff e pedido de permissão.
- **Licença:** a OFL permite usar, embutir e distribuir, com o texto dela junto. Cada pasta tem o `OFL.txt`, e o `package_files` o
  põe em `LICENCAS.txt`. Os arquivos são os originais, sem mudança.

| | Jersey 10 | Atkinson Hyperlegible Next |
|---|---|---|
| Para quê | Placas, botões e títulos | O que se lê |
| Versão | 1.001 | 2.001 |
| Tamanho | 77.732 bytes | 114.552 bytes, com todos os pesos |
| Licença | OFL-1.1 | OFL-1.1 |
| De quem | The Soft Type Project Authors | The Atkinson Hyperlegible Next Project Authors |
| Origem | Google Fonts, <https://github.com/scfried/soft-type-jersey> | Google Fonts, <https://github.com/googlefonts/atkinson-hyperlegible-next> |

Ficaram de fora a Pixelify Sans e a Nunito, que também estavam nas imagens.

## Alternativas deixadas de fora
| | Esforço | Risco |
|---|---|---|
| Campo próprio para a pasta, no lugar do `rfd` | Pequeno: um campo de texto. A conferência da pasta já é necessária | Baixo, mas pior de usar: digitar ou colar o caminho. Economiza 1 pacote |
| Mostrar UTC, no lugar do `jiff` | Pequeno, mas ainda é preciso ler a data ISO e os segundos desde 1970, e calcular o dia | O usuário no Brasil lê um horário 3 horas adiantado, às vezes no dia errado. Economiza 4 pacotes |

As duas são viáveis se alguma biblioteca for recusada. Pelo que economizam, não compensam.

## Não verificado
- Manutenção das indiretas, uma a uma. O `cargo deny` só mostra as que têm aviso registrado.
- Linux e macOS: só a resolução dos pacotes foi conferida. No macOS, a escolha da pasta não deve funcionar: o `rfd` só
  abre a janela dele na thread principal, e o programa a abre em outra.
