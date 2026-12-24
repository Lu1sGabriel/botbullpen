# ADR 0001: interface com Bevy e bevy_egui

Data: 24/12/2026. Situação: aceito (escolha do usuário, registrada no desenho).

## Contexto
A tela precisa mostrar um escritório animado, com um boneco por agente, além de painéis de texto e
botões. As regras de Rust pedem comparar as opções antes do primeiro código de tela.

## Decisão
Usar **Bevy** para o escritório e **bevy_egui** para os painéis e botões.

## Alternativas
| Opção | Observação |
|---|---|
| Tauri | Melhor para texto e formulários, mas a animação seria feita à mão |
| Slint, iced, egui puro | Voltados a telas de aplicativo, não a um cenário animado; não foram comparados a fundo |

## Consequências
- A favor: o escritório pode ter cara de jogo.
- Contra: o Bevy está abaixo da versão 1.0, e atualizar pode exigir ajustes; painéis com muito texto
  dependem do bevy_egui.
- O núcleo (`src/lib.rs`) não depende da tela.
- Bevy e bevy_egui **ainda não são dependências**. Entram no plano das telas, depois de conferir
  versão, licença, manutenção, `unsafe`, `build.rs`, MSRV, features e `cargo deny check`.
