# BotBullpen: desenho da rua em volta do escritório

Data: 26/12/2026. Situação: **composição 1 (horizonte) aprovada depois do estudo**. O que está marcado com
**(proposta)** foi definido aqui e pode ser trocado.

Muda o [desenho do escritório em pixel art](2026-12-26-botbullpen-pixel-office-design.md): o escritório deixa de flutuar
no céu e passa a ficar em uma esquina. O resto daquele desenho continua valendo.

## O que o usuário pediu

- O escritório em uma rua bem feita, e não voando no céu.
- Mínimos detalhes certos: cada coisa virada para o lado em que anda, nada cortado, nada que pareça uma mancha.
- Vida e variedade, sem disputar a atenção com os agentes.

## A cena

- **Horizonte:** o chão vai até uma linha 30 px acima da casa (0, 0). Nela há uma fila de árvores, na névoa, e atrás o
  céu e a cidade de antes. Pelas janelas se vê o que está mesmo atrás delas.
- **Esquina:** o escritório fica no lote da esquina, sobre um degrau de 5 px, com calçada, meio-fio, rampas, faixas de
  pedestres e duas ruas. Do outro lado há uma praça com fonte, uma quadra com estacionamento e, no canto, um jardim.
- **Vizinhos:** casas e lojas térreas, sempre mais baixas que as paredes do escritório. Nenhuma toca o sol nem a lua: os
  dois ficam acima delas, e aparecem e somem aos poucos perto do nascer e do pôr do sol.
- **Noite:** postes, janelas dos vizinhos, que acendem uma a uma, faróis, e a luz do escritório na calçada.
- **Nada de fora parece agente ou estado:** cores mais claras e sem contraste, sem balão, placa, nome ou texto. Nenhuma
  marca.

## Quem passa

Dois ritmos que se alternam: um veículo (carro, táxi, van, ônibus ou bicicleta) a cada 40 segundos, e alguém a pé, às vezes
com o cachorro, a cada 80. Um gato fica sentado.

- Mão direita, como no Brasil. Cada faixa tem um sentido só, e o veículo cabe nela com folga dos dois lados.
- O pedestre anda na calçada e atravessa na faixa, sempre longe da hora de um veículo. Nenhum caminho passa por sebe, árvore, poste ou carro.
- Uma passagem depende só da hora e da planta da rua: a mesma hora dá a mesma imagem.
- Só pede quadros enquanto aparece na janela. Antes disso o programa dorme até a hora em que ela entra.
- "Menos movimento", janela minimizada ou escondida: ninguém passa. O que é parado continua lá.
- **Processador:** até 5% de um núcleo parado e 15% em uma execução, medidos em ciclos.
- **Memória:** até 11 MB privados a mais que sem a rua, em 1920x1080. Nenhuma imagem fica guardada duas vezes, e o que sai da
  janela é solto e pintado de novo quando volta.

## O escritório que cresce

A rua acompanha o prédio: com uma sala nova, a esquina vai para mais longe. A rua nova aparece por cima da antiga em seis
passos, em meio segundo. Com "menos movimento", troca de uma vez.

## A planta da rua é dado

`StreetPlan` nasce do contorno do prédio e tem a lista de lotes, as calçadas, as faixas de carro e os caminhos de
pedestre. O desenho e quem passa leem dela; nenhum dos dois sabe onde fica o escritório. Não há estado global: cada
planta é um valor. O contorno vem de uma função só (`building_outline`), que será trocada pela do prédio quando ele
tiver a sua.

## Peças

```text
desktop/src/
  office_life/
    street_plan.rs   lotes, calçadas, faixas e caminhos, a partir do contorno do prédio
    street_life.rs   quem passa em cada momento, e quando o próximo quadro é preciso
  pixel_art/
    street/          chão, plantas, vizinhos, veículos, luzes, e a lista ordenada de imagens
    people/          mais as pessoas de fora, com o mesmo desenho dos agentes e cores mais suaves
```

- O chão é uma função do lugar. É pintado em pedaços de 256 px, só os que aparecem.
- A ordem do que está em pé sai da área que cada coisa ocupa no chão.
- `OfficeView` diz que parte da rua se vê. `living_office` junta o próximo quadro da rua ao da cena.

## A janela pequena

Em 1024x640 a janela abre com calçada e rua à vista. A sobra de altura vai para baixo do prédio, e o que não cabe rola um
pouco além dele. As placas de nome continuam com o tamanho de leitura.

## Fora desta etapa

Vários escritórios, chuva, estações do ano, som e clique em algo da rua.

## Testes

Direção de cada um contra o desenho; faixa pelo sentido; folga na faixa; nenhum caminho por dentro de algo; ordem de
desenho; toda equipe até 10 papéis; de dia e de noite; nenhum buraco nas bordas, de 1024x640 a 3840x2160 e em janela bem
larga; mesma imagem para o mesmo momento; nada se mexe quando não pode; altura dos vizinhos; sol e lua livres.
