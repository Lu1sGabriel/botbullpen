# Módulo `pixel_art`

## O que é
A arte do escritório: bonecos, móveis, salas, balões, luzes da noite, rua e céu, desenhados no código e entregues como
imagens em memória (`PixelImage`, RGBA). Sem Bevy, sem arquivo e sem biblioteca de imagem.

## O que faz
`office_pictures(&Scene, OfficeStyle)` diz o que desenhar, e `Picture::paint(style)` faz cada imagem. Há três estilos
(`office_style.rs`): startup (o padrão), corporativo e gamer. O estilo muda só o desenho.
- `palette.rs`: as únicas cores. O desenho diz o material e a luz (`Ink`), nunca a cor.
- `canvas.rs`: onde se desenha: grades de letras, espelho, luz do alto à esquerda, contorno.
- `isometric.rs`: caixas em 2:1. `a` vai para baixo à direita, `b` para baixo à esquerda, `h` para cima.
- `brush.rs`: formas lisas em 64x32 (membros, manchas, linhas) e a luz delas. As medidas são em pares, com fração.
- `people/`: as pessoas, em camadas: corpo, roupa, rosto, cabelo e acessório (tem o próprio `CLAUDE.md`).
- `shapes.rs`: o que os móveis têm em comum: caixas, contorno, peças redondas (`paint_turned`, `paint_ball`) e peças que
  viram para os quatro lados (`Turn`).
- `furniture.rs`: o que ocupa uma casa, e `object`, que conhece o desenho de tudo. Os desenhos têm um arquivo por assunto:
  `desks.rs`, `seats.rs`, `contents_of_the_screens.rs` (o que aparece nos monitores), `kitchen.rs`, `tables.rs`,
  `standing_board.rs`, `plants.rs`, `storage_furniture.rs`, `standing_lights.rs`, `bicycle_and_printer.rs`,
  `leisure_furniture.rs`, `executive_furniture.rs` (a sala do chefe), `rugs.rs` (os tapetes) e `wall_decorations.rs`.
- `furniture_tests.rs`: as regras de todo móvel do tamanho novo: dentro das casas dele e com os pés no chão.
- O prédio: `floors.rs` (pisos, carpetes, gramado, tapete da entrada e a base baixa), `back_walls.rs` (paredes do fundo e
  janelas), `partitions_and_doors.rs` (paredes baixas, portas e a entrada) e `shell.rs` (o que eles têm em comum: de quem é a
  sala e as cores dela). `wall_decorations.rs` é o que fica pendurado, com as lâmpadas do teto.
- `building_tests.rs`: as regras do prédio: partes que se encontram sem fresta, e lâmpada que não apaga a cor do piso.
- `floor_lights.rs`: o sol, a luz das lâmpadas e a sombra no chão.
- `balloons.rs` e `signs.rs`: o que conta um estado, igual em todo estilo.
- `style_sample.rs`: a miniatura de cada estilo, para as configurações. `portraits.rs`: uma pessoa sozinha, e o detalhe de cada
  opção, para a tela da aparência.
- `picture.rs`: `Picture`, o nome de cada imagem, `paint_for`, que a faz para uma equipe com aquelas aparências, e `paint`, para quem
  não escolheu nada.
- `drawing_order.rs`: o que fica atrás do quê.
- `table_ahead.rs`: até onde o tampo de uma mesa cobre quem senta de costas nela.
- `enlarged_pixels.rs`: uma figura sobre a outra como a placa de vídeo faz (`blended`), e a mistura de cores de quem monta a
  figura na memória, onde um pixel da arte não é um número inteiro de pixels do monitor. O escritório da janela faz a mesma
  conta na placa de vídeo. `at_half_the_size` reduz uma figura nova para o tamanho 1, onde cada pixel do monitor tem quatro da
  arte: a média do que está desenhado neles.
- `program_icon.rs`: o ícone do programa, com uma grade para cada tamanho pequeno. Reduzir um grande borraria os olhos. Em um
  tamanho entre dois, o menor fica no meio.
- `sky_view.rs`: o céu em camadas, a cidade, e a névoa e as árvores distantes onde o chão acaba.
- `street/`: a rua em volta do prédio (tem o próprio `CLAUDE.md`).
- `composition/`: de uma `Scene` à lista ordenada de imagens (`sky_pictures` e `office_pictures`; a da rua é do
  `StreetComposer`, também com quem está na calçada): qual, onde, com que luz. Não pinta nada: quem desenha pinta cada
  `Picture` na primeira vez e guarda. `OfficeDrawing` guarda a última lista e só a refaz quando algo muda. Ela só tem o que pode aparecer em `SeenPart`: ordenar o escritório inteiro de 50+50 pessoas levava
  843 ms. O contorno do prédio e a entrada, para a rua, são do `building_outline` (`office_life`). `floor_and_walls.rs` é
  o que fica plano, `low_walls.rs` as paredes baixas e as portas, `furniture_and_people.rs` os móveis e as pessoas, `sky.rs` o céu.

## Por que existe
Para o escritório ter arte própria, que se revisa no diff, e para trocar pele, cabelo e roupa sem desenhar de novo.

## Como usar
- **Um desenho novo tem 64x32 pixels em cada casa do chão.** Os lugares (`PlacedPicture::at`, `SeenPart`, a rua, o
  horizonte) são contados em pares de pixels (`PAIR`), nunca em um só: a casa tem 32x16 pares. Assim quem anda sempre anda
  um número par de pixels, e não treme onde o pixel da arte não é um número inteiro de pixels do monitor.
- **Alguns desenhos ainda são do tamanho antigo**, com a metade dos pixels em cada lado: o prédio, a rua, os jogos, a árvore, a
  cabine e o que fica na parede. Quem diz isso é só `Picture::is_still_of_the_old_size`, e `paint` anota em `PixelImage::enlarged`. A imagem
  continua pequena na memória: o quadrado dela é que é posto com o dobro do tamanho. Dobrar os pixels na memória custaria quatro
  vezes mais.
- Para redesenhar uma figura em 2x: desenhe com o dobro dos pixels, com a âncora no pixel novo, e tire a figura daquela função. As
  outras não mudam, e as duas ficam lado a lado. Com a última, a função e o campo `enlarged` saem.
- No tamanho novo o contorno tem um pixel e fica em cada peça, não só em volta do conjunto (`add_outlined`). Canto redondo é
  `paint_round_box`, almofada é `add_cushion`, e sombra é `paint_soft_shadow`, com a borda mais fraca que o meio.
- `paint_soft_shadow` é para uma imagem posta sobre outra: ela troca o pixel por um que deixa ver o de baixo. Em uma mesa da
  mesma imagem isso abriria um buraco no tampo. Ali a sombra é `darken_below`, que escurece a cor que já está lá.
- Os lugares que os bonecos usam (`DESK_HEIGHT`, `SEAT_HEIGHT`, `HALF_SEAT`) continuam em pares. Dentro do desenho eles são
  multiplicados por `PAIR`.
- O que dá luz é desenhado depois do objeto. Por isso o que fica na frente de uma tela, como a torre do gamer ou a fumaça, entra
  por `Art::put_before`, que apaga a luz atrás dele.
- O pixel `anchor` fica no centro da casa, que na tela é `(16 * (x - y), 8 * (x + y))`, em pares. Quem junta imagens usa
  `PixelImage::size`, `corner_at` e `pixels_at`, que já contam o tamanho antigo.
- As imagens não mudam: faça cada uma uma vez e guarde. Só as que recebem `SkyColors` mudam, e só quando ele muda
  (`Picture::sky_colors`). O nascer e o pôr do sol têm 60 passos: mais do que isso só gasta memória.
- Uma imagem que se repete é posta várias vezes, nunca esticada. O desenho de um piso continua de uma parte para a outra: a
  parte recebe onde começa nele (`phase`), e ele recomeça a cada 6 casas.
- O piso ocupa quase toda a tela, então é calmo: junta fina e poucos detalhes, com uma cor perto da dele.
- À noite, multiplique as imagens por `light_in_the_office()`, menos o que dá luz (`Picture::LightOf`, `LightOnTheFloor`; o de uma sala vazia está apagado), o céu, a
  cidade e os balões.
- **A luz de uma lâmpada no piso é um número que multiplica a cor dele** (`Lighting::BelowALamp`), e por isso o tapete continua
  roxo e a madeira, marrom. `LightOnTheFloor` por cima só diz onde está cada lâmpada, e é fraca: uma camada clara e
  forte sobre um piso escuro deixa tudo do mesmo cinza, porque a placa de vídeo mistura luz, e não os números de sRGB.
  Um tapete azul continua azul e um verde, verde, nos três estilos, de dia e de noite: um teste compara o tom de cada
  tapete. Luz amarela apaga o azul primeiro, então a da lâmpada quente é quase branca.
- A ordem de desenho está só em `composition/` e `drawing_order.rs`. A janela e o exemplo `art_sheet` seguem a mesma lista.

## Regras
- Arte original: nada de personagem, móvel, paleta ou proporção de outro jogo. Nenhum texto na arte.
- A aparência depende só do papel, e a roupa diz qual é: blazer (orquestrador), moletom frio (implementador), cardigã
  quente (revisor). Pessoas variadas, desenhadas com o mesmo cuidado, sem estereótipo.
- Quem senta tem o quadril no assento, os dois pés no chão e as duas pernas ligadas ao corpo, abaixo da camisa. A cadeira vira
  com a pessoa. Os testes de `people` conferem cada pose, quadro e direção.
- Quem senta de costas numa mesa tem as pernas debaixo dela: elas e o assento vêm antes da mesa, e o corpo sem as pernas depois
  (`PartOfThePerson::OverATable`). O pé da mesa fica mais longe que a coxa e o assento: o que o tampo não cobre é desenhado de
  novo depois dela (`TableAhead`). Cada mesa diz onde o tampo acaba, com as medidas do próprio desenho (`end_of_the_long_table`,
  `end_of_the_round_table`, `end_of_the_executive_desk`), e um teste confere.
- Móvel pode cobrir as pernas de quem está de pé, nunca a cabeça: um teste confere cada casa onde alguém fica.
- Móvel comprido declara o chão que ocupa (`Footprint`): um número só de profundidade não basta.
- As janelas são vazias: o que está atrás é desenhado antes, por outro módulo. Nada do prédio passa da borda do piso,
  a não ser a espessura das paredes do fundo: ela tem a própria base nas duas pontas (`Picture::FootOfAWall`).
- A base do prédio entra um pixel no chão da rua. A rua pode ter degraus maiores que os da base, e a terra que está debaixo
  do prédio apareceria entre eles.
- A cor da parede diz de quem é a sala, em todo estilo. A do orquestrador é a única com ouro e madeira nobre.
- O braço da cadeira é curto e fica ao lado do quadril: comprido, cobre a coxa de quem está de costas.
- Nenhuma roupa da cor da cadeira (um teste mede a calça contra o assento), e nenhum óculos escuro como os
  olhos: os dois já sumiram na tela.
- Sala sem ninguém recebe menos luz (`Lighting::OfAnEmptyRoom`), de dia também. As lâmpadas, os tubos e
  os letreiros dela (`Picture::LightOf`) ficam apagados: recebem a mesma luz que o resto da sala.
- Parede da frente e entre salas tem no máximo 24 pares de pixels, ou esconde a mesa de trás. Onde ela acaba e nada continua, um
  poste a fecha (`EndOfALowWall::Post`), e o pé da mesa de trás não aparece pela metade.
- O sol e a lua ficam sempre acima do que é mais alto na rua. Eles surgem e somem na névoa (`opacity_of_light`): assim um só
  aparece depois que o outro sumiu.
- Só o céu e a cidade têm cor fora da paleta, porque elas se misturam com a hora.
- Cores opostas misturadas dão cinza: o azul do dia só chega ao laranja passando por um lilás (`SKIES`). Um teste confere
  cada minuto em que há sol.
- Balão novo: um caso em `Balloon` (e em `Balloon::ALL`) e um sinal em `balloons.rs`, com até 11 pares de largura. Nenhum tem palavra.
- Pose nova: um caso em `Stance::of`. Objeto novo: um caso em `object`, com os três estilos, e outro em
  `every_object`, nos testes. Estilo novo: um caso em `OfficeStyle::ALL`, e o compilador mostra o que falta.
- Grade com linha de outra largura ou letra sem cor para o programa na compilação de desenvolvimento, e portanto o teste.
- Depois de mudar um desenho, olhe: `cargo run -p botbullpen-desktop --example art_sheet -- <pasta>` grava as imagens, e
  `--release -- --measure` mede o tempo e a memória.
