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
- `team.rs`: a equipe, o projeto e as configurações.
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
- A equipe só muda por `team.rs`, e nunca durante uma execução. Quem for gravar as configurações compara `settings()` antes e
  depois: não há outro lugar para ligar a gravação.
- O trabalho reprovado só deixa de poder ser corrigido com a aprovação da correção dele, com outro pedido em que
  algum agente trabalhou ou com outro projeto. Só um `Baseline` é guardado.
- O aviso de trabalho reprovado dura mais que o `Baseline`: todo pedido seguinte, e a correção dele, avisa antes do
  começo e no resultado, até outro projeto ser escolhido (`has_uncovered_rejected_work`). A correção do único
  trabalho reprovado não avisa, e a aprovação dela encerra o assunto.
- O resultado de uma verificação volta com o `CheckOrder` dela. Se outra começou depois, ou se o caminho ou o
  projeto mudou, ele é ignorado. Escolher de novo a mesma pasta, ou achar o Git que faltava, apaga a verificação da
  pasta, e quem chama começa outra. Só um problema certo impede o começo: "não verificado" e `Unknown` não impedem.
- Caminho cru (`project`, `record_folder`) é só para abrir ou comparar. Para desenhar: `project_text`,
  `record_folder_text` e `CleanText::of_path`.
- Depois de cada mudança em `settings()`, quem chama grava o arquivo. Aqui nada é gravado.
