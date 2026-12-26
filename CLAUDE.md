# BotBullpen

## O que é
Programa de desktop em Rust + Bevy para orquestrar agentes de IA e ver o trabalho em um escritório
com bonecos. Padrão: Claude Code implementa e Gemini (`agy`) revisa; o agente de cada papel é
escolhido pelo usuário. Usado pelo dono e por um amigo, cada um com as próprias contas.

## Por que existe
Para o usuário acompanhar e conferir os agentes com o mouse, sem depender de terminal nem do resumo
de um agente.

## Situação
O núcleo está pronto (plano em `docs/superpowers/plans/2026-12-24-botbullpen-core.md`, desenho em
`docs/superpowers/specs/2026-12-24-botbullpen-design.md`), com um exemplo de console para testá-lo
(`examples/run_in_console.rs`, ver o README). A interface está em construção no pacote `desktop/` (tem o próprio
CLAUDE.md), pelo plano `docs/superpowers/plans/2026-12-25-botbullpen-interface.md`. Ainda não há janela.

## Regras do projeto
- Código em inglês; documentação e textos da tela em pt-BR.
- Modo automático (padrão) usa o modo automático de cada agente; nunca pular todas as verificações.
- Pedido de permissão que chegar ao programa só é aprovado com um clique do usuário.
- Orquestrador e revisores são sempre só leitura.
- Sem veredito do revisor, a revisão não aconteceu.
- Arte original: não copiar personagens, cenários ou marca de outros jogos.
- Biblioteca nova só com aprovação do usuário.
- Antes de concluir: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `cargo test --workspace --locked` e `cargo deny --workspace check`. Sem `--workspace`, o pacote `desktop/` fica de
  fora sem aviso.
