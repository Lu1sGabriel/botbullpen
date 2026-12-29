# Módulo `people`

## O que é
As pessoas do escritório e da rua, com 64x32 pixels em cada casa do chão. Cada uma é montada em camadas, na ordem: corpo e
pele, roupa, rosto, cabelo e acessório.

## O que faz
- `mod.rs`: `person` monta a imagem de uma aparência (`PersonLook`). `screen_light_on_person` é a
  luz da tela em quem digita. `varied_person` é alguém com as opções que nenhum papel usa, para a folha de exemplo e os testes.
- `stances.rs`: cada pose, como alguns pontos: juntas, inclinação da cabeça, humor, o que se segura.
- `body.rs`: pernas, sapatos, braços, mãos, tronco e cabeça. As medidas de cada corpo (`BodyShape`) estão em `looks.rs`.
- `clothes.rs`: a frente, as costas e os detalhes de cada roupa. `face.rs`: olhos, boca, barba e óculos.
- `hair.rs`: cada cabelo, de frente e de costas, e o lenço. `accessories.rs`: chapéus, brincos, fones.
- `held.rs`: a folha, a caneca, o confete e a gota de suor.
- `looks.rs`: as opções, e quem usa o quê. Sem escolha do usuário, um papel tem sempre a mesma aparência.
- `look_choices.rs`: o que o usuário pode escolher em cada parte, o que não combina (`clash`), o sorteio e a leitura do arquivo.
- `team_looks.rs`: a aparência escolhida para cada lugar da equipe.
- `neighbours.rs`: quem passa na rua, a pé ou de bicicleta: o mesmo corpo, com outras roupas e cores mais suaves.

## Por que existe
Para uma pose nova ser só alguns pontos e valer para todos, com qualquer corpo, pele, cabelo e roupa.

## Como usar
- As medidas (`Spot`) são em pares de pixels, com fração: `Brush` (`../brush.rs`) as leva ao pixel. As partes são formas lisas
  (`limb`, `blob`, `polygon`), e a luz (`shade`) vem depois: não há grade de letras, a não ser no rosto.
- Cada parte nasce em uma camada vazia e entra com `put_with_edge`, com uma linha do tom da própria cor onde cobre outra. A linha
  escura em volta da pessoa inteira vem no fim (`outline`).
- Os nomes das opções e das cores ficam no `settings.json`: nunca mude o nome de uma. Uma opção nova também precisa do nome na tela
  (`texts/looks.rs`).
- Cabelo, roupa ou acessório novo: um caso na enumeração de `looks.rs` e o desenho dele, de frente e de costas. Ponha-o também em
  alguém de `VARIED`: os testes conferem essas pessoas em todas as poses.

## Regras
- Nenhuma opção depende do papel nem de gênero. Só três coisas não combinam: chapéu com coque ou lenço, brincos com um cabelo que
  cobre as orelhas, e calça ou sapato que somem na cor da cadeira. A calça que o vestido esconde não conta. A cadeira do estilo é julgada nos três estilos, porque o usuário pode trocar de estilo depois. O sorteio, o
  arquivo e a tela usam a mesma regra (`clash`).
- Toda opção oferecida muda alguma coisa no desenho da pessoa. A que não mudaria fica escondida (`shows`) ou apagada (`clash`), e
  um teste confere isso.
- O casaco longo é aberto: a saia é desenhada antes dele, e aparece na abertura.
- A pose diz se cada mão está aberta (`Stance::hands`), e nunca o ângulo do braço: ele muda com a largura do corpo. Só acenar,
  levantar a mão, comemorar e pôr as mãos na cabeça têm mão aberta. Quem segura algo nunca tem.
- O desenho olha para baixo à direita (frente) ou para cima à esquerda (costas). As outras duas direções são o espelho dos
  lugares, e não da imagem: a luz continua vindo da esquerda.
- O que fica sobre o rosto (barba, óculos) entra sem linha em volta: a linha já cobriu os olhos.
- **Tranças e dreads** têm de ser reconhecidos em tamanho real, de frente e de costas: mechas separadas, com a roupa à vista
  entre elas. Trança tem gomos em claro e escuro e a ponta presa; dread é grosso, redondo na ponta e de comprimentos diferentes.
- **Chapéu:** nenhum cabelo sai acima da aba, e abaixo dela o volume continua. Coque e lenço não aceitam chapéu
  (`fits_under_a_hat`): quem os tem fica sem ele.
- Ninguém da rua usa roupa de agente: a roupa diz o papel. A linha em volta deles é clara (`softened`), só os olhos são
  escuros. Por isso o cabelo de um vizinho nunca é `Raven`.
- Quem senta é desenhado em duas partes: o que o assento cobre (`below`) e o corpo. Não há linha escura entre a camisa e a
  calça, nem entre a coxa e a canela: ela corta a pessoa.
- A perna é julgada na imagem composta, com a mesa, o assento e o braço da cadeira por cima: inteira no desenho da pessoa, ela
  já pareceu cortada na tela. `legs_on_the_chair.rs` confere cada pessoa, pose, quadro e estilo: calça entre o assento e o
  sapato, ligada à coxa, nenhum ponto escuro na calça e nenhuma perna sobre o tampo. Todo sapato à vista tem perna e se separa do
  que é escuro atrás dele.
- Digitar e dormir têm duas versões: de costas, na mesa junto à parede, e de frente, na poltrona do orquestrador.
- De costas, o assento fica na frente da canela. Por isso o joelho vai mais longe (`KNEE_FROM_BEHIND`) e os braços ficam
  acima da coxa.
- Toda imagem do escritório tem o mesmo tamanho (128x136) e `anchor` (64, 110). As da rua, 160x176 e (80, 132). Um teste falha se
  um desenho encosta na borda, se uma parte do corpo fica solta ou se quem está de pé muda de altura.
- A bicicleta ainda é do tamanho antigo: `cyclist` a dobra ao juntar as duas.
