# Módulo `demo_screenshots`

## O que é
O passeio da demonstração pelas telas, que salva uma imagem de cada uma.

## O que faz
`cargo run -p botbullpen-desktop --example demo -- --screenshots <pasta>` percorre as telas, salva um BMP de cada e
fecha. `--light`, `--dark`, `--large-team` e `--size 1024x640` escolhem o que aparece.

## Por que existe
Para conferir o visual depois de cada mudança sem fotografar a tela do usuário: quem tira a foto é o próprio Bevy, e só
a nossa janela aparece nela.

## Regras
- Nada disto vai para o programa.
- Nenhum pedido é permitido aqui. Os estados que viriam depois da resposta são mensagens inventadas por este módulo.
- O formato é BMP porque o Bevy foi montado sem os formatos de imagem.
