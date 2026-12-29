# Módulo `demo_screenshots`

## O que é
O passeio da demonstração pelas telas, que salva uma imagem de cada uma.

## O que faz
`cargo run -p botbullpen-desktop --example demo -- --screenshots <pasta>` percorre as telas, salva um BMP de cada e
fecha. `--introduction-pictures <pasta>` faz o mesmo com a introdução (`introduction.rs`), `--panels <pasta>` com o painel da pessoa e os pedidos de permissão (`panels.rs`), e
`--results <pasta>` com o resultado e a correção (`results.rs`). Todos contam o tempo dos quadros de cada passo.
`--light`, `--dark`, `--large-team` e `--size 1024x640` escolhem o que aparece. Sem `--size`, as fotos têm 1280x800: a
demonstração só abre maximizada quando ninguém pede fotos, tamanho ou medida. `--with-result` só abre o painel com o
maior diff e fica parado, para medir o processador.

Com fotos, filme, `--measure` ou `--with-result`, a janela abre sem o foco do Windows e nunca o pede, para não atrapalhar quem
usa o computador. Por isso o "Permitir" aparece desabilitado nas fotos: ele só vale com a janela em foco. Está certo assim.
A medida não muda: o escritório se mexe igual sem o foco. Ele só para com `--stop-in-another-program` ou com outro programa
em tela cheia no mesmo monitor.

Um passo nunca manda `WindowCloseRequested`. No programa, quem pede para fechar no meio do trabalho vê a janela vir para a
frente, e para isso o `winit` aperta a tecla Alt no Windows inteiro (`focus_window`). Os passos que mostram essa pergunta usam
`show_the_question_before_closing`, que só abre o diálogo.

O passo `permissao-nao-cabe` usa zoom de 1,4: só em 1024x640 o cartão deixa de caber. O `permissao-caso-mais-cheio`
é o contrário: o cartão mais alto que existe, que em 1024x640 sem zoom tem de caber inteiro (use com `--large-team`).

Em `results.rs`, a reprovação, a correção recusada e a que funciona são execuções de verdade com os agentes de
demonstração, porque só uma execução cria o `Baseline` de que a correção parte. A recusa vem de um `git add` do trabalho
reprovado, no projeto temporário. Os outros resultados são relatórios inventados, só no estado.

## Por que existe
Para conferir o visual depois de cada mudança sem fotografar a tela do usuário: quem tira a foto é o próprio Bevy, e só
a nossa janela aparece nela.

## Regras
- Nada disto vai para o programa.
- Nenhum pedido é permitido aqui: `panels.rs` e `results.rs` negam cada um. Os estados que viriam depois da resposta são mensagens inventadas por este módulo.
- O formato é BMP porque o Bevy foi montado sem os formatos de imagem.
