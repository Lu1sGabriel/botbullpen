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
- `balloons.rs`: quem tem balão agora, qual e por quanto tempo: palavras, conversa na entrega da folha e o assunto
  de quem espera. `OfficeLife::listen(&office)` lê as mensagens novas, antes de cada `update`.
- `words.rs`: as palavras de um balão, tiradas de uma mensagem: "Lendo login.rs", ou a primeira frase do agente.
- `code_in_a_text.rs`: tira as linhas e os trechos de código do que o agente escreveu, antes de `words.rs` escolher a frase.
- `ordinary_words.rs`: quais palavras podem aparecer em um balão, e o nome do usuário, que nunca aparece (`UserNames`).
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
- Palavra em balão só vem do que o agente contou. O que é inventado é só desenho (`Balloon`). O que o modelo pensa não
  chega ao programa: nenhum texto da tela chama um balão de pensamento.
- Ordem dos balões: o que é verdade sobre a pessoa (`!`, `x`, sono), a conversa, as palavras e, por último, o assunto de
  quem espera. Com um pedido de permissão aberto, só ficam os primeiros, e o que foi dito nesse tempo não aparece depois.
- Ferramenta recusada ou agente que terminou: o "Rodando" some na hora. Quem entrega a folha
  só fala com a pessoa na mesa: espera quem está voltando, e para quem saiu só deixa a folha.
- Quem olha a tela lê um balão, e um comando pode ter uma senha. Da parte livre de uma ferramenta só aparece o que tem forma
  conhecida: o nome do arquivo, `*.rs` de uma busca de arquivos, o programa e a segunda palavra que estão em `PROGRAMS`, e o
  site de um endereço. O resto vira palavras do programa: "Rodando um comando". O painel continua mostrando tudo.
- Da fala de um agente só aparece a palavra que com certeza é comum; qualquer outra vira "…". Nunca faça o contrário, uma lista
  do que é perigoso: ela não tem fim, e duas correções falharam assim. Comum é: palavra só de letras (com hífen ou apóstrofo),
  número de até quatro algarismos (ou data e hora exatas), `entrada/saída`, `UTF-8`, nome de arquivo com final
  conhecido (`ENDINGS`) e, entre crases, nome com `_`. De um caminho fica só o arquivo, e de um endereço, só o site.
  Forma nova só entra se um segredo não puder ter a mesma forma.
- Palavras vizinhas podem ser um segredo só. Os algarismos de números lado a lado são somados, com qualquer marca ou palavra
  de até duas letras no meio: só `12 de 340` passa. Três palavras do mesmo tamanho (de 3 a 8 letras), uma delas impossível de
  falar, são uma chave em grupos.
- Chave só de letras: consoantes demais em seguida, um par que não existe em português nem em inglês
  (`PAIRS_WITH_A_RARE_ONE`) ou maiúsculas demais. O teste exige que 95% dos textos sorteados de 16 letras sumam. Se uma
  palavra de verdade sumir, o par dela entra na lista, e o teste diz se ainda sobra o bastante.
- Um comando pode ter só palavras comuns, então as marcas de código também contam: bloco, linha que começa com quatro espaços ou
  tabulação, trecho entre crases com espaço e linha com sinal de código (`SIGNS_OF_CODE`: `$ `, ` = `, `&&`, `|`, JSON)
  nunca aparecem. Na dúvida, o texto acaba antes da primeira marca.
- Frase com tantos "…" quanto palavras não diz nada: vale a próxima. Sem outra, não há balão de palavras.
- O nome do usuário (`USERNAME` e a pasta de `USERPROFILE` e `HOME`, lidos uma vez) nunca aparece, nem no balão de uma
  ferramenta. Vale como palavra inteira ou parte de uma com hífen, com ou sem acento. Se ele é uma palavra comum, ela some de
  todos os balões.
- Limites aceitos: segredo que é uma palavra comum; comando de palavras comuns no meio de uma frase, sem nenhuma marca
  ("Rodei docker login fulano"); chave só de letras que se consegue falar, curta, ou em grupos de tamanhos diferentes; nome
  do usuário colado em outra palavra (`LuisApp`). E o contrário: some a frase que começa com "set " ou tem ` = `, e o nome de
  arquivo com data.
- Ferramenta nova no núcleo entra em `known_tool`. A que falta lá aparece como "Usando uma ferramenta", nunca
  com o próprio nome: quem dá o nome é o servidor da ferramenta, e ele pode ter o nome de um cliente.
- Mudou a equipe, os balões esquecem as palavras: os papéis trocam de número, e ninguém diz o que outro agente disse.
- Com menos movimento, o desenho que é só enfeite não aparece. `!`, `x` e sono ficam.
- `Words` nunca imprime o texto no `Debug`: uma `Scene` pode ser impressa, e a fala de um agente não.
- Os fatos só dizem quantos são: ao remover o implementador 1 de 3, quem sai de cena é o último, e os estados mudam de
  mesa, como no `OfficeState`.
- Pose, direção ou objeto novo pede imagem nova. `Pose::ALL`, `frames` e `directions` são a lista, e um teste confere que
  toda ela é usada. Quem pergunta se alguém está a caminho usa `Pose::is_walking`, que obriga a pose nova a responder.
- Na rua passa um veículo por vez, e uma pessoa por vez a pé, em horas alternadas: ninguém está na faixa quando um carro
  chega. Onde cada um está depende só do relógio e da planta. O número que escolhe a aparência conta só as passagens do
  mesmo tipo (`Traffic::look`): com o de todas, alguns nunca passariam.
- A rua só pede quadros enquanto alguém aparece na janela. Com menos movimento ou minimizada, ninguém passa.
- `Scene::next_frame` nunca é menor que `FRAME` (12 por segundo). Animação de quem pode ficar horas igual usa `REST_BEAT`.
