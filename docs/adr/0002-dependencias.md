# ADR 0002: dependências do núcleo

Data: 24/12/2026. Situação: aceito (as quatro foram aprovadas pelo usuário).

## Motivo de cada uma
| Biblioteca | Versão | Para quê | Por que não fazer à mão |
|---|---|---|---|
| `serde` (`derive`) | 1.0.230 | Converter os tipos de e para JSON | Padrão do ecossistema; evita código repetido e sujeito a erro |
| `serde_json` | 1.0.157 | Ler e escrever o JSON dos protocolos dos agentes | Parser de JSON próprio é arriscado |
| `thiserror` | 2.0.24 | Declarar os erros do núcleo | Só gera o código de `Display` e `Error` |
| `getrandom` | 0.4.4 | Gerar o caminho aleatório do hook local de permissão | Aleatoriedade segura vem do sistema operacional |

`getrandom` gera o caminho secreto do hook local e o código das marcas que separam os textos nos
prompts. `serde_json` lê e escreve as mensagens dos agentes nos adaptadores, e o exemplo de console a
usa para mostrar os detalhes de um pedido.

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

## Resultado do `cargo deny check`
cargo-deny 0.22.3, em 24/12/2026: `advisories ok, bans ok, licenses ok, sources ok`.

Licenças permitidas em `deny.toml`: `MIT`, `Apache-2.0` e `Unicode-3.0`. O nosso crate não é
publicado e ainda não tem licença definida, por isso fica fora da checagem de licenças
(`[licenses.private]`).
