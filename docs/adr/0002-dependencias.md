# ADR 0002: dependências do núcleo

Data: 24/12/2026. Situação: aceito (as quatro primeiras foram aprovadas pelo usuário; o `process-wrap`
foi aprovado em 25/12/2026, com a duplicata que ele traz).

## Motivo de cada uma
| Biblioteca | Versão | Para quê | Por que não fazer à mão |
|---|---|---|---|
| `serde` (`derive`) | 1.0.230 | Converter os tipos de e para JSON | Padrão do ecossistema; evita código repetido e sujeito a erro |
| `serde_json` | 1.0.157 | Ler e escrever o JSON dos protocolos dos agentes | Parser de JSON próprio é arriscado |
| `thiserror` | 2.0.24 | Declarar os erros do núcleo | Só gera o código de `Display` e `Error` |
| `getrandom` | 0.4.4 | Gerar o caminho aleatório do hook local de permissão | Aleatoriedade segura vem do sistema operacional |
| `process-wrap` | 11.1.0 | Encerrar o agente e o Git com tudo o que eles iniciaram (Job Object do Windows) | Exigiria código `unsafe` nosso |

`getrandom` gera o caminho secreto do hook local e o código das marcas que separam os textos nos
prompts. `serde_json` lê e escreve as mensagens dos agentes nos adaptadores, e o exemplo de console a
usa para mostrar os detalhes de um pedido.

## Por que `process-wrap`
Antes, parar um agente era `taskkill /T` mais o encerramento do próprio processo. Dois casos falhavam,
e hoje têm teste em `tests/agent_process.rs`:
- um programa que o agente estava abrindo no instante da parada continuava rodando;
- se o BotBullpen fosse encerrado à força, o agente continuava trabalhando sozinho.

O Windows resolve os dois com um Job Object: o grupo inteiro termina quando o último identificador dele
é fechado, e só o nosso programa tem um. A biblioteca padrão do Rust não oferece isso.

| Caminho | Por que sim ou não |
|---|---|
| `process-wrap` | Cria o processo suspenso, põe no grupo e só então o deixa rodar, então nada escapa. Funciona com o `Command` da biblioteca padrão |
| `win32job` 2.1.0 | Só cuida do grupo. Não há como criar o processo suspenso e soltá-lo sem `unsafe` nosso |
| Código próprio | Precisa de `unsafe`, que o projeto proíbe (`unsafe_code = "forbid"`) |

Features ligadas: `std`, `job-object`, `kill-on-drop` e `creation-flags` (sem as padrões). Fora do
Windows só o próprio agente é encerrado: `process-group` não foi ligada.

O que ele traz junto:
- 21 pacotes a mais no `Cargo.lock` (de 18 para 39), contando o próprio. O maior é o `windows` 0.101.0,
  da Microsoft. `nix` e `cfg_aliases` só entram fora do Windows.
- Uma duplicata aceita: `syn` 2.0.119 ao lado do 3.0.10 que já usávamos. É usado pelas macros do
  `windows`, só durante a compilação, e não entra no programa. O `deny.toml` ignora só `syn` 2; qualquer
  outra duplicata continua aparecendo.
- Tempo de uma compilação limpa (`cargo build --lib`, uma medição de cada): 18,9 s antes e 22,1 s
  depois.

## O que foi conferido
| | `serde` | `serde_json` | `thiserror` | `getrandom` |
|---|---|---|---|---|
| Licença | MIT ou Apache-2.0 | MIT ou Apache-2.0 | MIT ou Apache-2.0 | MIT ou Apache-2.0 |
| MSRV | 1.71 | 1.71 | 1.77 | 1.85 |
| Último lançamento | 08/12/2026 | 07/12/2026 | 23/12/2026 | 07/12/2026 |
| Último push no GitHub | 24/12/2026 | 07/12/2026 | 23/12/2026 | 07/12/2026 |
| Issues e PRs abertos | 416 | 264 | 34 | 5 |
| Repositório | serde-rs/serde | serde-rs/json | dtolnay/thiserror | rust-random/getrandom |
| Pacote no crates.io | 81 KiB | 157 KiB | 29 KiB | 49 KiB |
| `build.rs` | sim | sim | sim | sim |
| Macro procedural | `serde_derive` | não | `thiserror-impl` | não |
| Linhas com `unsafe` | 2 | 14 | 0 | 109 |
| Features ligadas | `std` (padrão), `derive` | `std` (padrão) | `std` (padrão) | nenhuma |

Nenhuma feature ligada é dispensável: `std` é necessária nas três primeiras, e `getrandom` não liga
nada por padrão. Nenhuma feature `unstable` ou opcional foi ligada.

- Datas e tamanhos: API do crates.io e do GitHub em 24/12/2026. `thiserror` teve três correções
  (2.0.22 a 2.0.24) no dia 23/12/2026.
- `unsafe`: contagem aproximada, por busca de texto no código-fonte baixado. O código não foi auditado.
- `build.rs`: nos três primeiros gera um arquivo em `OUT_DIR` e ajusta a configuração de compilação
  (`serde` e `thiserror` também chamam o `rustc` para ver a versão); no `getrandom` só ajusta a
  configuração. Conferido por busca no arquivo, não por leitura completa.
- Não medido: tempo de compilação e impacto no tamanho do binário.

## Dependências indiretas
| Biblioteca | Vem de | Licença | `build.rs` | Linhas com `unsafe` | MSRV |
|---|---|---|---|---|---|
| `serde_core` 1.0.230 | serde | MIT ou Apache-2.0 | sim | 2 | 1.71 |
| `serde_derive` 1.0.230 | serde | MIT ou Apache-2.0 | não | 0 | 1.71 |
| `thiserror-impl` 2.0.24 | thiserror | MIT ou Apache-2.0 | não | 0 | 1.77 |
| `proc-macro2` 1.0.107 | macros | MIT ou Apache-2.0 | sim | 6 | 1.71 |
| `quote` 1.0.47 | macros | MIT ou Apache-2.0 | sim | 0 | 1.71 |
| `syn` 3.0.10 | macros | MIT ou Apache-2.0 | não | 44 | 1.71 |
| `unicode-ident` 1.0.27 | macros | (MIT ou Apache-2.0) e Unicode-3.0 | não | 2 | 1.71 |
| `itoa` 1.0.19 | serde_json | MIT ou Apache-2.0 | não | 16 | 1.68 |
| `memchr` 2.8.4 | serde_json | Unlicense ou MIT | não | 333 | 1.61 |
| `zmij` 1.0.23 | serde_json | MIT | sim | 70 | 1.71 |
| `cfg-if` 1.0.5 | getrandom | MIT ou Apache-2.0 | não | 0 | 1.32 |
| `libc` 0.2.192 | getrandom (fora do Windows) | MIT ou Apache-2.0 | sim | 796 | 1.65 |
| `r-efi` 7.2.0 | getrandom (só UEFI) | MIT, Apache-2.0 ou LGPL-2.1 (usamos MIT ou Apache) | não | 345 | 1.68 |

Manutenção das indiretas: não conferida uma a uma.

### `process-wrap` e o que ele traz
| Biblioteca | Licença | `build.rs` | Linhas com `unsafe` | MSRV |
|---|---|---|---|---|
| `process-wrap` 11.1.0 | MIT ou Apache-2.0 | não | 34 | 1.88 |
| `indexmap` 2.15.0 | MIT ou Apache-2.0 | não | 16 | 1.85 |
| `equivalent` 1.0.3 | MIT ou Apache-2.0 | não | 0 | 1.6 |
| `hashbrown` 0.17.2 | MIT ou Apache-2.0 | não | 493 | 1.85 |
| `windows` 0.101.0 | MIT ou Apache-2.0 | não | 325.789 (gerado) | 1.85 |
| `windows-*` 0.101.0 (doze: `collections`, `core`, `future`, `implement`, `interface`, `link`, `numerics`, `reference`, `result`, `strings`, `threading`, `time`) | MIT ou Apache-2.0 | não | 1 a 319 cada | 1.85 |
| `syn` 2.0.119 | MIT ou Apache-2.0 | não | 157 | 1.71 |
| `nix` 0.32.0 (fora do Windows) | MIT | sim | 922 | 1.69 |
| `cfg_aliases` 0.2.2 (fora do Windows) | MIT | não | 0 | não informado |
| `bitflags` 2.13.2 (fora do Windows) | MIT ou Apache-2.0 | não | 4 | 1.56 |

`process-wrap`: repositório watchexec/process-wrap, último lançamento em 09/12/2026, último push em
21/12/2026, 3 issues e PRs abertos, 221 KB no crates.io (conferido em 25/12/2026). O código do grupo no
Windows (`std/job_object.rs` e `windows.rs`) foi lido; o resto não.

## Resultado do `cargo deny check`
cargo-deny 0.22.3, em 25/12/2026, com o `process-wrap`: `advisories ok, bans ok, licenses ok, sources ok`.

Licenças permitidas em `deny.toml`: `MIT`, `Apache-2.0` e `Unicode-3.0`. Em 28/12/2026 os
nossos dois pacotes ganharam a licença MIT e entraram na checagem: antes ficavam de fora
(`[licenses.private]`), porque não tinham licença definida.
