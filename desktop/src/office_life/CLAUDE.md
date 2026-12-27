# Módulo `office_life`

## O que é
As regras do escritório vivo: onde fica cada sala, o que cada boneco faz, quem anda com uma folha até quem, e o céu.
Sem Bevy, egui, imagem nem relógio: quem chama passa os fatos e a hora.

## O que faz
Quem desenha guarda um `OfficeLife` e chama `update(OfficeFacts::of(&office, agora), &Moment { .. })` a cada quadro. A
resposta (`Scene`) diz tudo o que desenhar, em casas da grade, e quando o próximo quadro é preciso (`next_frame`).
- `mod.rs`: `OfficeLife`. Compara os fatos de antes com os de agora e decide quem começa a andar.
- `facts.rs`: `OfficeFacts`, a cópia pequena do `OfficeState` que a cena mostra.
- `floor_plan.rs`: a grade, o lugar de cada papel e os caminhos.
- `common_area.rs`: a parte de todos, no canto vazio do L, em células de 5x4 casas, cada uma de um tipo (`AreaKind`). Só há
  móveis até seis células de cada corredor (`CELLS_FROM_THE_CORRIDOR`); o resto do chão de uma equipe enorme fica livre.
- `furniture.rs`: os móveis (`ObjectKind`): quantas casas ocupam, para que lado olham e se ficam na parede.
- `activity.rs`: o que cada um faz além do trabalho: chegar, entregar a folha, voltar, fazer uma pausa, ir embora. Cada
  atividade sabe quando acaba e o que vem depois.
- `room_work.rs`: montar e desmontar uma sala, peça por peça.
- `break_spots.rs`: onde alguém faz uma pausa na parte de todos, e o caminho até lá. Os lugares saem dos próprios móveis.
- `look.rs`: a pose, a tela do computador e o balão de cada situação, e o ritmo de cada animação.
- `scene.rs`: o que é entregue a quem desenha.
- `sky.rs`: o céu, só a partir da hora do dia.
- `street_plan.rs`: a planta da rua, só a partir do contorno do prédio (`building_outline`): lotes, ruas, faixas e calçadas,
  em passos (16 por casa da grade).
- `street_life.rs`: `StreetLife`, quem passa na rua e quando. É só decoração, e não conhece papel, execução nem pedido.
- `rhythm.rs`: todas as velocidades, durações e horas, como constantes.
- `tests/`: um arquivo por assunto. `long_sequences.rs` roda milhares de sequências que sempre se repetem iguais.

## Por que existe
Para testar sem janela o que o usuário vê se mexer, e para a cena nunca contar algo que não é verdade.

## Regras
- A cena nunca mente. Quem mudou de situação está na própria mesa no mesmo quadro, menos quem começa a trabalhar, que ainda
  pode ter de chegar, e quem termina ou reprova longe dela, que vai andando: a placa e o painel não esperam por ele. Só anda com folha quem terminou, e só
  se comemora com `Approved`.
- Nada aqui muda o `OfficeState`, nem decide, atrasa ou esconde um pedido de permissão. A execução nunca espera um andar.
- O lugar de um papel depende só do papel. Quem entra ou sai não move ninguém. A equipe não tem limite de tamanho.
- De cada lado há sempre uma sala livre, com móveis, tela desligada e pouca luz (`Occupancy::Free`). Quando alguém fica com
  ela, a seguinte é montada; quando um papel sai da equipe, a última é desmontada.
- O orquestrador está sempre no escritório. Os outros chegam da rua quando o trabalho começa, um depois do outro
  (`GAP_AT_THE_DOOR`), e acendem a luz da sala. Quem ainda não trabalhou não está lá.
- Quem chega e quem vai embora usa o mesmo caminho: a passagem entre as duas primeiras casas do lado da porta, a calçada
  junto ao prédio e a porta (`way_out_of_sight`). As duas pontas ficam atrás de uma casa, para ninguém surgir nem sumir
  diante de quem olha. A linha dele fica livre de plantas e de quem passa.
  Na rua todos têm o mesmo passo, para ninguém alcançar quem vai na frente. No escritório, quem vai longe anda mais rápido
  (`LONGEST_WALK`).
- Quem espera algo fica (`OfficeFacts::has_to_stay`): até o fim da execução, por uma permissão, pela renovação do uso ou pela
  correção depois de um "reprovado", também quando ela falha ou é parada e "Mandar corrigir" volta. Os outros se despedem e saem `FAREWELL_TIME` depois do fim. Esse tempo não passa com a
  janela minimizada: o usuário acharia um escritório vazio sem ter visto quem trabalhou.
- Pedido de permissão, falha, parada e limite nunca esperam alguém chegar: a pessoa está na própria sala no mesmo quadro,
  esteja onde estiver. O balão só aparece no próprio lugar.
- Quem só espera faz uma pausa de vez em quando na parte de todos, nunca dois no mesmo lugar, e volta na hora se for
  chamado. Fica a no máximo 40 passos da própria porta (`FARTHEST_BREAK`), para ninguém atravessar um escritório enorme nem o
  caminho ser procurado nele inteiro. O orquestrador só durante uma execução: fora dela, o usuário pode querer falar com ele.
- A cena não sabe qual é o estilo do escritório: planta, pessoas e estados são os mesmos em todos.
- O menor escritório, com um papel e uma sala livre de cada lado, tem 16x12 casas. Não dá para ser menor com mais gente: cada
  mesa precisa do seu pedaço de parede no fundo, para a janela e a placa.
- `Scene.bounds` é o prédio inteiro, já com a sala que está sendo montada; `Scene.built`, só o que tem piso.
- Todo móvel com frente (`ObjectKind::front`) olha para uma casa livre, de dentro do escritório, onde alguém chega. Um teste
  confere todas as equipes até 10 papéis.
- A sala do orquestrador é a do chefe: ele trabalha, lê, espera e descansa na poltrona atrás da mesa grande, de frente para
  quem entra. O notebook é baixo, para nada cobrir o rosto. Só a aparência diz que é o chefe: ele continua só lendo e
  planejando.
- Os enfeites de cada sala são uma lista (`decorations_of`), que aceita mais peças.
- Caminho são cantos fixos: a faixa livre da sala, a porta, o corredor e a rua. Um móvel novo não pode ficar na faixa, na porta,
  na cadeira, no lugar da visita nem no da janela, nem nas casas logo à frente de onde alguém fica. Só a mesa baixa do
  orquestrador fica à frente dele, e um teste confere que ela não cobre o rosto nem as mãos.
- Só parede com janela pode ser alta: as outras ficam na frente de alguma coisa.
- Toda atividade acaba sozinha, também depois de uma hora sem quadros ou de o relógio voltar. O relógio interno só avança.
- O que parece acaso vem do tempo e do papel. Nada de `now()` nem de número aleatório.
- Sala trancada só com o limite semanal certo e antes da renovação: das janelas que ainda não renovaram, a semanal é a
  única em 100%, e renova na mesma hora que a mesa mostra. Na dúvida, ou depois dessa hora, o boneco só dorme. A sala da
  revisão é de todos: a porta dela só tranca quando todos os revisores estão assim.
- "Lendo" só com o nome de uma ferramenta que o núcleo conhece, e só se for a última coisa que o agente contou.
- Os fatos só dizem quantos são: ao remover o implementador 1 de 3, quem sai de cena é o último, e os estados mudam de
  mesa, como no `OfficeState`.
- Pose, direção ou objeto novo pede imagem nova. `Pose::ALL`, `frames` e `directions` são a lista, e um teste confere que
  toda ela é usada. Quem pergunta se alguém está a caminho usa `Pose::is_walking`, que obriga a pose nova a responder.
- Na esquina passa um veículo por vez, e uma pessoa por vez a pé, em horas alternadas: ninguém está na faixa quando um carro
  chega. A rua de uma equipe grande é longa, e nela cabem vários ao mesmo tempo, longe um do outro. Onde cada um está depende só do relógio e da planta. O número que escolhe a aparência conta só as passagens do
  mesmo tipo (`Traffic::look`): com o de todas, alguns nunca passariam.
- A rua só pede quadros enquanto alguém aparece na janela. Com menos movimento ou minimizada, ninguém passa.
- `Scene::next_frame` nunca é menor que `FRAME` (12 por segundo). Animação de quem pode ficar horas igual usa `REST_BEAT`.
  O fim de uma pausa também conta: sem ele, a volta começaria atrasada e aos saltos.
