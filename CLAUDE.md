# BotBullpen

## O que é
Programa de desktop em Rust + Bevy para orquestrar agentes de IA e ver o trabalho em um escritório
com bonecos. Padrão: Claude Code implementa e Gemini (`agy`) revisa; o agente de cada papel é
escolhido pelo usuário. Usado pelo dono e por um amigo, cada um com as próprias contas.

## Por que existe
Para o usuário acompanhar e conferir os agentes com o mouse, sem depender de terminal nem do resumo
de um agente.

## Situação
O núcleo, a janela e o instalador estão prontos. As partes do roteiro com os agentes de verdade e com o instalador ainda não
foram feitas (`docs/testes/interface-roteiro.md`). O Codex também pode ser escolhido, mas ainda não foi testado com uma conta
de verdade (`docs/testes/codex-roteiro.md`; desenho em `docs/superpowers/specs/2026-12-26-botbullpen-codex-design.md`). São dois
pacotes:

| Pacote | O que é | Desenho (`docs/superpowers/specs/`) | Plano (`docs/superpowers/plans/`) |
|---|---|---|---|
| `botbullpen`, na raiz (`src/`) | O núcleo: agentes, execução, instalação dos programas e textos em comum. Sem Bevy nem egui. `examples/run_in_console.rs` o testa no console | `2026-12-24-botbullpen-design.md` | `2026-12-24-botbullpen-core.md` |
| `botbullpen-desktop`, em `desktop/` | A janela que o usuário abre. Tem o próprio CLAUDE.md | `2026-12-25-botbullpen-interface-design.md`; para a aparência, `2026-12-26-botbullpen-pixel-office-design.md`, e para a introdução, `2026-12-26-botbullpen-introducao-design.md` | `2026-12-25-botbullpen-interface.md` |

A pasta `installer/` faz o instalador do Windows (ADR 0004; tem o próprio CLAUDE.md).

A tela é um escritório vivo em pixel art, desenhado no código, sem arquivo de imagem. Para vê-lo sem gastar cota:
`cargo run --release -p botbullpen-desktop --example demo`.

O `README.md` é a página de apresentação, curta. O uso está em `docs/guia.md`, e o que o programa não garante, em `docs/limites.md`:
mudou algo que o usuário nota, atualize esses dois. As imagens do README, em `docs/imagens/`, vêm da demonstração. A licença é a
MIT (`LICENSE`).

## Regras do projeto
- Código em inglês; documentação e textos da tela em pt-BR.
- Modo automático (padrão) usa o modo automático de cada agente; nunca pular todas as verificações.
- Pedido de permissão que chegar ao programa só é aprovado com um clique do usuário.
- Nada é baixado nem instalado sem o clique do usuário na tela da introdução. O programa nunca pede, vê ou guarda uma senha.
- Orquestrador e revisores são sempre só leitura.
- Sem veredito do revisor, a revisão não aconteceu.
- Arte original: não copiar personagens, cenários ou marca de outros jogos.
- Biblioteca nova só com aprovação do usuário.
- Antes de concluir: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo test --workspace --locked` e `cargo deny --workspace check`. Sem `--workspace`, o pacote `desktop/` fica de
  fora sem aviso.
