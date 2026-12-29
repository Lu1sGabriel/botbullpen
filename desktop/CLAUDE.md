# Pacote `desktop` (`botbullpen-desktop`)

## O que é
O programa que o usuário abre: a janela, com Bevy e egui. Ela já executa os agentes, mostra as mensagens e os ajustes de
cada pessoa, responde aos pedidos de permissão, mostra o resultado e manda corrigir. O usuário escolhe o projeto, vê a
conferência dos programas e muda as configurações, e o que ele escolhe é guardado.

## O que faz
- `user_settings.rs`: lê e grava as escolhas do usuário em `settings.json`, e diz onde fica a pasta de dados dele
  (`%APPDATA%\BotBullpen` no Windows).
- `settings_keeper.rs`: quando e em que thread as escolhas são gravadas, e o que acontece quando não dá. Sem Bevy nem egui.
- `failure_log.rs`: o registro de falhas, `botbullpen.log`, na mesma pasta: o começo de cada uso, os panics e as
  outras falhas da janela.
- `window_end.rs`: o fim da janela. Põe no registro a falha que não é um panic, como um erro do vídeo, e faz o texto que o
  usuário lê. Quando nenhuma placa de vídeo serve, o texto é outro.
- `permission_queue.rs`: a fila dos pedidos de permissão. Decide o que um clique permite ou nega, sem Bevy, egui
  nem relógio (quem chama passa a hora).
- `office_state/`: o estado que a janela desenha: execução, mesas, painel, resultado, correção e verificações (tem
  o próprio `CLAUDE.md`).
- `office_life/`: as regras do escritório vivo: salas, caminhos, poses, quem anda, a rua e o céu. Só diz o que desenhar
  (tem o próprio `CLAUDE.md`).
- `office_style.rs`: os três estilos do escritório. A lista é fixa no código; qual deles é uma configuração do usuário.
- `pixel_art/`: a arte do escritório, desenhada no código, como imagens em memória, e a ordem de pôr
  cada uma na tela (tem o próprio `CLAUDE.md`).
- `run_bridge.rs`: a ponte entre a janela e as outras threads: uma execução (`RunHandle`) e trabalhos curtos, como
  uma verificação (`Background`).
- `open_folder.rs`: abre uma pasta no programa de arquivos do sistema, pelo caminho completo do programa e sem shell. Recusa
  um link no lugar da pasta. Olhar o disco pode demorar, então nunca é chamado na thread da janela.
- `agent_factory.rs`: quais agentes uma execução usa: os de verdade (`real_agents`) ou os de um teste.
- `clean_text.rs`: o único caminho de um texto de fora até a tela.
- `messages.rs`: as mensagens de cada papel, no máximo 2.000.
- `texts.rs` e `texts/introduction.rs`: os textos em português que são só da janela. Os do que o núcleo conta ficam em
  `src/presentation`.
- `screen/`: a janela. O único lugar com Bevy e egui (tem o próprio `CLAUDE.md`).
- `main.rs`: inicia o registro de falhas, lê as configurações e abre a janela. O programa final não tem terminal
  (`windows_subsystem`), então uma falha que fecha a janela é contada em uma mensagem do sistema (`window_end.rs`). É o único lugar que liga as conferências de
  verdade e quem instala e abre logins (`CheckSource::real` e `SetupSource::real`): testes e demonstração têm os deles.
- `examples/demo.rs`: a janela com os agentes de demonstração, sem tocar nas configurações do usuário.
  `examples/demo_screenshots/` tira as fotos das telas (`--settings` tem o projeto, a conferência e as configurações, com respostas inventadas), e `examples/demo_film/` as de uma execução inteira em movimento.
  `examples/demo_movements/` (`--interface-film`) filma os movimentos do painel, das abas e dos botões.
  `--introduction` abre como no primeiro uso, com um computador inventado (`demo_setup/`) onde nada é instalado de verdade.
  As opções estão no começo do `demo.rs`: a hora do céu (`--hour`, `--day-in`), a equipe (`--team 5x4`), o estilo (`--style`), o tamanho, a medida.
- `examples/art_sheet/`: grava a arte em PNG, com cenas de verdade do `office_life`, para conferir sem a janela. Nada
  disso entra no programa (tem o próprio `CLAUDE.md`).
- `build.rs` e `build/windows_resources.rs`: põem o ícone, o nome e a versão no `.exe` do Windows, com um arquivo `.res` escrito por nós.
  Fora do Windows não fazem nada (ADR 0004).
- `icon/botbullpen.ico`: o ícone, desenhado por `pixel_art/program_icon.rs`. Não edite: rode
  `cargo run -p botbullpen-desktop --example package_files -- --icon`. Um teste compara os dois.
- `examples/package_files/`: faz o ícone, as imagens do instalador e os avisos de licença (tem o próprio `CLAUDE.md`).
- `examples/demo_agents/`: projeto e agentes de demonstração, para experimentar a janela sem gastar a cota (tem o
  próprio `CLAUDE.md`).
- `docs/testes/interface-roteiro.md`, na raiz: o roteiro para conferir a janela à mão, com o que já foi testado. Quem muda
  algo que se vê na janela confere os passos dele.
- `test_folder.rs`: pasta temporária dos testes, apagada no fim, também quando o teste falha. Nenhum teste toca a pasta do usuário.
  Quem abre uma janela ou grava em outra thread espera esse trabalho acabar antes de apagar (`Drop` de `TestWindow` e de `Kept`):
  sem isso, a gravação recria a pasta depois de apagada.

## Por que existe
Separado do núcleo para os testes dele não compilarem o Bevy (ADR 0003).

## Regras
- O núcleo nunca depende deste pacote, nem do Bevy, egui, `rfd` ou `jiff`.
- `cargo test`, `cargo clippy` e `cargo deny check` na raiz deixam este pacote de fora, sem avisar. Para
  incluí-lo: `cargo test --workspace`, `cargo clippy --workspace` e `cargo deny --workspace check`.
- As cinco bibliotecas e as features são as do ADR 0003, mais o `windows` do ADR 0005. O `winit` tem sempre a versão que o Bevy
  usa, e o `windows`, a do `wgpu`. Outra, só com aprovação do usuário.
- `unsafe` só em `screen/window_in_front.rs`, e só para ler (ADR 0005). Por isso os lints deste pacote são uma cópia dos da raiz, com
  `deny` no lugar de `forbid`: mudou um lá, mude aqui.

### Configurações
- O arquivo é entrada de fora. O que não serve nunca dá a um agente mais do que o modo padrão, com os conectores
  desligados. Campo que falta vale o padrão; dentro de `team`, o do papel (a regra está no núcleo, em
  `RunSettings`).
- `load` não confere se a equipe pode rodar nem se um caminho existe: o núcleo confere antes de cada execução.
- Arquivo estragado (JSON inválido, valor que não existe, mais de 1 MiB) é renomeado para
  `settings.broken.json`, ou `settings.broken.2.json` e assim por diante: um antigo nunca é substituído.
- Exceção: um estilo de escritório desconhecido vale o primeiro, e o resto do arquivo fica. É só aparência, e não justifica
  perder a equipe e os projetos.
- Arquivo de versão mais nova (`NewerVersion`) fica onde está, e `save` se recusa a substituí-lo. O aviso deve dizer
  que nada será guardado.
- Arquivo que não dá para ler (`Unreadable`) pode estar bom, só em uso por um antivírus ou backup. Depois disso,
  ninguém chama `save` antes de um `load` que funcione. `save` não tem como saber que o `load` falhou: com o arquivo
  livre de novo, ele trocaria as escolhas do usuário pelo padrão.
- Projetos entram só por `remember_project` e `remember_informed_project`, que deixam de fora um caminho que não é
  Unicode: ele impediria toda gravação. Quem pergunta pelo aviso guarda a resposta também em memória, ou esse
  projeto perguntaria sem parar.
- Ao mudar o formato de um jeito que a versão anterior perderia dados, aumente `CURRENT_VERSION`. Um campo novo já
  é um desses casos: a versão anterior o ignora ao ler e o apaga ao gravar. A versão 2 tem `full_screen`, a 3
  tem o estilo do escritório e o Codex, a 4 tem `show_balloons`, `is_introduction_unfinished` e
  `stop_animations_in_another_program`, e a 5 tem `looks`, a aparência de cada pessoa. Um programa da versão 1 trata um arquivo da 2 como de versão mais nova: abre com o padrão
  e não grava nada.
- Em toda versão futura, `version` continua um número inteiro no primeiro nível, e o arquivo continua com até
  1 MiB. Sem isso, uma versão antiga trata um arquivo bom como estragado.
- Nada de pedido, texto de agente, senha ou token no arquivo.
- A aparência é lida à parte (`stored_looks`): uma opção que o programa não conhece volta ao padrão só naquela parte, e nunca
  custa as outras escolhas. Quem não está na equipe não é lido.

### Quando as configurações são gravadas
- Só o `SettingsKeeper` grava, e há um caminho só: `follow` compara `settings()` com o que está no arquivo. Quem muda uma
  configuração não chama nada.
- A gravação começa 1 segundo depois da última mudança (`PAUSE_BEFORE_SAVING`), em um `Background`, uma de cada vez. A mais
  nova é sempre a última. Se o programa for encerrado à força, perde-se no máximo o que mudou desde o começo dessa pausa.
- Ao fechar, o que falta é gravado sem a pausa, e a janela espera até 5 segundos (`LONGEST_WAIT_TO_CLOSE`). Se a gravação
  falhar, a janela fica aberta uma vez, com o aviso. "Fechar mesmo assim", com um agente que não termina, não espera por ela.
- Depois de `Unreadable`, nada é gravado até "Tentar de novo" ler o arquivo. Só um arquivo bom (`Found`) substitui o que foi
  mudado nesse meio tempo, e o aviso conta isso antes. Ficam o projeto escolhido, a aceitação do aviso dele e o modo manual:
  o padrão é o automático, então o manual foi escolhido agora, e um arquivo nunca dá aos agentes mais do que isso.
- Com a janela aberta, um arquivo que sumiu, estragou ou é de versão mais nova não muda nada nela. Nos dois primeiros casos o
  que está na janela é gravado, mesmo sem outra mudança; no último, nada mais é gravado. Os textos são outros
  (`...WhileOpen`): "tudo voltou ao padrão" só é verdade quando o programa abre.
- Voltar ao que está no arquivo depois de uma falha tira o aviso dela (`NothingToSave`). Uma versão mais nova achada ao
  gravar conta como falha: a janela fica aberta uma vez para contar o que se perde.
- Limite: com duas janelas do programa abertas, vale o que a última gravou.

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
- `put_away` é para o painel que fechou ou mostra outra coisa. O pedido continua esperando, o tempo e o aperto se perdem, e o
  fim do texto tem de ser visto de novo: o usuário pode voltar muito depois. Só o foco, a janela minimizada e os diálogos
  (`hidden`) guardam que o fim já foi visto.
- `moved` é para o pedido que mudou de lugar sem o usuário mexer nele: outro zoom ou outra escala do monitor. O tempo e o
  aperto se perdem, porque "Permitir" pode ter parado debaixo do mouse.
- O que um "Permitir" libera e o texto do agente não conta é dito pelo programa, acima dos botões (`may_run_unprotected`).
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
- Um erro que fecha a janela sem panic (driver de vídeo que reiniciou, memória de vídeo que acabou) também tem uma linha, e o
  do vídeo tem mais uma, com o tipo. A descrição dele fica de fora: é texto do driver.
- A mensagem ao usuário só fala do arquivo quando a linha daquela falha foi escrita.
- Sem placa que sirva, o Bevy não devolve um erro: falha com um panic enquanto põe o `RenderPlugin`. `watch_video_start` liga uma
  marca (`VideoStart`) antes dele e a desliga depois. Se a janela acaba com a marca ligada, a mensagem fala do vídeo. O
  programa não procura placa por conta própria, então não recusa um computador em que o Bevy abriria. Não troque por
  procurar o texto ou a linha do panic: mudam com a versão do Bevy.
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
