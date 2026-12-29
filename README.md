# BotBullpen

Um programa de desktop, em Rust, que põe agentes de IA para trabalhar no seu projeto e mostra cada um como uma pessoa em um
escritório de pixel art.

![O escritório durante uma execução: o orquestrador passa o plano, os implementadores trabalham e os revisores começam a ler](docs/imagens/escritorio.gif)

Rust, Bevy e egui. Código escrito por agentes de IA, sob a direção de Luis Goés.

> **In English:** BotBullpen is a Windows desktop app written in Rust (Bevy + egui). It runs AI coding agents in a fixed order:
> one plans, one edits the project, another reviews the diff. Each agent is a person in a living pixel art office, drawn entirely
> by code. You read what each one did, answer permission requests with the mouse, and check the diff and the review yourself.
> It is in development. The interface and most of the docs are in Brazilian Portuguese.

## O que faz

- Você escolhe a pasta de um projeto Git e escreve um pedido. Um **orquestrador** planeja, um **implementador** altera os arquivos
  e um **revisor** julga o diff.
- Por padrão, o Claude Code planeja e implementa, e o Gemini revisa. Você troca o agente de cada papel e pode ter vários
  implementadores e revisores. O Codex é opcional.
- No modo automático, que é o padrão, o implementador faz a maior parte sozinho, com o modo automático do próprio agente. Só o que
  ele pergunta chega a você: a pessoa dele levanta a mão, e o pedido espera a sua resposta. No modo manual, ele pergunta antes de
  mudar algo, salvo o que as suas configurações do agente já liberam.
- No fim, a janela mostra o veredito, o diff, o plano, as revisões e o que nenhum revisor viu. Um trabalho reprovado pode voltar
  para correção.

Um pedido de permissão. "Permitir" só acende depois que o texto foi visto até o fim:

![Uma pessoa com a mão levantada e, ao lado, o cartão do pedido de permissão dela](docs/imagens/permissao.png)

O resultado, com o diff:

![O painel do resultado: aprovado, com o que mudou e o diff](docs/imagens/resultado.png)

O céu segue a hora do computador, e o escritório tem três estilos. Este é o gamer, à noite:

![O escritório no estilo gamer, à noite, com luzes de neon](docs/imagens/noite-gamer.png)

As imagens são da demonstração, com agentes de mentira.

## O que há de interessante no código

- **A arte é código.** Pessoas, móveis, rua e céu são desenhados em Rust, como imagens em memória, sem arquivo de imagem
  ([`pixel_art`](desktop/src/pixel_art)). O ícone também sai de lá
  ([`program_icon.rs`](desktop/src/pixel_art/program_icon.rs)).
- **O núcleo não conhece a janela.** São dois pacotes: o núcleo ([`src`](src)) não depende do Bevy nem do egui, e os testes dele
  rodam sem compilá-los ([ADR 0003](docs/adr/0003-dependencias-da-interface.md)).
- **Permitir exige ler e clicar.** O botão só funciona depois que o fim do texto apareceu na tela, e só com o mouse. O teclado pode
  negar, nunca permitir. Na dúvida, nada é permitido, e um pedido que sai da fila sem resposta é negado
  ([`permission_queue.rs`](desktop/src/permission_queue.rs),
  [`mouse_clicks_on_allow.rs`](desktop/src/screen/mouse_clicks_on_allow.rs)).
- **Texto de fora tem um tipo próprio.** O que vem de um agente, do Git ou de um nome de arquivo só chega à tela como `CleanText`,
  que mostra como código os caracteres invisíveis ou enganosos. Ele não tem `Debug`, para não ir parar em um registro
  ([`clean_text.rs`](desktop/src/clean_text.rs)).
- **Nenhum agente fica para trás no Windows.** Cada um roda em um Job Object: se o programa for encerrado à força, o agente e o
  que ele abriu terminam junto ([`process_tree.rs`](src/process_tree.rs), [ADR 0002](docs/adr/0002-dependencias.md)). Um teste
  encerra o programa à força e confere.
- **Testes sem gastar cota.** Um programa pequeno faz o papel do Claude, do Gemini e do Codex nos testes de integração
  ([`fake_agent.rs`](src/bin/fake_agent.rs)).
- **Memória e processador medidos.** Desligar os recursos da placa de vídeo que a janela não usa ajudou a baixar a RAM de 266 para
  193 MB. Medido em 26/12/2026, na demonstração parada, em 1280x800. As tabelas estão em
  [`screen/CLAUDE.md`](desktop/src/screen/CLAUDE.md#quadros).

## Experimentar sem conta nenhuma

Precisa do Windows, do Git, do [Rust](https://rustup.rs) e de uma placa de vídeo com Vulkan ou DirectX 12. No Windows, o Rust
precisa das ferramentas de C++ do Visual Studio, e o instalador dele oferece instalá-las. Na pasta do projeto, no PowerShell:

```powershell
cargo run --release -p botbullpen-desktop --example demo
```

A demonstração usa agentes de mentira em uma pasta temporária: não gasta cota e não toca nas suas configurações. A primeira
compilação demora: do zero, levou 7 minutos em um computador com 28 threads.

## Usar de verdade

```powershell
cargo run --release -p botbullpen-desktop
```

Aqui você precisa do Claude Code e do Antigravity CLI (o Gemini), cada um com o seu login. No primeiro uso, a janela mostra o que
falta e oferece instalar. Cada execução gasta cota das suas contas e envia partes do projeto aos serviços dos agentes. Antes de
usar em um projeto que importa, leia os [limites](docs/limites.md).

## Situação

Em desenvolvimento. O que já se sabe e o que falta:

- **Windows 11:** o único sistema testado, e em um computador só.
- **Núcleo:** tem testes automáticos com agentes de mentira. Pelo exemplo de console, também já rodou com o Claude e o Gemini de
  verdade.
- **Janela:** o roteiro tem 76 passos com a demonstração, e 57 estão anotados como "Passou". Quem os fez foi o Claude, com o mouse
  simulado, e a janela mudou depois de boa parte deles. Os outros 19 não foram feitos ou não têm resultado anotado. Os 17 passos
  com contas de verdade **ainda não foram feitos** ([roteiro e resultados](docs/testes/interface-roteiro.md#resultados)).
- **Codex:** nunca foi testado com uma conta de verdade ([roteiro](docs/testes/codex-roteiro.md)).
- **Instalador:** o script existe, mas o roteiro dele não foi feito, e ainda não há nada para baixar.

## Como foi feito

O código foi escrito por agentes de IA (Claude Code), sob a direção de Luis Goés, que definiu o produto, escolheu entre as opções
apresentadas e decidiu o que entra. Os desenhos, os planos e os registros das decisões estão em [`docs/`](docs), e as regras que os
agentes seguem, nos arquivos `CLAUDE.md` de cada pasta.

## Documentação

- [Guia de uso](docs/guia.md): requisitos, instalação, a janela, o console e onde ficam os registros.
- [Limites e segurança](docs/limites.md): o que o revisor não vê e o que o programa não garante.
- [Decisões técnicas](docs/adr): o porquê de cada biblioteca e do instalador.
- [Desenhos](docs/superpowers/specs) e [planos](docs/superpowers/plans): o que foi pensado antes de cada parte.

## Licença

[MIT](LICENSE), com exceção das duas fontes da tela, que são de terceiros e têm a licença
[SIL OFL 1.1](https://openfontlicense.org): Jersey 10 ([texto](desktop/fonts/jersey-10/OFL.txt)) e Atkinson Hyperlegible Next
([texto](desktop/fonts/atkinson-hyperlegible-next/OFL.txt)). As bibliotecas também têm as próprias licenças. Nenhuma imagem é de
terceiros.

Este é um projeto independente, sem ligação com a Anthropic, o Google ou a OpenAI. Claude, Gemini, Codex e os outros nomes
pertencem aos seus donos. Cada pessoa usa os próprios programas e contas, e o BotBullpen nunca pede uma senha.
