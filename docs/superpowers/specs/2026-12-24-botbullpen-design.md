# BotBullpen: desenho da primeira versão

Data: 24/12/2026. Situação: **aguardando aprovação**.

## Para que serve

Um programa de desktop para orquestrar agentes de IA com o mouse e **ver** o trabalho acontecendo,
como um escritório com bonecos. O usuário não precisa confiar no resumo de um agente: ele abre o que
cada um fez, o que mudou nos arquivos e o que o revisor respondeu.

Quem usa: o dono e um amigo, cada um na própria máquina e com as próprias contas. O amigo usa Claude,
Gemini e Codex.

## Objetivos da versão 1

1. Escolher a pasta de um projeto (repositório Git) e escrever um pedido.
2. Executar sempre a mesma sequência: orquestrar, implementar, revisar.
3. Mostrar um boneco por agente, com o estado ao vivo.
4. Clicar em um boneco e ler as mensagens e as ferramentas usadas.
5. Trabalhar em **modo automático** (padrão) ou **manual**, e responder com botões aos pedidos de
   permissão que chegarem.
6. Ver o diff, a resposta original do revisor e o veredito, gravados em `.botbullpen/runs/` no projeto.
7. **Escolher qual agente faz cada papel** (padrão: Claude orquestra e implementa, Gemini revisa).
8. **Tela de verificação inicial:** mostra quais agentes estão instalados e conectados, e como resolver.
9. **Botão "Parar tudo":** encerra os agentes abertos pelo programa e nega o que estiver pendente.
10. **Limites na tela:** janela de 5 horas e semanal de cada agente, com o horário de renovação.
    Sem informação, aparece "não informado".
11. **Escolher quantos** implementadores e revisores usar.

Os itens 8 e 9 são sugestões acrescentadas e podem ser cortados.

## Modo automático e manual

O modo é escolhido na tela e vale para os implementadores. Orquestrador e revisores são **sempre só
leitura**, em qualquer modo.

| Agente | Automático (padrão) | Manual |
|---|---|---|
| Claude | `--permission-mode auto` | `--permission-mode default` |
| Gemini (`agy acp`) | modo `auto` | modo `default` |
| Codex | `on-request` com revisor `auto_review` (conferir o esquema) | `on-request` com revisor `user` |

- "Automático" é o modo automático **do próprio agente**, que bloqueia ou pergunta em ações
  arriscadas. Nunca é a opção que pula todas as verificações.
- No automático, o agente age sem clique na maior parte do tempo. O controle passa a ser o diff, a
  revisão e o botão "Parar tudo".
- Se o modo automático não estiver disponível na conta, o programa usa o manual e avisa.
- O que o classificador do Claude bloquear aparece na tela como "bloqueado", com o motivo.
- O programa carrega as configurações que cada um já tem nos agentes: regras de "negar" e "perguntar"
  continuam valendo. As de "permitir" também, inclusive no modo manual.
- Arquivos de configuração (`.claude`, `.git`, `.vscode`): no Claude em automático, a escrita vai para
  o classificador e em geral **não** pergunta. No Gemini, pergunta. No Codex, `.git` e `.codex` são
  somente leitura no modo de escrita na pasta.

## Limites e descanso

| Agente | De onde vem |
|---|---|
| Claude | relatório do comando `/usage` (marcado como experimental) |
| Gemini | `agy usage --json` |
| Codex | `account/rateLimits/read` |

Não há limite diário: a janela curta é de **5 horas**.

- Limite de 5 horas esgotado: o boneco fica **descansando**, com o tempo até voltar.
- Limite semanal esgotado: o boneco fica **trancado na sala**, com a data de renovação.
- O programa não troca de agente sozinho; oferece escolher outro para o papel.

## Quantidade de agentes

- **Um** orquestrador.
- **Revisores:** um ou mais, em paralelo (só leem). Só é `APROVADO` se todos aprovarem.
- **Implementadores:** um ou mais. Na primeira entrega trabalham **em fila**, um por vez, porque dois
  agentes editando a mesma pasta se atrapalham. Em paralelo vem depois, cada um em uma cópia de
  trabalho do Git (worktree), com conflitos resolvidos à vista do usuário.
- Cada agente a mais gasta mais cota.

## Versão seguinte: Codex

Feita em 26/12/2026, ainda sem teste com uma conta de verdade. O desenho está em `2026-12-26-botbullpen-codex-design.md`.

O Codex entra logo depois da versão 1, como mais um agente disponível em qualquer papel.

- Integração: `codex app-server`, com aprovação de comandos e de alterações de arquivo.
- A OpenAI marca esse comando como **experimental**: o protocolo pode mudar sem aviso.
- Antes de começar, confirmar quem testa: é preciso uma conta que use o Codex.

A versão 1 já separa "papel" de "agente", para o Codex entrar sem refazer a sequência.

## Fora da versão 1

Vários projetos ao mesmo tempo, editor de escritório, som, instalador, atualização automática,
commit ou push pelo programa, terminal embutido e uso de chave de API.

## O que não pode acontecer

- Executar algo que pediu permissão sem um clique do usuário.
- Mostrar "aprovado" quando a revisão não aconteceu.
- Ficar bonito e esconder a informação: a animação nunca substitui o texto.
- Copiar arte, personagens ou marca de outro jogo.
- Depender de caminho ou conta da máquina do dono.

## Caminhos considerados

| Caminho | A favor | Contra | Decisão |
|---|---|---|---|
| Ler o estado pelo Herdr | Menos código | Depende do Herdr e deduz o estado pela tela | Recusado |
| Terminal próprio dentro do app | Mostra qualquer programa | Muito trabalho, interface de terminal | Recusado |
| Conversar por mensagens estruturadas | Sem terminal, permissões viram botões, já provado | Cada agente tem um protocolo | **Escolhido** |

### Tela

Escolha do usuário: **Bevy**, pelo escritório com cara de jogo, com `bevy_egui` para os painéis.
Foram considerados Tauri (melhor para texto e formulários, animação à mão). Slint, iced e egui
puro, citados nas regras de Rust, são voltados a telas de aplicativo e não a um cenário animado;
esses três não foram comparados a fundo. A decisão será registrada em um ADR.

## Como as peças se encaixam

```text
Interface (Bevy + bevy_egui): escritório, painéis, botões
        |  eventos (dos agentes para a tela) e comandos (da tela para os agentes)
Orquestração: a sequência e o estado da execução
        |
Agentes: um adaptador por protocolo
        |-- Claude: claude -p, stream-json, permissão por hook HTTP local
        |-- Gemini: agy acp, JSON-RPC, session/request_permission
        |-- Codex (depois): codex app-server, JSON-RPC
```

Cada adaptador traduz o seu protocolo para os mesmos eventos: começou, escreveu, usou ferramenta,
pediu permissão, terminou, falhou. A tela não sabe qual agente está por trás.

O núcleo (orquestração e adaptadores) fica em `src/lib.rs` e não depende da tela.

### A sequência

Quem garante a ordem é **o programa**, não a memória de um agente.

1. **Orquestrador** (só leitura): transforma o pedido em um plano de trabalho.
2. **Implementador**: executa o plano.
3. O programa monta o diff com o Git, incluindo arquivos novos e sem os arquivos de segredo.
4. **Revisor**: recebe o pedido e o diff, e termina com `APROVADO` ou `REPROVADO`.
5. O usuário vê o resultado. Se reprovado, decide se manda corrigir (nada volta sozinho).

Sem veredito, erro ou fim inesperado: o estado é **"revisão não aconteceu"**.
Se o mesmo agente implementar e revisar, o revisor usa uma conversa nova, e a tela avisa.

### O que é configurável

| Item | Tipo | Motivo |
|---|---|---|
| Agente e modelo de cada papel | Configurável na tela | Cada pessoa tem contas e cotas diferentes |
| Quantidade de implementadores e revisores | Configurável na tela | Depende da tarefa e da cota |
| Modo automático ou manual | Configurável na tela, automático por padrão | Escolha de quem usa |
| Conectores (servidores MCP) nos implementadores | Configurável na tela, desligado por padrão | Gastam muita cota e alcançam serviços externos |
| Texto das instruções de cada papel | Configurável na tela | O usuário vai ajustar |
| Caminho de cada programa | Detectado, com ajuste na tela | Muda de máquina para máquina |
| Sequência dos três papéis | Fixo | É a razão do programa |
| Negar por padrão e lista de arquivos de segredo | Fixo | Segurança |

## Segurança

- O programa abre os binários originais dos agentes, com o login feito pelo próprio usuário.
  Não lê, copia nem guarda senha ou token.
- Nunca usa opções que pulam permissões.
- O servidor do hook escuta só em `127.0.0.1`, com caminho aleatório. Erro ou tempo esgotado nega.
- `.botbullpen/` é criada com um `.gitignore` próprio, para o histórico não ir para o repositório.
- O programa avisa que o diff é enviado ao serviço do revisor.

## Compartilhar com o amigo

- Cada pessoa usa a própria instalação e o próprio login. Nenhuma conta é compartilhada.
- Versão 1: Windows. O núcleo evita código específico de sistema, para macOS e Linux depois.
- Entrega inicial: o código-fonte, compilado na máquina de cada um. Instalador e assinatura ficam
  para quando houver publicação.

O que as políticas dizem (lidas em 24/12/2026; não é parecer jurídico):

| Fornecedor | Situação |
|---|---|
| Google | Permite interface de terceiros sobre o `agy` sem modificá-lo |
| OpenAI | Permite app local ou de código aberto; uso comercial ou hospedado, não |
| Anthropic | Permite o usuário entrar no `claude` original com a assinatura; para quem desenvolve produto, pede chave de API. **Não é claro para um app compartilhado** |

Recomendação: manter o programa gratuito e sem intermediar login. Antes de distribuir além do amigo,
perguntar à Anthropic.

## Regras de Rust aplicadas

Seguem `~/.claude/rules/rust.md`: versão stable fixada em `rust-toolchain.toml`, edição 2024,
`unsafe` proibido, sem `unwrap` em produção, lints do Clippy, `Cargo.lock` versionado e textos da
tela separados das mensagens de erro (pt-BR na tela, inglês como padrão e reserva).

## Testes

- Leitura das mensagens de cada protocolo, com exemplos gravados do protótipo.
- A sequência com agentes falsos: ordem, veredito ausente, permissão negada, parar tudo, processo
  que morre.
- A tela é conferida à mão.

## Bibliotecas (precisam de aprovação)

| Biblioteca | Versão vista | Licença | Para quê |
|---|---|---|---|
| `bevy` | 0.20.1 | MIT ou Apache-2.0 | Escritório |
| `bevy_egui` | 0.43.2, compatível com Bevy 0.20 | MIT | Painéis e botões |
| `serde`, `serde_json` | a conferir | a conferir | Ler e escrever JSON |
| `thiserror` | a conferir | a conferir | Erros do núcleo |

O plano confere vulnerabilidades, manutenção, `unsafe`, scripts de compilação, MSRV e tamanho de cada
uma, e desliga o que não for usado. Sem runtime assíncrono: processos, threads e canais da
biblioteca padrão bastam para três agentes.

## Limites conhecidos

- O Claude executa comandos só de leitura sem perguntar.
- No Gemini, a proteção depende de ele pedir permissão; regras já gravadas no `agy` continuam valendo.
- O `CLAUDE.md` global do usuário é carregado nos agentes, e pode fazê-los delegar a subagentes.
- O Bevy está abaixo da versão 1.0: atualizar pode exigir ajustes.
- Cada execução gasta cota dos serviços usados.

## Fica a critério de quem implementa

Desenho dos bonecos e do escritório (arte original e simples no começo), disposição dos painéis,
organização interna dos módulos.

## Ordem de construção

1. Núcleo: adaptadores de Claude e Gemini e a sequência, testados sem tela.
2. Tela com painéis, botões, verificação inicial e "Parar tudo".
3. Escritório e bonecos, com descanso e sala trancada.
4. Codex.
5. Implementadores em paralelo.
