# Módulo `street`

## O que é
A rua em volta do escritório: o chão, as plantas, os postes, as casas dos vizinhos, os carros e a luz da noite. Só o desenho.
Quem passa e onde cada lote fica vêm do `office_life` (`street_life.rs` e `street_plan.rs`).

## O que faz
- `mod.rs`: `StreetComposer` transforma uma `StreetScene` em duas listas de imagens, a de trás e a da frente do escritório.
  `StreetPicture` é o nome de cada imagem.
- `painter.rs`: o que uma rua põe nas duas listas: cada imagem com o lugar, a luz da hora e o quanto aparece.
- `shadows.rs`: a sombra do escritório e das casas, e o que fica dentro dela.
- `arrangement.rs`: o que fica em pé e onde, contado dos lotes, das ruas e das calçadas. Também diz quem é desenhado antes.
- `ground.rs`: o chão como uma função do lugar. Cada pedaço é pintado sozinho, e dois pedaços vizinhos sempre combinam.
- `vehicles.rs`, `animals.rs`, `plants.rs`, `furniture.rs`, `houses.rs`: um arquivo por assunto.
- `lights.rs`: a luz do poste, dos faróis e do escritório no chão. A do escritório tem a cor do estilo escolhido.
- `voxels.rs`: como um modelo de cubos vira imagem, com a face, a luz e a direção certas.
- `tests.rs`: o que vale para todo tamanho de escritório.

## Por que existe
Para o escritório ficar em um lugar, e não solto no céu, sem ninguém de fora parecer um agente ou contar algo da execução.

## Regras
- Um lugar novo é contado de um lote, uma rua ou uma calçada do `StreetPlan`, nunca de um número da tela. Assim a rua
  acompanha a equipe, e outro prédio pode ocupar outro lote.
- Um modelo olha para a frente dele (`turned`). Farol, porta e roda ficam certos nas quatro direções.
- Nada passa de `HIGHEST_OF_THE_STREET` acima da linha do chão: o sol e a lua ficam sempre acima disso.
- As linhas de quem anda (perto do meio-fio), a de quem chega ao escritório (perto do prédio) e as faixas dos carros ficam
  livres. Um teste percorre todas.
- Quem chega ou vai embora é desenhado aqui, na ordem do que há na rua, e nunca na lista do escritório. O pé fica no piso,
  nos degraus ou na calçada, conforme o lugar (`place_of_somebody`), e o clique usa a mesma conta.
- Quem vai embora por uma rua some aos poucos na névoa (`clearness`), e nunca passa da linha do chão (`HORIZON`).
- A altura de uma árvore (`Tree::height`) decide onde ela pode ficar. Um teste a compara com o desenho.
- O que dá luz tem uma segunda imagem, sem as cores da hora. Ela só entra com pouca luz do dia (`LIGHTS_ON`).
- **Memória:** só fica guardado o que aparece na janela, e os quatro quadros de quem passa. O resto é pintado de novo quando
  volta. Uma imagem que muda com o tempo entra em `in_any_frame`, ou a janela a pinta em todo quadro.
- A luz do escritório só sai do corredor e da parte de todos (`lit_part`). A sala livre na ponta de cada lado está escura.
- Cada luz ou opacidade diferente pede um quadrado novo na placa. O que muda com o lugar (a névoa e a luz ao lado do
  escritório) muda em poucos níveis (`part_in_levels`), ou quem anda ganharia um quadrado por quadro.
- Da porta até a rua o caminho fica livre e reto, na largura da porta. Um teste confere em todo tamanho de prédio.
- Descobrir o que está em volta de um prédio, e pôr em ordem, demora mais que um quadro. `StreetComposer` guarda o que está
  perto da vista, em ordem, até o prédio mudar ou a tela rolar 256 pares de pixels da arte. A rua inteira de uma equipe de 100 tem
  milhares de árvores.
- Casas, postes e árvores vão até a névoa, qualquer que seja o tamanho do prédio: nenhum número fixo de cada um.
- Quando a esquina muda, o que havia onde agora é escritório some na hora. O resto da rua antiga some aos poucos.
- Um desenho novo de carro, pelo ou vizinho entra na lista dele e passa sozinho: um teste confere que todos passam.
- Nenhum texto, marca ou placa que se leia. Cores mais suaves que as do escritório.
- Depois de mudar um desenho, olhe as imagens `arte-rua-*` do exemplo `art_sheet`.
