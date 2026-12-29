# Módulo `office_state`

## O que é
O estado inteiro da janela (`OfficeState`), sem Bevy, egui, thread nem relógio: quem chama passa a hora.

## O que faz
Recebe o que o núcleo conta (`receive`) e o que o usuário faz, e decide o que a tela mostra.
- `mod.rs`: começo, parada, fechamento, fim da execução e painel aberto.
- `desks.rs`: o estado e as mensagens de cada mesa, e o limite esgotado.
- `requests.rs`: os pedidos de permissão. É a única passagem para a `PermissionQueue`.
- `notices.rs`: os avisos que ficam na tela até o usuário agir, um de cada vez.
- `outcome.rs`: o resultado e as evidências, já limpos.
- `correction.rs`: o trabalho reprovado e a correção dele.
- `checks.rs`: as verificações dos programas, do Git e da pasta.
- `introduction.rs`: a introdução: os passos, o que se sabe de cada programa, a fila das instalações e os logins.
- `team.rs`: a equipe, o projeto e as configurações.
- `look_draft.rs`: a aparência que o usuário está montando para alguém (`LookDraft`).
- `project_choice.rs`: os passos da escolha de outro projeto (`ProjectChoice`).
- `settings_file.rs`: o que o usuário precisa saber do arquivo das configurações, e o que chega tarde dele.
- `tests/`: uma sequência de eventos por teste, separadas por assunto.

## Por que existe
Para testar, sem abrir uma janela, cada sequência que o usuário ou o núcleo pode causar. A tela só desenha.

## Regras
- A execução existe desde o `start`, e só termina com `BridgeEvent::Ended` ou `start_failed`. Quem chama `start`
  tem de entregar o `StartOrder` ou chamar `start_failed`. Fora de uma execução, nenhum evento conta, e um pedido
  que chegue é negado.
- Durante a execução, parando ou não, a equipe, o projeto e a barra ficam travados.
- `CancelRun` só sai daqui, depois de os pedidos pendentes serem negados.
- Um agente só trabalhou depois de `Started` ou de outro sinal de trabalho (`proves_work`): os adaptadores mandam
  `Failed` sem `Started` quando o programa não fica pronto.
- `OutcomeView` é o único jeito de desenhar um resultado: a aprovação vem sempre com as listas. Execução que não
  terminou bem nunca tem texto que sugira aprovação. Lista vazia só quer dizer "nada" com `ListsState::Complete`; nos
  outros casos, a tela mostra `texts::lists_warning`.
- Cada resultado tem um número (`result_number`): a tela guarda o que preparou de um texto e sabe quando é outro.
- Aprovação entregue não é ação permitida: o texto é "Resposta enviada: permitir.", porque um `PermissionEnded` ainda
  pode vir.
- O painel só muda por `set_panel`, que esconde da fila o pedido que não está nele. A janela chama
  `requests_hidden` quando perde o foco, é minimizada ou abre um diálogo, e `requests_visible_again` em cada quadro
  em que nada disso vale.
- O painel abre sozinho só quando um pedido passa a ser o atual e quando a execução termina. Se o usuário fecha o painel de
  um pedido, ele fica fechado, com "Precisa de você" na mesa, até um clique ou até outro pedido ser o atual. Fechar nunca
  responde a um pedido (`put_away`).
- A equipe só muda por `team.rs`, e nunca durante uma execução.
- A aparência pode mudar durante uma execução: é só o desenho, e não toca na equipe nem nos agentes. O rascunho só vale depois de
  `save_look`. Há um para cada pessoa, e ele fica guardado se um pedido ou a aparência de outra pessoa tomar o painel, ou se o painel
  fechar. Só sai com "Salvar" ou "Cancelar". Quando alguém sai da equipe, a aparência e o rascunho seguem a pessoa, com o número novo.
- Um projeto novo só toma o lugar do anterior depois de conferido, e a escolha e uma execução nunca acontecem juntas: cada
  uma recusa a outra. Uma pasta só é recusada por um problema certo.
- Com trabalho reprovado que ainda pode ser corrigido, a troca espera uma confirmação (`NeedsConfirmation`): ela perde esse
  trabalho de vista. Sem isso não há pergunta.
- Um projeto que sumiu só sai da lista quando o usuário pede (`forget_recent_project`): o disco pode só não estar ligado
  agora. Um caminho que não é Unicode vale nesta sessão e não é lembrado, e o usuário é avisado.
- Nada aqui olha o disco: quem abre a pasta, ou confere se ela existe, está em outra thread.
- Um aviso pode oferecer o que fazer (`NoticeAction`). O das configurações não sai quando uma execução começa e vem antes
  dos outros, porque o modo pode não ser o que o usuário escolheu. O que ele estava lendo volta depois.
- O trabalho reprovado só deixa de poder ser corrigido com a aprovação da correção dele, com outro pedido em que
  algum agente trabalhou ou com outro projeto. Só um `Baseline` é guardado.
- O aviso de trabalho reprovado dura mais que o `Baseline`: todo pedido seguinte, e a correção dele, avisa antes do
  começo e no resultado, até outro projeto ser escolhido (`has_uncovered_rejected_work`). A correção do único
  trabalho reprovado não avisa, e a aprovação dela encerra o assunto.
- O resultado de uma verificação volta com o `CheckOrder` dela. Se outra começou depois, ou se o caminho ou o
  projeto mudou, ele é ignorado. Escolher de novo a mesma pasta, ou achar o Git que faltava, apaga a verificação da
  pasta. O que não está conferido começa sozinho, na janela, e por isso quem quer outra conferência só precisa fazer o
  estado esquecer a anterior (`check_everything_again`). Só um problema certo impede o começo: "não verificado" e `Unknown` não impedem.
- Uma instalação só começa por `install_marked_programs`, `install_again`, `update_program` ou `replace_program`, que são
  cliques, com a introdução aberta, e uma de cada vez. Um clique até meio segundo depois de os botões mudarem não conta: o
  tempo começa na troca de passo e também no fim de uma conferência (`buttons_since`).
- Só `replace_program` leva a apagar um arquivo, e só o que uma instalação desta mesma janela deixou (`file_to_replace`), sem
  ninguém ter mexido nele. Quando o programa funciona, o arquivo é esquecido.
  "Tentar de novo" nunca apaga.
- Uma execução e uma instalação nunca acontecem juntas: cada uma recusa a outra. Fechar no meio de qualquer das duas pergunta.
- O instalador dizer que terminou não basta: o programa só conta como instalado depois de achado e de responder. Uma falha
  continua falha enquanto ele não responde.
- Quem cancela espera: a linha só deixa de instalar quando o trabalho dela terminou de verdade.
- A conferência que termina uma instalação é parte dela: também recusa uma execução, segura o fechamento e é cancelada junto
  (`is_cancelling_the_check_of`). Aí a linha fica como "Não conferido" (`InstallProgress::NotChecked` e
  `SetupState::CheckCancelled`), que não é falha nem começa de novo sozinha. As outras conferências não seguram ninguém e seguem.
- `is_introduction_unfinished` fica ligado entre abrir a introdução no primeiro uso e sair dela. Assim, quem fecha o programa no
  meio a encontra de novo. `set_panel` desliga.
- Caminho cru (`project`, `record_folder`) é só para abrir ou comparar. Para desenhar: `project_text`,
  `record_folder_text` e `CleanText::of_path`.
- Aqui nada é gravado: a janela compara `settings()` depois de cada quadro (`settings_keeper.rs`).
