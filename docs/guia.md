# Guia de uso

Como instalar, abrir e usar o BotBullpen. O que ele é está no [README](../README.md); o que ele não garante, em
[Limites e segurança](limites.md).

- [Requisitos](#requisitos)
- [Instalar no Windows](#instalar-no-windows)
- [A janela](#a-janela)
- [O exemplo de console](#o-exemplo-de-console)
- [Modo automático e manual](#modo-automático-e-manual)
- [Onde fica o registro](#onde-fica-o-registro)
- [Dependências](#dependências)

## Requisitos

Na primeira vez, a janela oferece instalar o que faltar entre os quatro primeiros itens da lista. Só o login é com você.

- Claude Code (`claude`) 2.1.295 ou mais novo, instalado e com login feito. Uma versão mais antiga
  segue em frente quando o programa não responde a um pedido de permissão. O programa confere a versão
  em cada tarefa: com uma mais antiga, ou que não dê para ler, a tarefa termina com erro. O Claude só
  informa a versão depois de receber o pedido, então o texto do pedido já foi enviado a ele.
- Antigravity CLI (`agy`), instalado e com login feito (testado na 1.6.4).
- Codex CLI (`codex`) 0.180.0 ou mais novo, só se você quiser usá-lo em algum papel. **Ainda não testado com uma conta de
  verdade.** Precisa ser o `codex.exe` do instalador oficial; o do `npm` não é achado. Versões de teste (alpha e beta) são
  recusadas. A janela também instala e abre o login dele. Quem tem conta pode testar com
  [este roteiro](testes/codex-roteiro.md).
- Git. A pasta do projeto precisa estar em um repositório Git.
- Rust. A versão certa vem do `rust-toolchain.toml`.
- Windows 10 ou 11, de 64 bits. Só foi testado no 11. Nos outros sistemas nada foi testado.
- Para a janela, uma tela com pelo menos 1024x640 (já descontada a escala do Windows) e placa de vídeo com
  Vulkan ou DirectX 12. Com os dois, o Bevy usa o Vulkan. Só foi testada em um computador, com uma placa NVIDIA e uma
  Intel.
- Para compilar a janela, tempo e espaço em disco. Do zero, em um computador com 28 threads, a compilação final levou 7
  minutos e ocupou 1,5 GB; a de desenvolvimento, menos de 2 minutos e 6 GB.

Cada execução gasta cota das suas contas. O pedido, o plano e as mudanças nos arquivos são enviados
aos serviços dos agentes.

## Instalar no Windows

**Ainda não há um instalador para baixar.** Por enquanto, quem tem o Rust pode [gerar o arquivo](#gerar-o-instalador) e passá-lo a
quem não tem.

Quem só quer usar o programa não precisa do Rust: basta o arquivo `BotBullpen-Setup-<versão>.exe`. Também não precisa instalar o
Visual C++ nem o .NET. Os outros requisitos acima continuam valendo.

1. Abra o arquivo. O programa não tem assinatura digital, porque um certificado custa dinheiro. Por isso o Windows pode mostrar
   uma tela azul, "O Windows protegeu o computador". Só continue se o arquivo veio de quem você conhece: clique em **Mais informações**
   e depois em **Executar assim mesmo**. A cada versão nova o aviso pode voltar.
2. Avance até o fim. Ele instala só para você, sem senha de administrador, e cria o atalho no menu Iniciar. O da área de
   trabalho é opcional.

Em um computador da empresa, ou com o Controle Inteligente de Aplicativos do Windows 11 ligado, o Windows pode bloquear sem dar a
opção de continuar.

- **Atualizar:** abra o instalador da versão nova, por cima. Com o BotBullpen aberto, ele pede para você fechar, e nunca fecha
  sozinho.
- **Desinstalar:** em "Aplicativos instalados", do Windows. Ele pergunta se apaga também as suas configurações. O normal é não.

### Gerar o instalador

Precisa do [Inno Setup](https://jrsoftware.org/isdl.php) 6.7 ou mais novo, só para isso. No PowerShell, na pasta do BotBullpen:

```powershell
pwsh installer/build.ps1
```

O arquivo fica em `target/installer`. A versão é a do `desktop/Cargo.toml`. Se a variável `RUSTFLAGS` existir, o script para e
explica: ela mudaria o programa. O porquê de cada escolha está em
[adr/0004-instalador.md](adr/0004-instalador.md).

## A janela

Para abrir sem instalar, na pasta do BotBullpen, no PowerShell:

```powershell
cargo run --release -p botbullpen-desktop
```

Não feche esse terminal: a janela fecha junto, sem esperar os agentes. O programa instalado não tem terminal.

Para experimentar sem gastar cota, com agentes de mentira em uma pasta temporária:

```powershell
cargo run --release -p botbullpen-desktop --example demo
```

Ela abre maximizada. A tela cheia é uma opção das configurações, desligada no começo.

Para ver a introdução sem instalar nada, acrescente `-- --introduction` no fim.

No escritório, cada agente é uma pessoa na própria mesa. Quem tem trabalho vem da rua e vai para a própria sala; quem só espera às
vezes toma um café; quem terminou e não espera mais nada se despede e vai embora.

O que ela mostra e faz:

- **Introdução:** no primeiro uso, mostra o que falta e instala com um clique em "Instalar tudo", com o instalador oficial de
  cada programa. Um Claude antigo tem o botão "Atualizar". "Entrar" abre o login do próprio programa: o BotBullpen nunca pede nem vê uma senha. Para voltar a ela, use
  "Preparar os programas" nas configurações.
- **Projeto:** você escolhe a pasta na barra de cima, e os últimos 8 ficam no menu. A pasta precisa estar em um
  repositório Git.
- **Conferência:** se o Claude, o Gemini, o Codex e o Git estão instalados, com versão que serve e com login. Com problema certo,
  "Começar" não funciona e a tela diz o que fazer. O problema de um agente que ninguém da equipe usa não impede nada. O que não deu para conferir é só um aviso.
- **Equipe:** o orquestrador, os implementadores e os revisores. Clique em uma pessoa para ver as mensagens dela e mudar
  o agente, o modelo e as instruções. Clique nela de novo, ou no escritório vazio, para fechar o painel. A placa
  "Sala livre" acrescenta alguém.
- **Aparência:** corpo, pele, cabelo, barba, óculos, roupa, acessório e cor da cadeira de cada pessoa. Abra em "Aparência das
  pessoas", nas configurações, ou em "Mudar a aparência", nos ajustes da pessoa. O desenho muda na hora, e o escritório, quando você
  clica em "Salvar". "Sortear" escolhe tudo, e "Usar o padrão" volta ao começo. Dá para mudar durante uma execução: é só o desenho.
  O que não combina fica apagado, com o motivo embaixo: uma cor que some na cadeira, chapéu com coque ou lenço, ou brincos com um
  cabelo que cobre as orelhas. O que você escolheu e ainda não salvou fica guardado, para cada pessoa, até "Salvar", "Cancelar" ou
  fechar o programa.
- **Rua:** é cenário. Os agentes chegam e vão embora por ela; os outros que passam não são agentes. Com "menos movimento",
  ninguém passa.
- **Pedido:** escreva embaixo e clique em "Começar". No primeiro uso de cada projeto, a janela pergunta antes de enviar.
- **Balões:** mostram o que cada agente está fazendo e o começo do que ele disse. O texto inteiro fica no painel da pessoa:
  de um comando, o balão mostra só o programa, porque o resto pode ter uma senha. Da fala, o que não é palavra comum (código,
  pastas, chaves, o seu nome de usuário) vira "…". Os desenhos são enfeite, menos o `!`, o `x` e o sono, que são avisos. As
  configurações escondem os balões, menos os avisos.
- **Pedido de permissão:** a pessoa levanta a mão. Leia o texto até o fim: só então "Permitir" funciona, e só com o mouse.
  "Negar" funciona sem ler tudo, e também com o teclado. Só não vale no meio segundo depois de outra resposta: assim, um
  clique duplo não nega o pedido seguinte. Fechar o painel não responde: o pedido continua esperando, e um clique na pessoa
  o traz de volta.
- **Parar tudo:** para os agentes e mostra o resultado.
- **Resultado:** aprovado, reprovado ou sem revisão, com o que nenhum revisor viu, o que mudou no Git, o diff, o plano, as
  revisões e o resumo do implementador.
- **Configurações** (a engrenagem): tema, estilo do escritório (Startup, Corporativo ou Gamer), menos movimento (para o
  escritório e também os painéis, menus e avisos), parar as animações quando você estiver em outro programa, balões, tela
  cheia, o caminho do `claude`, do `agy` e do `codex`, e os conectores.

O teclado faz tudo, menos permitir: Tab, Shift+Tab, Enter e Espaço. Esc fecha o painel ao lado. Ctrl e `+`,
`-` ou `0` mudam o zoom. Em um monitor grande, as letras já começam maiores.

### Corrigir um trabalho reprovado

No resultado, clique em "Mandar corrigir". A crítica dos revisores aparece embaixo, e você pode mudá-la. Clique em
"Começar": o implementador corrige, e os revisores veem tudo o que mudou desde o primeiro pedido, também o que você editou
no meio.

Faça isso antes de fechar o programa, trocar de projeto ou começar outro pedido. Depois, o trabalho reprovado continua nos
arquivos, mas não dá mais para corrigi-lo por ali, e ele fica fora da próxima revisão.

### Onde ficam as configurações e as falhas

Em `%APPDATA%\BotBullpen`:

- `settings.json`: as suas escolhas. Uma versão mais antiga do programa não abre o arquivo desta: ela avisa, usa o padrão e
  não o muda. Nunca tem pedido, texto de agente nem senha. Um arquivo estragado é guardado como
  `settings.broken.json`, e a janela avisa quando abre.
- `botbullpen.log`: quando o programa abriu e onde ele falhou, sem o texto da falha. Se a janela fechar por causa de uma falha,
  uma mensagem do Windows diz isso e onde está este arquivo. Se o programa não abrir porque nenhuma placa de vídeo serve, a
  mensagem diz isso e como atualizar o driver.

O que ela não faz e o que não foi testado está em [Limites da janela](limites.md#limites-da-janela). O roteiro para conferir a
janela à mão, com o que já foi testado, está em [testes/interface-roteiro.md](testes/interface-roteiro.md).

## O exemplo de console

Precisa de um terminal com pelo menos 80 colunas.

```text
cargo run --example run_in_console -- <pasta do projeto> "<pedido>" [--manual]
```

- O programa mostra o que cada agente escreve e usa. O texto que veio do agente fica em linhas
  começadas por `    | `, cortadas pelo programa para caber em 80 colunas. Em uma janela mais
  estreita, a quebra de linha do terminal cria linhas sem a marca, que podem imitar o programa.
- Os sinais `¬` e `¶` são sempre do programa. No fim de uma linha, `¬` diz que ela foi cortada ali e
  continua na linha de baixo, e `¶` que ela termina em espaço. `¬120 espaços¬` é uma contagem de
  espaços. Escritos por um agente, os dois aparecem como código.
- No texto de um agente, só aparecem como são as letras sem acento, números e sinais comuns, as letras
  acentuadas do português e de outras línguas da Europa ocidental e alguns sinais de pontuação. O
  resto (travessões, aspas curvas, `×` e `÷`, emoji, outros alfabetos, caracteres invisíveis) aparece
  como código, por exemplo `\u{fe0f}`. Ainda há caracteres parecidos entre si (`l` e `1`): leia com
  atenção.
- Quando aparecer `Permitir?`, confira o papel, a ferramenta e os detalhes. Cada pergunta tem um número,
  e a resposta precisa dele: `s 3` permite a pergunta 3 e `n 3` nega. Assim, uma resposta digitada duas
  vezes não decide a pergunta seguinte. Qualquer outra linha não decide nada, e o programa pergunta de
  novo.
- Negar pode encerrar o trabalho do agente no meio. O Gemini costuma parar no primeiro "não", e a
  execução termina com erro.
- Se os detalhes trouxerem `cwd`, a ferramenta vai agir naquela pasta, e não na raiz do projeto.
- Um pedido com mais de 8.000 caracteres, contados depois dessa conversão, é negado sem perguntar: não dá para conferi-lo no console.
  Por isso, com `--manual`, escrever um arquivo com mais de 8.000 caracteres nunca pode ser aprovado
  neste exemplo. Quando o pedido passa de 15 linhas, o programa avisa: role para cima e leia tudo.
- Se a saída do programa não for um terminal (redirecionada para um arquivo, por exemplo), todo pedido
  é negado sem perguntar.
- Para parar, digite `parar` e Enter. O programa espera os agentes terminarem e mostra o resultado.
- "Aprovado" vale só para o diff. Embaixo do resultado, o programa lista pelo nome o que mudou sem o
  revisor ver o conteúdo e o que mudou no Git durante a execução. Confira essa lista.
- O código de saída é 0 só quando o resultado é "aprovado" ou quando não houve diff, mesmo que essa lista
  não esteja vazia.

### No console, use `parar`, não Ctrl+C

Ctrl+C fecha o programa na hora: não há resultado e o `verdict.txt` não é gravado. No Windows, os
agentes e o que eles iniciaram terminam junto, mesmo quando o programa é encerrado à força (medido com
um agente falso). A exceção é um processo preso no próprio Windows: o programa o espera por 5 segundos e
segue. Nos outros sistemas, eles podem continuar rodando.

Uma conversa do `agy` interrompida assim fica marcada como interrompida, e o `agy server` a executa de
novo quando inicia.

## Modo automático e manual

- **Automático** (padrão): o implementador usa o modo automático do próprio agente, que age sozinho na
  maior parte do tempo e bloqueia ou pergunta o que é arriscado. Nunca pula todas as verificações.
- **Manual** (`--manual` no console): o implementador pergunta antes de agir. O que as suas configurações do
  agente já liberam continua sem pergunta.

O orquestrador e o revisor são sempre só leitura. O modo vale só para o implementador. Servidores MCP
(conectores) ficam desligados no Claude e no Codex. Na janela, você pode ligá-los para os implementadores: eles gastam mais cota e
chegam a serviços externos. No modo automático, o próprio agente pode aprovar o uso de um conector, sem o seu clique. No modo
manual, o Claude pede o clique; no Codex, o pedido de um conector é negado, e só funciona o que ele faz sem pedir. Com os
conectores ligados, os plugins instalados no seu Codex também podem ser usados, e um deles pode usar o computador e o navegador.
O Gemini sempre carrega os conectores da sua conta.

## Onde fica o registro

Em `.botbullpen/runs/<número>/`, dentro do projeto: `request.txt`, `plan.md`, `changes.diff`,
`review-1.md` (um por revisor) e `verdict.txt`. Uma correção também tem `correction.txt`. A pasta se esconde do Git sozinha. O programa mostra o caminho. Os agentes
podem escrever ali, então tudo é gravado de novo no fim. As respostas dos revisores só aparecem ali no fim
da execução, para um revisor não ler a de outro.

Só uma execução por vez trabalha em cada pasta de projeto.

Um diff com mais de 400 KB não vai para nenhum revisor, e o resultado é "Não foi revisado". Ele
fica em `changes.diff`: confira esse arquivo ou divida o pedido em partes. Pedido, plano e listas também
contam: nenhum agente recebe mais de 500 KB.

## Dependências

As licenças de tudo o que vai dentro do programa instalado estão na pasta `licencas`, ao lado dele. Na janela, elas abrem em
Configurações, "Abrir a pasta das licenças".

O motivo de cada uma, o que ela traz junto e as alternativas estão em
[adr/0002-dependencias.md](adr/0002-dependencias.md). As da janela, no pacote `desktop/`
(Bevy, `bevy_egui`, `rfd`, `jiff` e `winit`), estão em
[adr/0003-dependencias-da-interface.md](adr/0003-dependencias-da-interface.md), e a `windows`, em
[adr/0005-ler-a-janela-da-frente.md](adr/0005-ler-a-janela-da-frente.md). As do núcleo são:

- `serde`, `serde_json`: o JSON dos protocolos dos agentes.
- `thiserror`: a declaração dos erros.
- `getrandom`: os códigos aleatórios secretos.
- `process-wrap`: encerra o agente e o Git com tudo o que eles iniciaram, também quando o BotBullpen é fechado à
  força (no Windows).
