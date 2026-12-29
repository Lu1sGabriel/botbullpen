# Exemplo `art_sheet`

## O que é
Grava a arte de `pixel_art` em PNG, para conferir sem abrir a janela, e mede quanto ela custa.

## O que faz
- `cargo run -p botbullpen-desktop --example art_sheet -- <pasta>` grava as imagens `arte-*.png`, de cada estilo. Um
  texto a mais no fim grava só as que têm ele no nome (`gamer-folha`).
- `cargo run -p botbullpen-desktop --example art_sheet --release -- --measure` mostra o tempo e a memória de cada estilo.
- `scenes.rs`: momentos do dia, pedidos ao `office_life` com fatos montados à mão.
- `street_scenes.rs`: o escritório com a rua em volta, de dia e de noite, e todos que passam nela de uma vez, para conferir a
  direção de cada um.
- `scene_painter.rs`: desenha uma `Scene` inteira, com a mesma lista de imagens que a janela segue
  (`pixel_art/composition.rs`).
- `contact_sheets.rs`: quem senta, poses, pessoas, barbas e objetos lado a lado. A folha `postos-de-trabalho` tem a mesa em cada
  estado da tela e todo assento em cada direção, com o chão e a sombra. A `moveis-comuns-e-do-chefe` tem as plantas, a cozinha, as
  mesas, os armários e a sala do chefe, com ela em cada pose.
- `stage.rs`: junta as imagens em pixels da arte, com a cor da hora, e reduz ou amplia para o monitor (`on_a_monitor`). Mistura a
  luz, como a janela (`pixel_art::blended`). Misturar os números de sRGB já escondeu aqui um defeito que a janela mostrava. `png.rs`: grava sem compressão, para não precisar de biblioteca.
- `measures.rs`: as medidas.
- O exemplo `package_files` usa `stage.rs`, `png.rs` e `scene_painter.rs` daqui.

## Por que existe
Um desenho só se julga olhando. Os testes não dizem se alguém parece dormir.

## Regras
- Nada daqui entra no programa.
- As imagens vão para uma pasta que o git ignora, nunca para um commit.
