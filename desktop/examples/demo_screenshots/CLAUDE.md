# Módulo `demo_screenshots`

## O que é
O passeio da demonstração pelas telas, que salva uma imagem de cada uma.

## O que faz
`cargo run -p botbullpen-desktop --example demo -- --screenshots <pasta>` percorre as telas, salva um BMP de cada e
fecha. `--panels <pasta>` faz o mesmo com o painel da pessoa e os pedidos de permissão (`panels.rs`), e no fim conta o
tempo dos quadros de cada passo. `--light`, `--dark`, `--large-team` e `--size 1024x640` escolhem o que aparece.

O passo `permissao-nao-cabe` usa zoom de 1,4: só em 1024x640 o cartão deixa de caber. O `permissao-caso-mais-cheio`
é o contrário: o cartão mais alto que existe, que em 1024x640 sem zoom tem de caber inteiro (use com `--large-team`).

## Por que existe
Para conferir o visual depois de cada mudança sem fotografar a tela do usuário: quem tira a foto é o próprio Bevy, e só
a nossa janela aparece nela.

## Regras
- Nada disto vai para o programa.
- Nenhum pedido é permitido aqui: `panels.rs` nega cada um. Os estados que viriam depois da resposta são mensagens inventadas por este módulo.
- O formato é BMP porque o Bevy foi montado sem os formatos de imagem.
