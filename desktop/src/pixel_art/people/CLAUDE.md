# Módulo `people`

## O que é
Os bonecos do escritório. Cada um é montado de peças: braços e pernas são linhas entre juntas; cabeça, cabelo, roupa e o
que se segura são grades de letras.

## O que faz
- `mod.rs`: `person` monta a imagem, na ordem das peças. `screen_light_on_person` é a luz da tela em quem digita.
- `stances.rs`: cada pose, como alguns pontos.
- `grids.rs`: as grades e os rostos (`Mood`). O significado das letras está no começo do arquivo.
- `looks.rs`: quem usa o quê, só a partir do papel.
- `neighbours.rs`: quem passa na rua, a pé ou de bicicleta: o mesmo corpo, com outras roupas (`Clothes::Casual`), chapéus e
  cores mais suaves.

## Por que existe
Para uma pose nova ser só alguns pontos e valer para todos, com qualquer cabelo, pele e roupa.

## Regras
- As grades olham para baixo à direita (frente) ou para cima à esquerda (costas). As outras duas direções são o espelho,
  e a luz é calculada depois dele.
- O que fica sobre o rosto (barba, óculos) entra por `on_the_face`, sem linha em volta: a linha já cobriu os olhos.
- `Worried`, `Focused` e `Asleep` têm os olhos uma linha mais abaixo. Barba e óculos têm uma grade para eles.
- Ninguém da rua usa roupa de agente: a roupa diz o papel. A linha em volta deles é clara (`softened`), só os olhos são
  escuros. Por isso o cabelo de um vizinho nunca é `Raven`.
- Quem senta é desenhado em duas partes: as pernas que passam por baixo do assento (`below`) e o corpo. O contorno vem no fim,
  em volta do corpo inteiro: não há linha entre a camisa e a calça.
- A perna é julgada na imagem composta, com a mesa, o assento e o braço da cadeira por cima: inteira no desenho da pessoa, ela
  já pareceu cortada na tela. `legs_on_the_chair.rs` confere cada pessoa, pose, quadro e estilo: pelo menos 3 linhas de calça
  entre o assento e o sapato, ligadas à coxa, e nenhum ponto escuro na calça. Todo sapato à vista tem perna e se separa do que é
  escuro atrás dele.
- Digitar e dormir têm duas versões: de costas, na mesa junto à parede, e de frente, na poltrona do orquestrador.
- De costas, o assento fica na frente da canela. Por isso o joelho vai mais longe (`KNEE_FROM_BEHIND`) e os braços ficam
  acima da coxa.
- Toda imagem do escritório tem o mesmo tamanho e `anchor`. Um teste falha se um desenho encosta na borda.
