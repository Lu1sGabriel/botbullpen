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
- `common_area.rs`: a parte de todos, no canto vazio do L. Uma célula de 5x4 casas por implementador e por revisor, cada
  uma de um tipo (`AreaKind`).
- `furniture.rs`: os móveis (`ObjectKind`): quantas casas ocupam, para que lado olham e se ficam na parede.
- `activity.rs`: andar, entregar a folha, montar e desmontar a sala. Cada atividade sabe quando acaba e o que vem depois.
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
- A cena nunca mente. Quem mudou de situação está na própria mesa no mesmo quadro. Só anda com folha quem terminou, e só
  se comemora com `Approved`.
- Nada aqui muda o `OfficeState`, nem decide, atrasa ou esconde um pedido de permissão. A execução nunca espera um andar.
- O lugar de um papel depende só do papel. Quem entra ou sai não move ninguém. A equipe não tem limite de tamanho.
- A cena não sabe qual é o estilo do escritório: planta, pessoas e estados são os mesmos em todos.
- O prédio tem no mínimo 11x12 casas, para caber uma célula da parte comum. Não dá para ser menor com mais gente: cada mesa
  precisa do seu pedaço de parede no fundo, para a janela e a placa.
- `Scene.bounds` é o prédio inteiro, já com a sala que está sendo montada; `Scene.built`, só o que tem piso.
- Todo móvel com frente (`ObjectKind::front`) olha para uma casa livre, de dentro do escritório, onde alguém chega. Um teste
  confere todas as equipes até 10 papéis.
- A sala do orquestrador é a do chefe: mesa de reunião, duas cadeiras de visita, poltrona, porta e parede próprias. Só a
  aparência diz isso: ele continua só lendo e planejando.
- Os enfeites de cada sala são uma lista (`decorations_of`), que aceita mais peças.
- Caminho são cantos fixos: a faixa livre da sala, a porta e o corredor. Um móvel novo não pode ficar na faixa, na porta,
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
- Na rua passa um veículo por vez, e uma pessoa por vez a pé, em horas alternadas: ninguém está na faixa quando um carro
  chega. Onde cada um está depende só do relógio e da planta. O número que escolhe a aparência conta só as passagens do
  mesmo tipo (`Traffic::look`): com o de todas, alguns nunca passariam.
- A rua só pede quadros enquanto alguém aparece na janela. Com menos movimento ou minimizada, ninguém passa.
- `Scene::next_frame` nunca é menor que `FRAME` (12 por segundo). Animação de quem pode ficar horas igual usa `REST_BEAT`.
