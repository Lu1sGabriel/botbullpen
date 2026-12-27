# BotBullpen: desenho do escritório em pixel art

Data: 26/12/2026. Situação: **direção pedida pelo usuário em 26/12/2026**, que deixou os detalhes a critério de
quem implementa ("pode seguir com suas recomendações"). O que está marcado com **(proposta)** foi definido aqui e
pode ser trocado.

Muda o [desenho da interface](2026-12-25-botbullpen-interface-design.md): os bonecos, que eram da etapa 3, entram
agora, e as mesas em forma de cartão saem. As regras de segurança, os painéis e os textos daquele desenho continuam
valendo.

## O que o usuário pediu

- Estilo de videogame em pixel art, no espírito do Habbo Hotel, e não uma "interface séria".
- Ver os agentes literalmente trabalhando, como uma pessoa digitando no computador.
- Agentes andando de um lado para o outro: um termina e leva o trabalho ao revisor.
- O sol no fundo do escritório, passando até virar noite, conforme a hora de verdade.
- Um implementador novo faz surgir uma sala nova.

## Arte original

O Habbo é referência de clima (escritório isométrico, bonecos simpáticos), não fonte. Nenhum personagem, móvel,
paleta, fonte, logotipo ou tela dele, ou de outro jogo, é copiado ou imitado de perto. Proporções, rostos, móveis e
cores são nossos.

## A cena

Visão isométrica 2:1, pixels nítidos, ampliação só por números inteiros.

- **Fundo:** paredes baixas com janelas grandes. Por elas se vê o céu, o sol ou a lua, nuvens e uma cidade ao longe.
- **Salas:** a do orquestrador, uma para cada implementador e a da revisão, com uma mesa por revisor, ligadas por um
  corredor. Cada sala tem mesa, computador, cadeira e um ou dois objetos que a diferenciam (planta, estante, quadro,
  café).
- **Bonecos:** um por papel, com cabelo, pele e roupa diferentes. A cor da roupa diz o papel, junto com a plaquinha
  de nome.
- **Plaquinha:** nome, agente, modelo e estado, com texto e ícone. É escrita pelo egui, para ter acento e contraste.
  Exceção: com o limite esgotado, o modelo fica só na dica do mouse e no leitor de tela, e dá o lugar à renovação e ao
  "Trocar".
  A sala é uma área de clique e de foco do teclado, com nome para leitor de tela.

### O que cada estado mostra

| Estado | Boneco |
|---|---|
| Esperando | na sala, parado ou tomando café; de vez em quando olha pela janela |
| Trabalhando | sentado, digitando; a tela do computador pisca com linhas |
| Trabalhando, lendo ou procurando | sentado, com uma folha na mão **(proposta)** |
| Precisa de você | de pé, mão levantada, balão com `!`; a sala fica em destaque |
| Terminou | entrega a folha a quem vem depois e descansa na cadeira |
| Falhou | mão na cabeça, fumaça no computador, balão com `x` |
| Parado | sentado, computador desligado |
| Limite de 5 horas | dormindo na mesa, `z z z`, com o horário de volta |
| Limite semanal | sala com a porta fechada e cadeado, com a data |

### Quem anda, e quando

| Acontecimento | Movimento |
|---|---|
| O orquestrador termina | leva uma folha ao primeiro implementador e volta |
| Um implementador termina | leva a folha ao próximo implementador; o último, à sala da revisão |
| Um revisor reprova, no fim da execução | leva a folha de volta ao último implementador |
| Aprovado | quem participou comemora |
| Implementador ou revisor novo na equipe | a sala nova é montada peça por peça, e o boneco chega pela calçada quando o trabalho dele começa |
| Implementador ou revisor removido | o boneco sai, e a sala é desmontada |

**A cena nunca mente.** O estado verdadeiro é o da plaquinha, que muda na hora. O andar é enfeite: se o próximo agente
começar antes de a folha chegar, ele já aparece trabalhando, e o carteiro acelera ou desaparece. Nada da cena decide,
atrasa ou esconde um pedido de permissão. A execução nunca espera uma animação. "Comemora" só com `Approved`.

### Dia e noite

- Usa a hora do computador, no fuso dele. Sol das 6h às 18h e lua das 18h às 6h, em arco, com amanhecer e entardecer
  de cerca de uma hora **(proposta)**. Não usa a localização do usuário.
- De noite, o céu tem estrelas, as janelas da cidade acendem e as luminárias das mesas também.
- O tema claro ou escuro muda só as barras e os painéis. O céu segue a hora.

## As barras e os painéis

Mesma função e mesmos textos, com cara de jogo: bordas grossas em degraus de pixel, cantos retos, botões com relevo
que afundam ao clicar, cores quentes. A letra continua a do egui, porque pedidos, diff e críticas precisam ser lidos
sem esforço. Contraste mínimo de 4,5 e foco visível, como antes. O cartão de permissão fica o mais sóbrio de todos:
nada pisca nem se mexe em volta dele.

## Construção

### Como a arte é feita

| Caminho | A favor | Contra | Decisão |
|---|---|---|---|
| Desenhada no código: grades de pixels e uma paleta, que viram imagens ao abrir | Nenhuma biblioteca ou feature nova, revisável no diff, roupas e cabelos por troca de cor, sem dúvida de autoria | Desenhar é mais trabalhoso | **Escolhido** |
| Arquivos PNG | Editáveis em um programa de desenho | Pede a feature `png` do Bevy e alguém que desenhe | Para depois, se o usuário quiser um artista |
| Pacote de arte pronto | Rápido | Licença, e a cara de outro jogo | Recusado |

### Peças

```text
desktop/src/
  office_life/    lógica pura, sem Bevy: planta das salas, caminhos, o que cada boneco faz, hora do céu
  pixel_art/      paleta, bonecos, móveis, salas e céu, como imagens em memória
  screen/         office_scene desenha com o Bevy o que office_life decide; theme tem a pele de jogo
```

- `office_life` recebe os estados do `OfficeState` e a hora, e devolve o que desenhar. Assim, "o implementador
  termina e leva a folha" é testado sem janela.
- A ordem de desenho sai da posição na grade: quem está na frente cobre quem está atrás.

### Gasto de processador

Um programa aberto o dia todo não pode gastar à toa:
- Durante uma execução, um andar ou uma montagem: até 12 quadros por segundo, o ritmo próprio de pixel art.
- Parado: um quadro a cada poucos segundos, para piscar, respirar e mover o céu.
- Minimizado: nenhuma animação.
- Sem o foco: igual, porque o escritório pode estar no segundo monitor. O usuário pode escolher parar (27/12/2026).
- Coberto por um jogo ou filme em tela cheia no mesmo monitor: no máximo um quadro por segundo (27/12/2026).
- "Menos movimento": poses paradas, sem andar nem piscar. O céu muda uma vez por minuto.

## O que não muda

As regras do pedido de permissão, "Aprovado" sempre com as listas, a janela que nunca trava, o fechamento que espera
os agentes e o texto de agente que nunca se passa por texto do programa.

## Fora desta etapa

Som, móveis escolhidos pelo usuário, editor de bonecos, conversa entre bonecos, vários escritórios.

## Testes

- Automáticos: a pose de cada estado; quem anda em cada acontecimento; nenhum caminho atravessa móvel ou parede; a
  cena com até 10 papéis; posição do sol e da lua por hora; ordem de desenho; "menos movimento" sem quadro extra;
  toda grade de pixels com a largura certa e só com cores da paleta.
- À mão: capturas de cada estado, de manhã, à tarde, no entardecer e à noite; uso do processador parado e em execução.
