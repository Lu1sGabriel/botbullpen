# Módulo `screen`

## O que é
A janela: o Bevy desenha o escritório, e o egui desenha as barras, os diálogos e todos os textos.

## O que faz
- `mod.rs`: `ScreenPlugin`, com os plugins do Bevy, o tema e a ordem de cada quadro.
- `window_rules.rs`: o que não desenha: lê a execução, acompanha o foco, aplica o que o usuário fez (`UserAction`) e
  fecha o programa. Os testes (`tests.rs`) rodam estes sistemas sem janela.
- `theme.rs`: cores, espaços, raios, durações e fontes dos dois temas.
- `top_bar.rs`, `request_bar.rs`, `notice_strip.rs`: as barras e a faixa de avisos. A faixa também conta por que uma
  execução acabou antes de qualquer trabalho, só até existir o painel do resultado (`reason_of_an_early_end`).
- `office_people.rs`: quem está no escritório e o que se mostra de cada um (`people`), e a área que recebe o clique, o
  teclado, a dica e o leitor de tela (`person_area`). Não sabe como uma mesa é desenhada.
- `office_scene.rs`: o desenho de hoje. `office_layout.rs` diz onde fica cada mesa, e `office_shapes.rs` tem as
  formas, em uma malha só do Bevy. Os três serão trocados pelo escritório em pixel art.
- `dialogs.rs`: o aviso da primeira execução e o fechamento durante uma execução.
- `agent_text.rs`: o único desenho de um texto de fora.
- `drawn_screen.rs`: só dos testes. Desenha uma parte da tela sem janela e diz onde ficou cada texto e cada botão.

## Por que existe
Para tudo que depende do Bevy e do egui ficar aqui, e as regras ficarem em módulos que se testam sem janela.

## Regras
- Uma função de desenho lê o estado e devolve `UserAction`. Só `apply_actions` muda o estado por causa do usuário. A
  exceção é o texto do pedido, que o campo edita direto.
- Regra que dá para testar vai para `office_state`, ou para um módulo sem desenho, não para uma função de desenho.
- Texto de fora só chega aqui como `CleanText`, e passa por `drawable` antes de ser desenhado: o que a fonte não tem
  vira código. Texto comprido vai para `agent_text` em partes, só as que aparecem.
- Cor, espaço, raio e duração novos entram em `theme.rs`. Uma cor de texto entra também no teste de contraste. O
  âmbar (`attention`) é só do que espera pelo usuário.
- Estado nunca só pela cor: tem ícone e texto. Área clicável é um widget do egui, com `widget_info`, para o teclado e
  o leitor de tela.
- Em uma barra, o que não pode sumir é posto primeiro, e o texto que pode ser cortado fica com o resto. Na de cima, a
  ordem é da direita para a esquerda, e o projeto é o último.
- Um diálogo só sai com Esc ou com um botão. Um clique fora pode ser o segundo de um clique duplo.
- O que aparece em uma faixa ou barra tem altura máxima e rola: o escritório e o pedido sempre têm o espaço deles.
- Quem fecha a janela durante uma execução tem de ver a pergunta: `bring_to_front` traz a janela para a frente, também
  se estiver minimizada ou coberta.
- Um evento nunca é impresso nem registrado. O `LogPlugin` só mostra erros, e só na compilação de desenvolvimento: os
  avisos do Bevy trazem as teclas digitadas. No programa final ele fica desligado.

### Trocar o desenho do escritório
- `mod.rs` chama só `office_scene::office`, com o `Ui` do espaço que as barras deixam, e `office_shapes::add_drawing`. As
  barras não conhecem nenhum dos dois.
- Um desenho novo pede as pessoas a `people`, decide o lugar de cada uma e o dá a `person_area`. A resposta diz se há
  foco ou mouse em cima, e o desenho precisa mostrar os dois.
- As posições são as do egui. `show_drawing` mostra a conversão para as do Bevy, com o zoom do egui.
- O que se mexe sozinho precisa de quadros. Hoje a janela em repouso quase não desenha: um desenho animado tem de
  escolher o próprio ritmo, e parar com "menos movimento" ou sem foco.

### Quadros
- A janela só desenha quando algo acontece. Quem muda o estado depois do desenho pede outro quadro
  (`RequestRedraw`). O cursor de texto não pisca, porque manteria a janela desenhando.
- Um quadro lê até 128 eventos da execução. Se chegou ao limite, pede outro.
- `request_repaint_after` do egui faz a janela desenhar sem parar até o tempo passar: só para esperas curtas.
- Enquanto o programa espera para fechar, há um quadro por segundo, para a oferta de "Fechar mesmo assim" aparecer.

### Pedidos de permissão
- `follow_visibility` já chama `requests_hidden` e `requests_visible_again` pelo foco, pela janela minimizada e
  pelos diálogos. O cartão só acrescenta `request_shown` e os eventos do ponteiro.
- Uma perda de foco conta mesmo que a janela já esteja em foco de novo no mesmo quadro: sem foco ela pode não
  desenhar nenhum.

### Limites das bibliotecas
- `SystemParam`, `QueryData` e `Bundle` derivados geram `unsafe`, que o projeto proíbe. Use parâmetros soltos ou
  tuplas. `Resource`, `Component` e `Message` podem ser derivados.
- O `EventLoopProxyWrapper` não é `Clone`: clone o que está dentro.
- O Bevy não avisa que a janela foi minimizada, e no Windows não dá para saber que outra a cobriu.
