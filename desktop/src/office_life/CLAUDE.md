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
- `activity.rs`: andar, entregar a folha, montar e desmontar a sala. Cada atividade sabe quando acaba e o que vem depois.
- `look.rs`: a pose, a tela do computador e o balão de cada situação, e o ritmo de cada animação.
- `balloons.rs`: quem tem balão agora, qual e por quanto tempo: palavras, conversa na entrega da folha e o assunto
  de quem espera. `OfficeLife::listen(&office)` lê as mensagens novas, antes de cada `update`.
- `words.rs`: as palavras de um balão, tiradas de uma mensagem: "Lendo login.rs", ou a primeira frase do agente.
- `code_in_a_text.rs`: tira o código do que o agente escreveu, antes de `words.rs` escolher a frase.
- `path_in_a_text.rs`: de um caminho completo deixa só o último nome: as pastas têm o nome do usuário.
- `scene.rs`: o que é entregue a quem desenha.
- `sky.rs`: o céu, só a partir da hora do dia.
- `rhythm.rs`: todas as velocidades, durações e horas, como constantes.
- `tests/`: um arquivo por assunto. `long_sequences.rs` roda milhares de sequências que sempre se repetem iguais.

## Por que existe
Para testar sem janela o que o usuário vê se mexer, e para a cena nunca contar algo que não é verdade.

## Regras
- A cena nunca mente. Quem mudou de situação está na própria mesa no mesmo quadro. Só anda com folha quem terminou, e só
  se comemora com `Approved`.
- Nada aqui muda o `OfficeState`, nem decide, atrasa ou esconde um pedido de permissão. A execução nunca espera um andar.
- O lugar de um papel depende só do papel. Quem entra ou sai não move ninguém. A equipe não tem limite de tamanho.
- Caminho são cantos fixos: a faixa livre da sala, a porta e o corredor. Um móvel novo não pode ficar na faixa, na porta,
  na cadeira, no lugar da visita nem no da janela, nem nas casas logo à frente de onde alguém fica.
- Só parede com janela pode ser alta: as outras ficam na frente de alguma coisa.
- Toda atividade acaba sozinha, também depois de uma hora sem quadros ou de o relógio voltar. O relógio interno só avança.
- O que parece acaso vem do tempo e do papel. Nada de `now()` nem de número aleatório.
- Sala trancada só com o limite semanal certo e antes da renovação: das janelas que ainda não renovaram, a semanal é a
  única em 100%, e renova na mesma hora que a mesa mostra. Na dúvida, ou depois dessa hora, o boneco só dorme. A sala da
  revisão é de todos: a porta dela só tranca quando todos os revisores estão assim.
- "Lendo" só com o nome de uma ferramenta que o núcleo conhece, e só se for a última coisa que o agente contou.
- Palavra em balão só vem do que o agente contou. O que é inventado é só desenho (`Balloon`). O que o modelo pensa não
  chega ao programa: nenhum texto da tela chama um balão de pensamento.
- Ordem dos balões: o que é verdade sobre a pessoa (`!`, `x`, sono), a conversa, as palavras e, por último, o assunto de
  quem espera. Com um pedido de permissão aberto, só ficam os primeiros, e o que foi dito nesse tempo não aparece depois.
- Ferramenta recusada ou agente que terminou: o "Rodando" some na hora. Quem entrega a folha
  só fala com a pessoa na mesa: espera quem está voltando, e para quem saiu só deixa a folha.
- Quem olha a tela lê um balão, e um comando pode ter uma senha. Da parte livre de uma ferramenta só aparece o que tem forma
  conhecida: o nome do arquivo, `*.rs` de uma busca de arquivos, o programa e a segunda palavra que estão em `PROGRAMS`, e o
  site de um endereço. O resto vira palavras do programa: "Rodando um comando". O painel continua mostrando tudo.
- Bloco de código nunca vai para o balão, nem a frase que só o apresenta ("Rodei:"), nem linha que começa com quatro espaços ou
  tabulação. Entre crases, um nome (arquivo, função, tipo) fica; o resto vira "…". O balão não entende Markdown inteiro, nem
  precisa: na dúvida, o texto acaba antes da primeira marca. Perder uma frase é melhor que mostrar um comando.
- Ferramenta nova no núcleo entra em `known_tool`. A que falta lá aparece com o próprio nome.
- Mudou a equipe, os balões esquecem as palavras: os papéis trocam de número, e ninguém diz o que outro agente disse.
- Com menos movimento, o desenho que é só enfeite não aparece. `!`, `x` e sono ficam.
- `Words` nunca imprime o texto no `Debug`: uma `Scene` pode ser impressa, e a fala de um agente não.
- Os fatos só dizem quantos são: ao remover o implementador 1 de 3, quem sai de cena é o último, e os estados mudam de
  mesa, como no `OfficeState`.
- Pose, direção ou objeto novo pede imagem nova. `Pose::ALL`, `frames` e `directions` são a lista, e um teste confere que
  toda ela é usada. Quem pergunta se alguém está a caminho usa `Pose::is_walking`, que obriga a pose nova a responder.
- `next_frame` nunca é menor que `FRAME` (12 por segundo). Animação de quem pode ficar horas igual usa `REST_BEAT`.
