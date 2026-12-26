# Pacote `desktop` (`botbullpen-desktop`)

## O que é
O programa que o usuário abre: a janela, com Bevy e egui. Ela já executa os agentes, mostra as mensagens e os ajustes de
cada pessoa, responde aos pedidos de permissão, mostra o resultado e manda corrigir. A escolha do projeto e as
configurações ainda não existem.

## O que faz
- `user_settings.rs`: lê e grava as escolhas do usuário em `settings.json`, e diz onde fica a pasta de dados dele
  (`%APPDATA%\BotBullpen` no Windows).
- `failure_log.rs`: o registro de falhas, `botbullpen.log`, na mesma pasta. Por enquanto só tem o começo de cada
  uso e os panics.
- `permission_queue.rs`: a fila dos pedidos de permissão. Decide o que um clique permite ou nega, sem Bevy, egui
  nem relógio (quem chama passa a hora).
- `office_state/`: o estado que a janela desenha: execução, mesas, painel, resultado, correção e verificações (tem
  o próprio `CLAUDE.md`).
- `office_life/`: as regras do escritório vivo: salas, caminhos, poses, quem anda e o céu. Só diz o que desenhar
  (tem o próprio `CLAUDE.md`).
- `pixel_art/`: a arte do escritório, desenhada no código, como imagens em memória, e a ordem de pôr
  cada uma na tela (tem o próprio `CLAUDE.md`).
- `run_bridge.rs`: a ponte entre a janela e as outras threads: uma execução (`RunHandle`) e trabalhos curtos, como
  uma verificação (`Background`).
- `open_folder.rs`: abre uma pasta no programa de arquivos do sistema, pelo caminho completo do programa e sem shell. Recusa
  um link no lugar da pasta. Olhar o disco pode demorar, então nunca é chamado na thread da janela.
- `agent_factory.rs`: quais agentes uma execução usa: os de verdade (`real_agents`) ou os de um teste.
- `clean_text.rs`: o único caminho de um texto de fora até a tela.
- `messages.rs`: as mensagens de cada papel, no máximo 2.000.
- `texts.rs`: os textos em português que são só da janela. Os do que o núcleo conta ficam em
  `src/presentation`.
- `screen/`: a janela. O único lugar com Bevy e egui (tem o próprio `CLAUDE.md`).
- `main.rs`: inicia o registro de falhas, lê as configurações e abre a janela. Ainda não grava nada: o que o usuário
  ajusta na equipe vale até fechar o programa.
- `examples/demo.rs`: a janela com os agentes de demonstração, sem tocar nas configurações do usuário.
  `examples/demo_screenshots/` tira as fotos das telas, e `examples/demo_film/` as de uma execução inteira em movimento.
  As opções estão no começo do `demo.rs`: a hora do céu (`--hour`, `--day-in`), a equipe, o tamanho, a medida.
- `examples/art_sheet/`: grava a arte em PNG, com cenas de verdade do `office_life`, para conferir sem a janela. Nada
  disso entra no programa (tem o próprio `CLAUDE.md`).
- `examples/demo_agents/`: projeto e agentes de demonstração, para experimentar a janela sem gastar a cota (tem o
  próprio `CLAUDE.md`).
- `test_folder.rs`: pasta temporária dos testes. Nenhum teste toca a pasta do usuário.

## Por que existe
Separado do núcleo para os testes dele não compilarem o Bevy (ADR 0003).

## Regras
- O núcleo nunca depende deste pacote, nem do Bevy, egui, `rfd` ou `jiff`.
- `cargo test`, `cargo clippy` e `cargo deny check` na raiz deixam este pacote de fora, sem avisar. Para
  incluí-lo: `cargo test --workspace`, `cargo clippy --workspace` e `cargo deny --workspace check`.
- As quatro bibliotecas e as features são as do ADR 0003. Outra, só com aprovação do usuário. Enquanto a
  `rfd` não for usada, o Cargo avisa `unused dependency`: o aviso some com a escolha do projeto.

### Configurações
- O arquivo é entrada de fora. O que não serve nunca dá a um agente mais do que o modo padrão, com os conectores
  desligados. Campo que falta vale o padrão; dentro de `team`, o do papel (a regra está no núcleo, em
  `RunSettings`).
- `load` não confere se a equipe pode rodar nem se um caminho existe: o núcleo confere antes de cada execução.
- Arquivo estragado (JSON inválido, valor que não existe, mais de 1 MiB) é renomeado para
  `settings.broken.json`, ou `settings.broken.2.json` e assim por diante: um antigo nunca é substituído.
- Arquivo de versão mais nova (`NewerVersion`) fica onde está, e `save` se recusa a substituí-lo. O aviso deve dizer
  que nada será guardado.
- Arquivo que não dá para ler (`Unreadable`) pode estar bom, só em uso por um antivírus ou backup. Depois disso,
  ninguém chama `save` antes de um `load` que funcione, e então só a mudança do usuário é aplicada sobre o que
  foi lido. `save` não tem como saber que o `load` falhou: com o arquivo livre de novo, ele trocaria as escolhas
  do usuário pelo padrão.
- Projetos entram só por `remember_project` e `remember_informed_project`, que deixam de fora um caminho que não é
  Unicode: ele impediria toda gravação. Quem pergunta pelo aviso guarda a resposta também em memória, ou esse
  projeto perguntaria sem parar.
- Ao mudar o formato de um jeito que a versão anterior perderia dados, aumente `CURRENT_VERSION`. Um campo novo já
  é um desses casos: a versão anterior o ignora ao ler e o apaga ao gravar.
- Em toda versão futura, `version` continua um número inteiro no primeiro nível, e o arquivo continua com até
  1 MiB. Sem isso, uma versão antiga trata um arquivo bom como estragado.
- Nada de pedido, texto de agente, senha ou token no arquivo.

### Textos de fora
- Texto de agente, do git ou nome de arquivo só chega à tela como `CleanText`, que não existe sem limpeza. A limpeza
  acontece uma vez, quando o texto chega, nunca a cada quadro.
- Um pedido de permissão usa só os caracteres da fonte de largura fixa, todos com uma coluna: `✓` e `★`, que a regra
  rigorosa do núcleo deixa passar, viram código ali. Um teste confere cada caractere possível na fonte de verdade.
- Uma mensagem tem até 32 KiB, e cada texto do resultado, até 2 MiB. Quando algo é cortado, a tela avisa. Um pedido
  de permissão nunca é cortado.
- `CleanText`, `CleanMessage`, `Entry`, `BridgeEvent`, `StartOrder` e `CheckState` não têm `Debug`, para o texto não
  ir parar em um registro. Não acrescente.

### Ponte com as threads
- A thread da janela só chama `next_event`, `cancel` e `take`, que nunca esperam. O `wake` roda em outra thread,
  depois de cada evento e do fim, e também não pode esperar pela janela.
- `Ended` vem sempre, uma vez, e é o último: também com agente que falta, panic, parada ou janela que ficou sem ler.
  Sem ele a janela ficaria em "Parando..." para sempre.
- Cada canal guarda 256 eventos. Com os dois cheios, os agentes esperam a janela ler. Só `cancel`, ou soltar o
  `RunHandle`, interrompe essa espera.
- Soltar o `RunHandle` cancela sem esperar pelos agentes. Se havia um `Ended` sem ler, as pastas das fotos são
  apagadas ali mesmo, na thread da janela. Ao fechar o programa, a janela cancela, continua lendo até
  `Ended` e só então termina. Sem essa espera, no Windows os agentes terminam junto com o programa (Job Object), mas
  as revisões prontas se perdem; nos outros sistemas um agente pode continuar sozinho.
- `Background::take` devolve `Some(Err(JobPanicked))` quando o trabalho falhou com um panic. Trabalho que pode ser
  cancelado começa por `start_cancellable`, e soltar o `Background` o cancela.
- Um evento, um relatório e o texto de um panic nunca são impressos nem registrados.

### Pedidos de permissão
- Na dúvida, nada é permitido. Pedido que sai da fila sem resposta é negado, porque a resposta dele é solta ali
  mesmo: o que `current` e `remove` entregam não consegue responder nem segurar o agente.
- Só o pedido mais antigo, o que está na tela, recebe cliques. O tempo visível, o fim do texto e o botão apertado
  ficam guardados no próprio pedido, e por isso nunca valem para o seguinte.
- `Answered::Allowed` diz que a resposta foi entregue, não que a ação foi permitida: um `PermissionEnded` com o
  mesmo `id` ainda pode vir, e então nada foi permitido.
- `when_to_allow` diz o que falta para "Permitir": a tela usa para a dica do botão e para acordar na hora certa.
- `does_not_fit` é para o pedido que não aparece inteiro. O tempo e o aperto se perdem, mesmo que o fim já tenha sido
  visto, e recomeçam quando ele volta a caber.
- `moved` é para o pedido que mudou de lugar sem o usuário mexer nele: outro zoom ou outra escala do monitor. O tempo e o
  aperto se perdem, porque "Permitir" pode ter parado debaixo do mouse.
- O que a janela precisa cumprir, porque a fila não tem como conferir (cumprido em `screen/permission_card.rs` e
  `screen/mouse_clicks_on_allow.rs`):
  - `hidden` quando a janela perde o foco ou é minimizada, quando há um diálogo aberto e quando o pedido deixa de
    ser desenhado (outro painel ou aba). `visible_again` só quando nada disso vale mais; pode ser a cada quadro.
    Entre os dois, nenhum pedido pode ser permitido, nem um que chegue depois, mas "Negar" funciona. A fila nova
    começa escondida. No Windows, janela coberta que continua com o foco não é detectada.
  - "Permitir" só com os eventos do ponteiro, cada um no próprio momento (`allow_pressed`, `allow_released`,
    `allow_cancelled`). Nunca com o `clicked()` do egui, que também vale para Enter, Espaço e programas de
    acessibilidade.
  - A hora é a do momento da chamada (`Instant::now()`), não a do começo do quadro. Em um quadro demorado, os 500 ms
    contariam antes de o pedido aparecer.
  - O `id` do clique é o do pedido desenhado quando o botão foi apertado. Se for o do pedido atual, "Negar" pode
    negar o seguinte sem leitura quando o primeiro expira no meio do clique.

### Registro de falhas
- Em inglês, uma linha por falha. Nunca tem o texto de um panic, pedido, texto de agente, conteúdo de arquivo ou
  dado de conta. De um panic, só a hora, a thread e o lugar no código. Por isso, nome de thread é fixo no código,
  nunca um texto do usuário.
- Acima de 1 MiB, o arquivo vira `botbullpen.old.log`, no lugar do anterior, e começa outro. Se não der para
  renomear (o antigo está em uso), continua no mesmo até 2 MiB.
- O texto do panic só vai para a saída de erro na compilação de desenvolvimento (`debug_assertions`). No programa
  final essa saída pode acabar em um arquivo do sistema. Vale também sem pasta de dados (`hide_text_of_panics`) ou
  quando o registro não pôde começar.
- `start_failure_log`, ou `hide_text_of_panics` se não há pasta, vem antes do Bevy, uma vez só.
- Com o Bevy 0.20.1 (`screen/mod.rs`):
  - O `LogPlugin` fica à parte: não troca o hook de panic (só trocaria com a feature `trace`, desligada). As
    mensagens das bibliotecas podem ter dados do usuário, por isso nunca vão para o nosso arquivo. Na compilação de
    desenvolvimento só os erros vão para a saída de erro; no programa final ele fica desligado.
  - O `PanicHandlerPlugin`, que vem no `DefaultPlugins`, fica desligado. Ele põe outro hook na frente do nosso: um
    erro do Bevy que já mostrou o rastro (`BevyError`) não chegaria ao registro, e o texto dele iria para a saída.
