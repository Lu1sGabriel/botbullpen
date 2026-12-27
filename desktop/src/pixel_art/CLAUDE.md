# Módulo `pixel_art`

## O que é
A arte do escritório: bonecos, móveis, salas, balões, luzes da noite, rua e céu, desenhados no código e entregues como
imagens em memória (`PixelImage`, RGBA). Sem Bevy, sem arquivo e sem biblioteca de imagem.

## O que faz
Cada função pública devolve uma imagem para algo que o `office_life` pede (`person`, `object`, `balloon`, `door`...).
- `palette.rs`: as únicas cores. O desenho diz o material e a luz (`Ink`), nunca a cor.
- `canvas.rs`: onde se desenha: grades de letras, espelho, luz do alto à esquerda, contorno.
- `isometric.rs`: caixas em 2:1. `a` vai para baixo à direita, `b` para baixo à esquerda, `h` para cima.
- `people/`: `stances.rs` são as poses (pontos das juntas), `grids.rs` as cabeças, os cabelos e as roupas, `looks.rs`
  quem usa o quê, e `mod.rs` monta tudo (tem o próprio `CLAUDE.md`).
- `furniture.rs`, `computer.rs`, `rooms.rs`, `balloons.rs`: um arquivo por assunto.
- `night_light.rs`: a luz do abajur e da tela, só para quando está escuro.
- `sky_view.rs`: o céu em camadas, a cidade, e a névoa e as árvores distantes onde o chão acaba.
- `street/`: a rua em volta do prédio (tem o próprio `CLAUDE.md`).
- `composition.rs`: de uma `Scene` à lista ordenada de imagens (`sky_pictures` e `office_pictures`; a da rua é do
  `StreetComposer`): qual, onde, com que luz. Não pinta nada: quem desenha pinta cada `Picture` na primeira vez e guarda.

## Por que existe
Para o escritório ter arte própria, que se revisa no diff, e para trocar pele, cabelo e roupa sem desenhar de novo.

## Como usar
- O pixel `anchor` fica no centro da casa, que na tela é `(16 * (x - y), 8 * (x + y))`. Amplie só por número inteiro.
- As imagens não mudam: faça cada uma uma vez e guarde. Só as que recebem `SkyColors` mudam, e só quando ele muda
  (`Picture::sky_colors`). O nascer e o pôr do sol têm 60 passos: mais do que isso só gasta memória.
- Uma imagem que se repete é posta várias vezes, nunca esticada.
- À noite, multiplique as imagens por `light_in_the_office()`, menos o que dá luz (`glow` e `night_light.rs`), o céu, a
  cidade e os balões.
- A ordem de desenho está só em `composition.rs`. A janela e o exemplo `art_sheet` seguem a mesma lista.

## Regras
- Arte original: nada de personagem, móvel, paleta ou proporção de outro jogo. Nenhum texto na arte.
- A aparência depende só do papel, e a roupa diz qual é: blazer (orquestrador), moletom frio (implementador), cardigã
  quente (revisor). Pessoas variadas, desenhadas com o mesmo cuidado, sem estereótipo.
- Nenhuma roupa da cor da cadeira, e nenhum óculos escuro como os olhos: os dois já sumiram na tela.
- Parede da frente e entre salas tem no máximo 24 px, ou esconde a mesa de trás.
- O sol e a lua ficam sempre acima do que é mais alto na rua. Eles surgem e somem na névoa (`opacity_of_light`): assim um só
  aparece depois que o outro sumiu.
- O vidro das janelas é transparente: atrás dele está a rua de verdade.
- Só o céu e a cidade têm cor fora da paleta, porque elas se misturam com a hora.
- Cores opostas misturadas dão cinza: o azul do dia só chega ao laranja passando por um lilás (`SKIES`). Um teste confere
  cada minuto em que há sol.
- Pose nova: um caso em `Stance::of`. Objeto novo: um caso em `object`, e outro em `every_object`, nos testes.
- Grade com linha de outra largura ou letra sem cor para o programa na compilação de desenvolvimento, e portanto o teste.
- Depois de mudar um desenho, olhe: `cargo run -p botbullpen-desktop --example art_sheet -- <pasta>` grava as imagens, e
  `--release -- --measure` mede o tempo e a memória.
