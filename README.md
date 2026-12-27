# BotBullpen

Programa para orquestrar agentes de IA: um **orquestrador** planeja, um **implementador** altera o
projeto e um **revisor** julga o diff. Por padrão, o Claude Code orquestra e implementa e o Gemini
revisa.

O programa é uma janela com um escritório em pixel art: cada agente é uma pessoa na própria mesa, e você
acompanha e confere tudo com o mouse. Quem tem trabalho vem da rua e vai para a própria sala; quem só espera às vezes
toma um café; quem terminou se despede e vai embora. Há também um exemplo de console, usado para testar o núcleo.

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
  [este roteiro](docs/testes/codex-roteiro.md).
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
[docs/adr/0004-instalador.md](docs/adr/0004-instalador.md).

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
- **Configurações** (a engrenagem): tema, estilo do escritório (Startup, Corporativo ou Gamer), menos movimento, parar as
  animações quando você estiver em outro programa, balões, tela cheia, o caminho do `claude`, do `agy` e do `codex`, e os
  conectores.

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

- `settings.json`: as suas escolhas. Uma versão do programa sem o Codex não abre o arquivo desta: ela avisa, usa o padrão e
  não o muda. Nunca tem pedido, texto de agente nem senha. Um arquivo estragado é guardado como
  `settings.broken.json`, e a janela avisa quando abre.
- `botbullpen.log`: quando o programa abriu e onde ele falhou, sem o texto da falha. Se a janela fechar por causa de uma falha,
  uma mensagem do Windows diz isso e onde está este arquivo. Se o programa não abrir porque nenhuma placa de vídeo serve, a
  mensagem diz isso e como atualizar o driver.

### Limites da janela

- Linux e macOS não foram testados. No macOS, a escolha da pasta não deve funcionar: a biblioteca (`rfd`) só abre essa
  janela na thread principal, e o programa a abre em outra.
- A introdução só instala no Windows. Nos outros sistemas ela mostra os endereços oficiais.
- Cancelar uma instalação encerra tudo o que ela abriu, menos o que o Windows abriu como administrador.
- Com duas janelas do programa abertas, valem as configurações da que gravou por último.
- Um projeto cujo caminho tem caracteres inválidos em Unicode só vale até fechar o programa.
- O aviso de que um trabalho reprovado ficou fora da revisão se perde quando o programa fecha.
- "Permitir" fica apagado enquanto a janela está sem o foco. Mas ela não percebe quando está com o foco e coberta por outra.
- Ela não chama a atenção na barra de tarefas quando um agente pede permissão: olhe a janela de vez em quando.
- Não foram testados: leitor de tela de verdade, tela de toque, um segundo monitor e a escala do Windows em 150 %.

O roteiro para conferir a janela à mão, com o que já foi testado, está em
[docs/testes/interface-roteiro.md](docs/testes/interface-roteiro.md).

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

## Limites conhecidos

**O que muda e o revisor não vê por inteiro.** O programa lista estes itens pelo nome, no pedido do revisor
e no resultado:

- arquivos binários e os com mais de 16 MB;
- mudanças de fim de linha (de Windows ou de Unix): o diff mostra só o que mudou no texto. Um arquivo que
  já existia e mistura os dois tipos é listado sempre que muda. Um arquivo de texto novo com os dois tipos
  entra inteiro no diff, sem aviso;
- arquivos de segredo (`.env`, `.env.*`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa*`, `id_ed25519*`,
  `*credentials*.json`). A lista vale para nomes de arquivo: o conteúdo de uma pasta `.env/` entra no diff;
- arquivos e pastas ignorados pelo Git que surgiram, sumiram ou mudaram. De uma pasta que já era ignorada,
  o que muda dentro dela **não** é percebido, a não ser que ela deixe de ser ignorada: aí ela é sempre
  listada, só com o nome;
- submódulos e repositórios aninhados com outro commit, ou que surgiram ou sumiram. Os arquivos deles entram
  no diff como os outros;
- atalhos para outra pasta (junções do Windows) e links que levam para fora do repositório ou a lugar nenhum. O
  programa não os segue e os lista em toda execução. A exceção é um link que o Git ignora: só é
  listado quando surge, some, muda de destino ou deixa de ser ignorado.

O diff mostra o que está no disco, não o que o Git guardaria: filtros, Git LFS e `.gitattributes` não mudam
nada nele.

**O que mudou no Git** também vai no pedido do revisor e no resultado, mesmo quando a revisão não aconteceu:
commit, branch, tag, o que foi preparado com `git add` ou deixou de estar, e as configurações, os hooks e os arquivos de
`.git/info`. Nada disso invalida a revisão, então confira antes do próximo `git commit` ou `git push`: uma
configuração pode rodar um comando ou trocar o destino do envio. O conteúdo de um commit que já não está no
disco não foi revisado.

**A revisão não vale** (o resultado é "Não foi revisado") se, durante a execução:

- um arquivo de texto virar binário;
- o que está preparado para o próximo commit (`git add`) for diferente do que foi revisado. Conta como
  diferente o que um filtro seu ou o `working-tree-encoding` transformar; o Git LFS e o fim de linha, não;
- um arquivo ou uma pasta não puder ser lido, ou tiver um nome que não é Unicode válido. O programa diz qual.

**O que ninguém percebe:**

- o que o agente fizer fora do repositório do projeto, ou em outras partes de `.git`;
- uma mudança em um arquivo ignorado ou de segredo que mantenha o tamanho e a data;
- um conteúdo escondido em um fluxo alternativo do NTFS (`arquivo.txt:outro`);
- um processo que sobreviva ao agente e mexa nas cópias temporárias enquanto o Git as compara: ele pode
  esconder uma mudança do diff. No Windows, teria de escapar do grupo que termina com o agente; nos outros
  sistemas, basta se soltar (`cmd &`).

**Arquivos de segredo:**

- Os nomes da lista acima ficam fora do diff, e todos os agentes recebem a instrução de não abrir nem
  mostrar esses arquivos. Uma instrução não é garantia.
- O Claude, em qualquer papel, também recebe regras que negam a leitura deles pelas ferramentas de
  leitura, em qualquer pasta. Nas ferramentas de busca, a documentação só promete o melhor esforço.
- Com essas ferramentas, o Claude não abre arquivos fora da pasta do projeto, **menos os que ele mesmo usa em
  `~/.claude`**: skills, plugins, regras, agentes, comandos e o `CLAUDE.md`, pela
  [documentação](https://code.claude.com/docs/en/settings-reference#permissions-blockreadsoutsideworkingdirectories).
  Com o Claude real, um arquivo fora do projeto foi negado e um de `~/.claude/rules` foi aberto. Não guarde
  segredos nesses arquivos. O do login do Claude (`.credentials.json`) está na lista de segredos.
- **Um comando de terminal do implementador ainda pode ler qualquer arquivo**, dentro ou fora do projeto.
  No modo automático isso pode acontecer sem pergunta (medido: um `cat` fora da pasta rodou).
- O `agy` não tem nenhuma dessas regras.
- Um segredo com outro nome, copiado para outro arquivo ou renomeado, entra no diff, no registro e no
  pedido do revisor.

**O que não é carregado no Claude:** as configurações do projeto (`.claude/settings.json` e
`.claude/settings.local.json`), o `.mcp.json` e os servidores MCP locais. Elas poderiam rodar comandos sem um clique, mesmo em
uma pasta que você nunca marcou como confiável. Por isso, também não valem os hooks do projeto nem as
regras `allow`, `ask` e **`deny`** dele: se você depende de uma regra `deny`, coloque-a nas suas
configurações pessoais. Pela documentação, também ficam de fora as skills, os comandos e os subagentes
do projeto, o `CLAUDE.local.md`, o `CLAUDE.md` e os `.claude/rules/*.md`. O programa pede a cada agente
que leia estes dois últimos, pelo nome. Quem planeja e implementa deve segui-los como convenção, nunca como
permissão; o revisor deve usá-los só como critério. São instruções, não garantia.

**Publicar:** no Claude, `git push` e `gh` pedem o seu clique também no modo automático. A regra olha o
começo do comando: `git -C . push`, ou um script que publica, não é reconhecido, e aí decide a verificação
do modo automático. O `agy` não tem essa regra.

**Projetos que o Gemini recusa:** o `agy` roda sem perguntar os comandos (hooks) que estiverem nas pastas
`.agents`, `.agent`, `_agents` e `_agent` do projeto, até em tarefa só de leitura. Por isso o programa não
o inicia quando uma delas, na pasta do projeto ou em uma acima até o repositório mais externo, tem algo além
de regras, skills, workflows em `.md` e arquivos comuns como `README.md`. Nem quando existe um
`.gemini/config.json`. Isso é conferido antes do primeiro agente, se algum papel usa o Gemini, e de novo a
cada início do `agy`. A mensagem diz qual é o arquivo, que pode ser inofensivo: tire-o dessas pastas, ou use
o Claude no papel do Gemini.

**O Codex, ainda não testado com uma conta de verdade:**

- No Windows, ele só roda com a proteção (sandbox) dele pronta. No Windows 11 atualizado, o programa liga a do próprio sistema
  só para a tarefa. Nos outros, configure-a no Codex pela
  [página oficial](https://learn.chatgpt.com/docs/windows/windows-sandbox).
- Só leitura quer dizer que ele não escreve. Ele ainda pode **ler o disco inteiro**, também arquivos de segredo, e o que lê vai
  para a OpenAI.
- Ele não orquestra nem revisa se você tem regras próprias em `.codex\rules`: uma regra que libera um comando valeria também
  na tarefa só de leitura.
- **Os hooks do seu próprio Codex continuam valendo para quem implementa.** Um deles, como o `PermissionRequest`, pode responder
  antes do BotBullpen e permitir um pedido **sem o seu clique**. Quem orquestra e revisa roda sem eles e sem o programa do
  `notify`, porque os dois rodam fora da proteção.
- **Um comando que você permite pode rodar fora da proteção do Codex**: pode mexer em qualquer pasta sua e usar a internet. O
  próprio pedido avisa. Permita só o que você entende.
- Antes de cada tarefa, ele precisa confirmar que as opções que o BotBullpen desliga estão mesmo desligadas. Se uma versão nova
  mudar o nome de uma delas, nada roda, e a mensagem diz qual foi.
- Ele não pode chamar outros agentes, porque eles trabalhariam sem aparecer no escritório. Se chamar um, a tarefa para com um
  erro.
- Um projeto com uma pasta `.codex` ou `.agents\plugins`, a não ser com arquivos comuns como `README.md`, é recusado.
- No modo manual, ele pergunta antes de cada mudança e de cada comando que escreve ou usa a rede. Pedido de rede é sempre
  negado, porque a resposta valeria para mais de um.

**Onde os programas são procurados:** `claude`, `agy`, `codex` e `git`, no `PATH` e na pasta em que o instalador oficial de
cada um os põe, nunca dentro do repositório do projeto nem por um atalho que passe por ele. Vale o
repositório mais externo: se a sua pasta pessoal inteira for um repositório Git, os programas instalados nela
não são achados. Na janela, você pode informar o caminho do `claude`, do `agy` e do `codex` nas configurações, fora da pasta do
projeto. O do `git`, não. O exemplo de console não tem essa opção.

**Variáveis de ambiente:** os agentes não recebem as que começam com `CLAUDE`, `ANTHROPIC`, `CODEX`, `AI_AGENT` e
`HERDR`, inclusive `ANTHROPIC_API_KEY`: use o login do próprio programa. As exceções são `CLAUDE_CONFIG_DIR`,
`CLAUDE_CODE_GIT_BASH_PATH`, `CODEX_HOME`, `CODEX_SQLITE_HOME` e `CODEX_CA_CERTIFICATE`.

**Outros:**

- No Windows, tudo o que um agente iniciou termina com ele. Nos outros sistemas, um comando que se solta
  sozinho (`cmd &`), ou o que o agente deixou aberto, pode continuar rodando, mudar o projeto depois do
  "aprovado" e sobreviver ao `parar` e ao "Parar tudo".
- Cada execução lê todos os arquivos três vezes e guarda uma cópia de cada vez na pasta temporária do
  sistema, menos dos que passam de 16 MB. As cópias são apagadas no fim; se o programa for encerrado à força,
  na próxima execução. Medido em um computador, sem contar os agentes, com 20 mil arquivos pequenos: de 5 a
  8 segundos no total com ele livre, e de 12 a 16 com ele em uso. Na primeira leitura, por causa do antivírus,
  de 24 a 39. Muitos arquivos binários de até 16 MB pesam mais: com 100 deles, de 12 MB, foram de 65
  a 80 segundos.
- **O "só leitura" não é garantido no `agy`.** A proteção é o programa negar o que o `agy` pergunta, e
  uma regra `allow` ou `toolPermission: "always-proceed"` nas suas configurações libera sem pergunta.
  Se os arquivos mudarem durante a revisão, ela não vale.
- O `agy` sempre carrega os servidores MCP que você configurou nele. Para bloquear, use a regra
  `mcp(*)` em `permissions.deny`.
- No `agy`, editar a pasta temporária do sistema não gera pergunta: não use essa pasta como projeto.
- O Claude executa comandos só de leitura sem perguntar, e as suas configurações e o seu `CLAUDE.md`
  global são carregados.
- Se o agente desistir de um pedido, a pergunta pode continuar na tela, e a resposta não faz nada. No
  Claude, você tem cerca de 10 minutos para responder.
- O que você editar no projeto durante a execução é visto como feito pelos agentes; durante a revisão,
  invalida a revisão.
- Se o implementador falhar ou você parar antes da revisão, o que já foi feito fica no projeto. Quando ele
  falha, o diff do que foi feito fica em `changes.diff`, se der para fazê-lo; quando você para com ele ainda
  trabalhando, não há esse arquivo.
- Depois de cada resposta, ou de um erro informado pelo agente (cota esgotada, por exemplo), o programa
  consulta os limites de uso da conta: são 3 a 5 segundos a mais por agente, no máximo 10. Sem resposta, o limite não aparece.
- Com proxy (`HTTP_PROXY` ou `HTTPS_PROXY`), defina também `NO_PROXY=127.0.0.1`: os pedidos de
  permissão do Claude vão para um servidor local. Sem isso, não foi conferido se eles chegam (se não
  chegarem, o Claude nega).

## Dependências

As licenças de tudo o que vai dentro do programa instalado estão na pasta `licencas`, ao lado dele. Na janela, elas abrem em
Configurações, "Abrir a pasta das licenças".

O motivo de cada uma, o que ela traz junto e as alternativas estão em
[docs/adr/0002-dependencias.md](docs/adr/0002-dependencias.md). As da janela, no pacote `desktop/`
(Bevy, `bevy_egui`, `rfd`, `jiff` e `winit`), estão em
[docs/adr/0003-dependencias-da-interface.md](docs/adr/0003-dependencias-da-interface.md). As do núcleo são:

- `serde`, `serde_json`: o JSON dos protocolos dos agentes.
- `thiserror`: a declaração dos erros.
- `getrandom`: os códigos aleatórios secretos.
- `process-wrap`: encerra o agente e o Git com tudo o que eles iniciaram, também quando o BotBullpen é fechado à
  força (no Windows).
