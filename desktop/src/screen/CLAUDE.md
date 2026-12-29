# Módulo `screen`

## O que é
A janela: o Bevy desenha o escritório vivo, uma imagem em cada quadrado, e o egui desenha as barras, os diálogos, as
placas e todos os textos.

## O que faz
- `mod.rs`: `ScreenPlugin`, com os plugins do Bevy, o tema e a ordem de cada quadro.
- `render_settings.rs`: como o Bevy usa a placa de vídeo e as threads, com pouca memória.
- `window_rules.rs`: o que não desenha: lê a execução, acompanha o foco, aplica o que o usuário fez (`UserAction`) e
  fecha o programa. Os testes (`tests.rs`) rodam estes sistemas sem janela.
- `window_size.rs`: como a janela abre (maximizada, sem aparecer pequena antes) e a tela cheia.
- `escape_key.rs`: o que Esc faz com o painel, e para onde o foco do teclado vai depois.
- `window_icon.rs`: o ícone da janela, no tamanho exato da barra de título e da barra de tarefas em cada escala.
- `theme.rs`: cores, espaços, durações e fontes dos dois temas.
- `lettering.rs`: qual fonte e qual tamanho cada texto tem: o que se lê (`reading_font`), um nome (`name_font`) e o título de um
  painel (`title_font`). Também monta a lista de fontes do egui, com os dois arquivos de `desktop/fonts/`.
- `top_bar.rs`, `request_bar.rs`, `notice_strip.rs`: as barras e a faixa de avisos. A barra do pedido também é onde se
  prepara uma correção e onde fica "Ver resultado", a volta ao resultado que foi fechado.
- `living_office.rs`: guarda o `OfficeLife`, dá a ele os fatos, a hora e se a janela está minimizada, procura uma tela cheia por
  cima dela, e marca o despertador para o próximo quadro. `TimeOfDay` é a hora do céu, que a demonstração troca.
- `frame_alarm.rs`: o despertador: uma thread que dorme até a hora do próximo quadro e acorda a janela uma vez. A hora é a
  primeira entre a da cena e a de "Permitir" poder ser liberado (`set_the_alarm`).
- `when_to_animate.rs`: se o escritório se mexe (`animation`) e o que é uma tela cheia que cobre o monitor (`is_covered_by`). Só
  regras, com uma tabela de casos.
- `window_in_front.rs`: pergunta ao Windows qual janela está na frente e o lugar de um monitor. O único `unsafe` do programa
  (ADR 0005).
- `frames_until_drawn.rs`: pede outro quadro enquanto a placa de vídeo ainda não consegue desenhar tudo.
- `minimized_window.rs`: solta as imagens da janela enquanto ela está minimizada.
- `renderer_without_a_window.rs`: só para testes: o desenho de verdade do Bevy em uma imagem, sem janela.
- `office_people.rs`: quem está no escritório e o que se mostra de cada um (`people`), e a área que recebe o clique, o
  teclado, a dica e o leitor de tela (`person_area`). Diz também o que um clique em alguém ou em ninguém faz com o painel
  (`click_on_person`, `click_on_nobody`). Não sabe como o escritório é desenhado.
- `office_map.rs`: só contas, testadas para todo tamanho de equipe: a ampliação (`PixelSize`), o lugar de cada placa, de
  cada pessoa e dos botões `+`.
- `office_view/`: a parte do egui: `mod.rs` junta tudo e recebe os cliques, `name_plates.rs` são as placas, e `scrolling.rs` é
  qual parte se vê: a rolagem, e trazer para a vista quem precisa do usuário.
- `speech_balloons.rs`: os balões com palavras. Só pinta: quem fala e até quando é do `office_life`.
- `pixel_scene.rs`: a parte do Bevy: põe a lista de `pixel_art` em quadrados (`Mesh2d`), no lugar que `office_view` disse
  (`OfficeView`). Pinta cada imagem na primeira vez e guarda. Solta as do estilo anterior, as do
  céu de outra hora, as de quem saiu da vista e as poses que ninguém tem mais. No tamanho 1 as figuras em 64x32 são reduzidas
  pela média (`PixelImage::at_half_the_size`): entrar nele ou sair dele pinta tudo de novo. A luz fica na cor do quadrado, e não no material: assim uma sala escura usa
  o mesmo material das outras.
- `enlarged_office.rs` e `sharp_pixels.wgsl`: o escritório nos tamanhos ímpares a partir de 3, em que um pixel da arte tem
  um número e meio de pixels do monitor, como 1,5 ou 2,5. Nos outros, nada disso existe: nem no tamanho 1, em que ele é meio
  pixel. Nesses tamanhos ímpares o escritório só anda de par em par, também quando o painel chega ou sai (`PixelSize::step`).
- `pixel_frame.rs`: a cara de jogo do que é do egui: a moldura (`pixel_frame`), a borda das barras, o canto cortado de um
  campo e o botão que afunda (`PixelButton`).
- `side_panel.rs`: o lugar do painel, ao lado do escritório ou no lugar dele (ampliado), com "Ampliar" e "Fechar". Cada
  tipo de painel desenha o próprio conteúdo.
- `panel_slide.rs`: como o painel entra, sai, cresce sobre o escritório e volta, e como o conteúdo de outra aba chega.
- `moved_drawing.rs`: as peças de todo movimento da interface: quanto falta, mover só o desenho e não aceitar clique enquanto isso.
- `check_panel.rs`: a conferência: cada programa e a pasta, com o que foi achado e o que fazer. Instalar, atualizar e
  entrar levam a "Preparar os programas", nunca a um terminal.
- `introduction.rs`: a introdução, no lugar do escritório: prepara os programas em cinco passos. `introduction_jobs.rs` roda as
  conferências, a instalação e o login em outras threads (`SetupSource` diz quem faz), e `introduction_scene.rs` desenha quem
  coordena a equipe reagindo a cada passo.
- `settings_panel.rs`: o que o usuário escolhe para o programa inteiro. `style_cards.rs`: a escolha do estilo do escritório,
  com a miniatura de cada um.
- `look_panel.rs`: a aparência de uma pessoa: ela à esquerda, de pé e na cadeira, e as opções à direita. As imagens são feitas
  quando aparecem, e só as que estão na tela ficam na memória: `forget_the_look` solta tudo quando o painel fecha. Em uma janela
  pequena com muito zoom há só uma pessoa, com um pixel e meio do monitor para cada um da arte (`with_doubled_pixels`).
- `panel_parts.rs`: as partes comuns dos painéis: a primeira linha, a rolagem, títulos, avisos, campos e botões.
- `program_checks.rs`: roda as conferências em outras threads. `CheckSource` diz quem responde.
- `project_menu.rs`: o botão do projeto, na barra de cima, e o menu dele. `project_picker.rs`: a janela de pastas do sistema
  e a conferência da pasta escolhida.
- `settings_saving.rs`: liga o `SettingsKeeper` aos quadros, e monta o começo do programa (`open_office`).
- `toasts.rs`: "Salvo" e "Copiado", que somem sozinhos.
- `result_panel.rs`: como a última execução terminou, o que nenhum revisor viu, os textos dos agentes em abas, "Mandar
  corrigir" e "Abrir a pasta do registro".
- `long_text.rs`: o desenho de um texto de fora que pode ser enorme. Só as linhas visíveis são montadas.
- `diff_view.rs`: de que tipo é cada linha de um diff. `wrapped_rows.rs`: onde cada linha de um texto quebra.
- `folder_opening.rs`: abre em outra thread a pasta do registro, a do registro de falhas ou a das licenças, que só existe ao lado do programa instalado. Só a falha volta, como aviso.
- `person_panel.rs`: as abas das pessoas, `Mensagens` e `Ajustes`, ampliar e fechar.
- `person_messages.rs`: as mensagens de uma pessoa. Só as que aparecem são montadas.
- `person_adjustments.rs`: agente, modelo e instruções de um papel. Durante a execução, só leitura.
- `permission_card.rs`: o pedido de permissão. `request_rows.rs` diz onde cada linha dele quebra, uma vez por largura.
- `mouse_clicks_on_allow.rs`: o que o mouse fez com "Permitir", e contra qual cartão isso é julgado. É a única entrada que
  pode permitir algo.
- `zoom_that_fits_the_window.rs`: o zoom da janela toda. Uma janela grande já tem letras maiores (125% ao maximizar em um monitor de
  2560x1440), até o usuário escolher outro com Ctrl e `+` ou `-`; Ctrl e `0` volta ao da janela. O tamanho da janela é o limite.
- `mouse_after_zoom.rs`: corrige o lugar do mouse parado quando o zoom ou a escala do monitor muda.
- `scroll_keys.rs`: a rolagem pelo teclado, que o egui não tem.
- `dialogs.rs`: o aviso da primeira execução, o fechamento durante uma execução, a troca de projeto com trabalho reprovado e
  os conectores.
- `agent_text.rs`: o único desenho de um texto de fora.
- `drawn_screen.rs`: só dos testes. Desenha uma parte da tela sem janela e diz onde ficou cada texto e cada botão.

## Por que existe
Para tudo que depende do Bevy e do egui ficar aqui, e as regras ficarem em módulos que se testam sem janela.

## Regras
- Uma função de desenho lê o estado e devolve `UserAction`. Só `apply_actions` muda o estado por causa do usuário. As
  exceções são os textos que um campo edita direto (o pedido, o modelo, as instruções e os caminhos), `request_shown`,
  `request_does_not_fit` e `request_moved`.
- Regra que dá para testar vai para `office_state`, ou para um módulo sem desenho, não para uma função de desenho.
- Texto de fora só chega aqui como `CleanText`, e passa por `drawable` antes de ser desenhado: o que a fonte não tem
  vira código. Texto comprido vai para `agent_text` em partes, só as que aparecem.
- Cor, espaço, raio e duração novos entram em `theme.rs`. Uma cor de texto entra também no teste de contraste. O
  âmbar (`attention`) é só do que espera pelo usuário.
- Estado nunca só pela cor: tem ícone e texto. Área clicável é um widget do egui, com `widget_info`, para o teclado e
  o leitor de tela.
- Em uma barra, a largura do que não pode sumir é medida antes, e o texto que pode ser cortado fica com o resto.
- Um diálogo só sai com Esc ou com um botão. Um clique fora pode ser o segundo de um clique duplo.
- O que aparece em uma faixa ou barra tem altura máxima e rola: o escritório e o pedido sempre têm o espaço deles.
- Quem fecha a janela durante uma execução tem de ver a pergunta: `bring_to_front` traz a janela para a frente, também
  se estiver minimizada ou coberta.
- Um evento nunca é impresso nem registrado. O `LogPlugin` só mostra erros, e só na compilação de desenvolvimento: os
  avisos do Bevy trazem as teclas digitadas. No programa final ele fica desligado.

### Tamanho da janela
- O Bevy não cria uma janela já maximizada: ele pede isso ao sistema no fim do primeiro quadro. Por isso ela nasce com
  `visible: false` e aparece nesse mesmo quadro, já no tamanho certo. Mostrar em um quadro seguinte faz a janela piscar:
  o winit 0.30.13 mostra uma janela escondida para maximizá-la e a esconde de novo (`WindowFlags::apply_diff`). No mesmo
  quadro ela ainda some por 10 a 40 ms, já maximizada, e o Bevy 0.20.1 não oferece outro caminho.
- A tela cheia é sempre `BorderlessFullscreen`, nunca a exclusiva. Ao sair dela, o modo muda e a janela é maximizada no mesmo
  quadro: o Bevy aplica nessa ordem. Sem o segundo pedido, o Windows voltaria ao tamanho de antes, que pode ser o pequeno.
- 1280x800 é o tamanho de quando o usuário restaura a janela. Quem precisa de um tamanho exato (fotos e medida da
  demonstração) pede `set_maximized(false)` no `Startup`, antes de o pedido chegar ao sistema.

### Letras
- Todo texto pede a fonte a `lettering.rs`, nunca um `FontId::proportional` direto. Diff, comando e código ficam na monoespaçada.
- Quem escolheu foi o usuário: Jersey 10 em placa, botão e título, Atkinson Hyperlegible Next no que se lê. O que falta nas duas,
  como os ícones, vem das fontes do egui. Na Jersey 10 falta também algum sinal, e por isso a Atkinson vem logo depois dela.
- Os testes desenham com as letras de verdade (`dress`, no começo de cada quadro): uma largura que passa neles passa na tela.
- O tamanho nítido depende da escala, então a largura de um texto também: a placa é conferida em 100, 125, 150, 175 e 200%.
- O ícone do estado fica ao lado do nome, e não das palavras do estado: "Precisa de você" usa toda a largura da placa de um
  revisor. Ela não pode crescer: as mesas deles ficam a 64 pixels da arte, e na menor janela o escritório já usa a largura toda.
- Uma fonte de quadradinhos só é nítida quando cada um tem um número inteiro de pixels do monitor. `Letters::size` escolhe esse
  tamanho se ele muda até 16% do pedido. Mais que isso, um nome não caberia na placa: fica o tamanho pedido, de borda suave.
- O `strong()` do egui só muda a cor. O peso de uma fonte variável é escolhido em `FontTweak::coords`; sem isso vale o padrão do
  arquivo, que costuma ser o mais fino de todos.

### Movimento da interface
- Só o desenho se move. O painel já tem o lugar, a largura e as quebras de linha finais no primeiro quadro, e o escritório é
  medido uma vez só. Animar a largura mudaria a ampliação da arte no meio do caminho.
- Os tempos ficam em `theme.rs`. São estes:

  | O que | Movimento | Tempo |
  |---|---|---|
  | Painel que chega ou sai | A borda esquerda vem do fim da janela | 180 ms |
  | Painel ampliado e de volta | A borda esquerda vai até o fim, e volta | 200 ms |
  | Conteúdo de outra aba | Sobe 10 pontos | 140 ms |
  | Botão | A cor do mouse e a volta do clique | 120 ms |
  | Menu do projeto e caixa do modo | Desce 6 pontos e aparece (o egui já faz aparecer) | 120 ms |
  | Dica do mouse | Só aparece, pelo egui | 120 ms |
  | Diálogo | Sobe 8 pontos, e o fundo escurece junto | 160 ms |
  | "Salvo" e "Copiado" | Sobe 12 pontos; ao sair, só desaparece | 180 e 120 ms |
  | Faixa de aviso | Sai de trás da barra de cima | 180 ms |
  | Estado na placa | O texto troca na hora; o fundo acende e assenta | 200 ms |
  | Botão novo da barra do pedido, e "Começar" quando passa a valer | Acende com a cor do mouse | 160 ms |

- O tema claro ou escuro troca na hora: no meio do caminho o texto perderia contraste.
- Durante o movimento nenhum clique vale no que se move (`take_the_clicks`): o botão que se vê ainda não está onde o clique
  cairia. As abas ficam paradas e aceitam o clique. A exceção é o menu: ele é uma camada só dele, e o egui move a camada com os
  cliques (`set_transform_layer`), então o clique vale onde a linha é vista.
- O painel ampliado chega sobre o último desenho do escritório, que já não é uma tela viva. Na volta, o desenho do painel é mais
  estreito do que o lugar que ele deixa, e o resto tem a cor do painel.
- "Salvo" e "Copiado" sobem de trás do fim do próprio lugar e nunca são desenhados fora dele: embaixo há botões.
- A faixa de aviso já tem a altura final no primeiro quadro, e o escritório é medido uma vez. Ela não é um `Panel` do egui: ele
  cortaria o primeiro quadro por uma altura que só aprende ali. Um segundo aviso toma o lugar do
  primeiro sem movimento.
- A placa acende quando o estado muda, e não quando ela volta a ser vista. Por isso `remember_new_states` roda em todo quadro,
  também com o painel ampliado, que não deixa o escritório ser desenhado.
- A luz do estado da placa (`PlateColors::lit`) e a do botão novo (`ButtonColors::hovered`) são conferidas no teste de contraste
  com o texto que fica por cima.
- O céu é medido pelo que o painel ainda não cobriu: o sol, a lua e as nuvens andam com a borda dele e não pulam no fim. Só o
  lado direito desse espaço muda: a grade dos pixels começa no canto esquerdo, e o céu anda de par em par.
- O lugar de um painel que ocupa tudo (a introdução) não desliza, porque atrás dele não há nada desenhado. Quando ela vem de
  outro painel aberto, como em "Preparar os programas", só o conteúdo sobe, como o de qualquer aba. Um painel que some sem ser
  fechado, como o de uma pessoa retirada, some direto.
- Com um pedido de permissão esperando, ou com "Menos movimento", nada se move, e um movimento que começou antes acaba na hora.
  Para o pedido, `everything` dá a todos `Tokens::without_movement`. Três coisas continuam, porque usam o tempo do estilo do egui:
  o escritório rola suave até quem pede, e a dica do mouse e o diálogo aparecem aos poucos. O diálogo não sobe, e o fundo dele
  leva 120 ms para escurecer.
- Também para quando o escritório para (janela coberta, ou "Parar as animações") e com a janela minimizada. Quem decide é
  `when_to_animate.rs`: a interface só lê `LivingOffice::has_less_movement`, que chega a ela em `Tokens::transition`.
- O painel que sai é só o desenho do último quadro dele: não tem botão, foco nem leitor de tela.
- Quem anima pede o próximo quadro só enquanto o movimento dura. Depois a janela volta a dormir. Um teste confere.
- As palavras do botão escolhido ficam na linha dos vizinhos. Quem diz que ele está escolhido é a cor (`ButtonColors::down`),
  e um teste confere que ela se distingue da cor dos outros nos dois temas.
- Um botão afunda no mesmo quadro do clique; só a volta e a cor levam tempo. A área do clique não muda. O cartão de permissão usa
  botões `still`, sem animação.

### Fechar o painel
- Um clique em quem está aberto, na placa, na mesa ou andando, fecha. No escritório vazio, fecha só o painel de uma pessoa: o
  usuário pode ler um resultado olhando o escritório. O nome de quem está aberto, nas abas do painel, não fecha.
- `empty_part` é um widget do egui que vem antes de todos os outros do escritório: quem está por cima recebe o clique. Arrastar,
  a roda e o zoom não são cliques para o egui. Um botão `+` desligado não recebe clique nenhum, por isso o lugar dele é
  conferido à parte.
- O segundo clique de um clique duplo não conta: o painel muda a largura do escritório, e ele cairia em outra coisa. Quando um
  quadro demorado recebe os dois juntos, vale um. Uma tecla segurada também não conta.
- Um clique duplo tem até 500 ms, o padrão do Windows, e não os 300 ms do egui. O valor é o `LEAST_TIME_ON_SCREEN` da fila de
  pedidos, posto em `prepare`, que os testes também usam. Um segundo clique de propósito antes disso é ignorado. A opção vale
  para a janela inteira: nos campos e nos textos, o clique duplo que seleciona uma palavra tem o mesmo tempo, e o triplo, que
  seleciona a linha, tem 1 s desde o primeiro. No escritório, o triplo do egui não serve: ele conta também um clique muito
  depois do último, se o penúltimo, em qualquer lugar, foi há menos de 1 s. Por isso `is_right_after_another_click` mede só
  desde o último.
- Um pedido de permissão abre a pessoa sozinho, e nada fecha um pedido que o usuário ainda não viu. `seen_panel` guarda o painel
  e o pedido do quadro anterior e os de quando o botão do mouse foi apertado. "Fechar", Esc, a pessoa e o escritório vazio
  só fecham se nada novo apareceu desde então. Um jeito novo de fechar também precisa perguntar a ele.
- Com o pedido de uma pessoa fora da vista (em "Ajustes", por exemplo), o clique nela traz o pedido, em vez de fechar.
- Com um menu aberto, o clique fora só fecha o menu.
- Esc faz uma coisa por vez: diálogo, menu, campo com o foco (só perde o foco) e, por último, o painel, de qualquer tipo. O
  egui tira o foco antes de o quadro começar, então `remember_the_field` guarda no quadro anterior se havia um campo. Uma tecla
  segurada só vale uma vez.
- A pessoa do painel da aparência se mexe seis vezes por segundo (`look_panel::BEAT`), e só com ele aberto. Com menos movimento, ou
  com um pedido na tela, ela fica parada.
- Cada parte da aparência tem o próprio id (`push_id`): o motivo de uma opção apagada aparece e some com uma escolha, e sem isso o
  teclado perderia o lugar nas partes de baixo.
- Uma opção que não combina aparece apagada, com o motivo embaixo e no nome que o leitor de tela diz. A escolhida tem um ✔, e não só
  outra cor.
- Depois de Esc, o foco vai para o que abre aquele painel: a pessoa, a engrenagem (configurações e conferência) ou "Ver
  resultado". "Salvar" e "Cancelar" da aparência fazem o mesmo pelo botão que a abriu (`give_the_focus_back_after`). Nunca para algo que permite ou começa.

### Escritório
- Cada par de pixels da arte é um número inteiro de pixels do monitor (`PixelSize::physical`), e a origem também cai em um
  inteiro, com qualquer escala do Windows. A imagem usa `ImageSampler::nearest`. Sem isso aparecem emendas entre as casas.
- **Tamanho par (2, 4, 6):** o pixel da arte também é inteiro, e a câmera da janela vê os quadrados direto.
- **Tamanho 1:** também direto. Aparece quando a equipe não cabe no tamanho 2 e um ponto tem meio pixel do monitor ou menos:
  com o Windows em 100%, a interface diminuída até 50% ou menos (Ctrl e `-`). Os dois pixels de um par têm a mesma cor, então
  um pixel do monitor mostra o par certo. Com o shader, a câmera veria só metade da janela em cada lado, e três quartos do
  escritório virariam listras (`is_drawn_directly`). Uma arte com detalhe de um pixel perderia parte dele neste tamanho:
  antes dela, ele precisa de uma redução com média.
- **Tamanho ímpar a partir de 3:** o pixel da arte tem um número e meio de pixels do monitor, como 1,5 ou 2,5. A câmera
  desenha a cena menor, com um ponto por pixel da arte, e o shader a amplia antes de o egui desenhar: um pixel do monitor em
  cima de dois da arte recebe a parte de cada um. Sem isso, metade dos pixels da arte sairia com o dobro da largura da outra metade.
  - O filtro da placa não serve: ele conta em poucos degraus, e um teste viu 13 no lugar de 8.
  - Nenhuma textura nova: o Bevy já dá duas do tamanho da janela para cada câmera, e o shader lê de uma e escreve na outra
    (`FullscreenMaterial`). Não troque por uma segunda câmera com uma imagem: no DirectX 12 ela ocupou 15 MB de RAM a
    mais, e 24 MB na placa.
  - Enquanto o shader compila, a câmera vê a cena como no tamanho par (`ShaderIsReady`). Sem isso o escritório apareceria
    pequeno, no canto da janela, por alguns quadros.
  - O escritório, a rua e o céu ficam na mesma grade de pares, que começa no canto do espaço (`first_pixel_of`,
    `put_in_the_street`). Fora dela, os pixels misturados mudariam a cada passo da rolagem.
- A ampliação é a maior com que o escritório inteiro cabe, e nunca menos de 2 pontos por par de pixels: menos que isso, os textos
  não cabem nas placas. Ela depende só do espaço e da equipe (`height_at_rest`), nunca do que acontece na execução: os
  pixels não podem mudar de tamanho na frente do usuário. O que não cabe rola: roda, arrastar, barras, setas (sem foco em nada) e Tab.
- As placas ficam acima das paredes do fundo, onde só há céu e, longe, a rua, cada uma na própria coluna da tela. As colunas não se tocam:
  por isso nenhuma placa cobre outra, um rosto ou um balão, seja qual for a altura dela. Um texto novo na placa aumenta a
  altura, e é cortado na largura.
- Um balão com palavras fica na coluna de quem fala (na entrega, na de quem recebe), acima da cabeça e do balão de
  resposta. Se cobriria uma placa, um botão `+`, outro balão ou sairia da vista, tenta uma linha só, e senão não aparece.
- A largura de um balão é contada em pixels inteiros do monitor, com a linha de verdade (`line_of`): 2 pontos são 3 pixels em
  125%. O que não cabe na coluna não aparece. Nada de `f32::clamp` com limites calculados: ele fecha o programa quando o
  mínimo passa do máximo. Um teste percorre as escalas do Windows e os zooms.
- Balão não recebe clique, foco nem leitor de tela: a mensagem inteira está no painel. A parte do agente tem as cores de
  `agent_text`. Nas palavras do programa ("Lendo"), as do painel.
- Em 1024x640, todas as pessoas da equipe de quem começa (1 + 2) e os botões `+` aparecem sem rolar. Só a parte comum passa da
  borda de baixo. Um teste confere, com as barras de verdade.
- O modelo padrão fica na linha do agente. O que o usuário escolheu tem a própria linha.
- Com o limite esgotado, só o modelo sai da placa: o agente fica ao lado do "Trocar", e a renovação entra acima deles.
  Nada disso é cortado nem fica a menos de 3 pontos da moldura: `texts::renewal_lines` só tem linhas que cabem na placa
  mais estreita (uma data longe tem o ano e fica sem a hora), e um teste mede as letras de verdade.
- A coluna inteira (placa e mesa) é o clique e o foco de uma pessoa, também quando ela não está no escritório. Quem anda ou
  faz uma pausa também recebe clique onde é visto, sem foco.
- A sala livre de cada lado tem uma placa como as outras, "Sala livre" e "+ Revisor" (`OfficeMap::free_rooms`,
  `plate_of_a_free_room`). Ela é o botão. Durante a execução ela continua igual, com as letras mais claras, e diz ao passar o
  mouse por que não dá.
- Quem passa a precisar do usuário, ou então quem está aberto no painel, é trazido para a vista uma vez, e de novo se a
  largura mudar. A altura não conta: um aviso que aparece não pode puxar a vista. Quem acabou de entrar na
  equipe também, para o usuário ver a sala ser montada. Depois disso a vista é do usuário.
- O céu vai do topo do que rola até a linha do chão, e a rua enche o resto. Os dois rolam com o escritório. Abaixo dele sobra
  um pedaço de calçada e de rua (`STREET_BELOW`), que conta na ampliação; quando o escritório rola, a rua inteira.
- O que não aparece da rua sai da memória (`forget_what_is_over`).
- As barras são opacas: o que sobra do escritório passa por trás delas.
- Não use `Sprite` na cena: no Bevy 0.20 ele põe cada imagem no lugar de outra com o DirectX 12, que é o que um computador
  sem Vulkan usa ([bevy#26509](https://github.com/bevyengine/bevy/issues/26509)). O `Mesh2d` com `ColorMaterial` sai certo
  nos dois. Um teste impede a volta.
- Até o Bevy usar o wgpu 31, que tem a correção do naga, um shader nosso lê `vertex.instance_index` só na função de entrada e
  sem copiar para um `let`. Outra função recebe o índice como parâmetro, nunca a struct inteira para lê-lo lá dentro: isso
  também sai errado no DirectX 12 ([wgpu#4564](https://github.com/gfx-rs/wgpu/issues/4564)).
- Imagens iguais usam o mesmo material. Com um material para cada quadrado, a janela gasta cerca de 100 MB a mais no
  DirectX 12. Ele fica guardado junto com a imagem, até ela aparecer com outra cor: o próximo passo de quem anda já tem o seu.
- O Bevy escolhe o Vulkan sozinho quando os dois existem, então quem desenvolve não vê um defeito do DirectX 12. Mudou o
  Bevy, o wgpu ou o desenho da cena, faça o passo 8.8 do roteiro (`docs/testes/interface-roteiro.md`): nenhum teste
  automático desenha na placa.
- Um teste que precisa do desenho de verdade usa `renderer_without_a_window`, que deixa abrir um dispositivo de vídeo por vez.
  Com dois ao mesmo tempo, o programa de testes às vezes caía dentro do driver. O programa de verdade só abre um.
- O que é novo na cena tem de aparecer no mesmo quadro: o seguinte pode demorar segundos. São três ordens, e o Bevy não garante
  nenhuma: `show_pictures` antes de `AssetEventSystems` (a imagem), antes de
  `mark_2d_meshes_as_changed_if_their_materials_changed` (o material de um quadrado que já existe), e a imagem pronta na placa
  antes do material (`ImagesBeforeMaterials`; um teste pede a ordem errada, e o Bevy tem de recusar). Trocou o tipo do
  material, troque nos três.
- O mesmo vale para as letras do egui: a imagem delas muda em `EguiPostUpdateSet::PostProcessOutput`, e `add_drawing` pede que
  isso venha antes de `AssetEventSystems`. Sem a ordem, um pedido de permissão podia ficar com letras faltando até o próximo
  quadro. O `bevy_egui` 0.43.2 não a pede (issue 513 dele): quando uma versão nova pedir, tire a nossa.
- As imagens que estão na tela ao mesmo tempo ficam abaixo de 20 MB, em 2560x1280
  (`the_pictures_on_the_screen_at_one_time_take_little_memory`). O número não cresce com a equipe, porque só o que é visto conta.
- A cena só mostra. O cartão de um pedido de permissão nunca depende dela, e nada se mexe em volta dele.

### Cara de jogo
- As cores vêm só do `theme.rs`, nos dois temas, e o teste de contraste confere cada par. Um par novo na tela entra nele.
- Canto reto, linha grossa, sombra sem desfoque. Uma moldura é uma forma só (`Shape::Vec`), para o teste que procura uma
  coisa em cima de outra ver uma caixa.
- Botão é sempre `PixelButton`: ele também dá o nome ao leitor de tela, o anel de foco e o modo desligado, que é opaco
  porque atrás dele pode haver a cidade. Desligado ainda se lê (`ink_disabled`, 4,5 de contraste): nunca use o
  desligado do egui, que é translúcido. Na execução, o modo é um `PixelButton` desligado no lugar da lista.
- O que pede uma decisão (diálogos e o cartão de permissão) usa a versão mais sóbria: `pixel_frame` com `outline`, `edge` e
  `panel`, texto comum, e nada que se mexa. No cartão, os botões são `still`: não afundam.
- Área que rola não tem o degradê do egui nas pontas: ele escureceria uma linha de um pedido.
- A barra de cima é montada da esquerda para a direita, que é a ordem do Tab. O projeto é o primeiro e fica com o que
  sobra: `width_of_the_rest` tem de acompanhar o que `top_bar` desenha. Com zoom grande os limites também são cortados, e o
  texto inteiro fica na dica. "Parar tudo" nunca é cortado.

### Zoom
- O zoom do egui fica desligado (`zoom_with_keyboard`): ele lê o teclado no fim do quadro e guarda o valor novo só para
  ele, então um limite posto por fora chegaria um quadro atrasado. `follow_the_keyboard` lê os mesmos atalhos. O tamanho da
  janela vem do Bevy: na troca de escala do monitor, o do egui fica errado por um quadro, e o zoom cairia sem voltar.
  Minimizada, a janela tem tamanho 0x0 no Windows: o zoom fica como está e os atalhos não valem.
- O maior zoom deixa a tela com pelo menos `LEAST_SPACE` (720x450 pontos), e acompanha a janela que diminui. Com esse
  espaço "Parar tudo", "Negar" e a dica do cartão curto cabem inteiros: `tests/zoom.rs` confere em cada quadro. O que
  aumentar a barra de cima ou o cartão curto tem de continuar passando nele.
- O `bevy_egui` só calcula o lugar do mouse quando ele se mexe, e um clique usa esse lugar. `follow_the_size_of_a_point` faz
  a conta de novo quando um ponto muda de tamanho, para todos os botões. Vale também com o mouse coberto por um aviso do
  sistema: ele pode voltar ao mesmo lugar sem movimento nenhum. Um teste disso tem de passar pelas mensagens da janela,
  como em `tests/mouse_after_zoom.rs`: um `egui::Event` pronto não mostra o defeito.
- O egui conta em pontos, e o Bevy em pixels lógicos: com zoom os dois são diferentes. `pixel_scene.rs` faz a
  conta (`units_of_a_pair`).

### Quadros
- A janela só desenha quando algo acontece. Quem muda o estado depois do desenho pede outro quadro
  (`RequestRedraw`). O cursor de texto não pisca, porque manteria a janela desenhando.
- O que se mexe sozinho no escritório e na rua é a exceção, e só no ritmo que `Scene::next_frame` e
  `StreetScene::next_frame` pedem: a cada quadro `living_office` marca o `frame_alarm`, que chama o mesmo `Wake` das execuções. Minimizada, o pedido é `None`, e nada
  acorda a janela. A volta de minimizada já é um evento da janela, e desenha um quadro com a hora nova.
- Perder o foco não para nada: o usuário deixa o escritório no segundo monitor. `when_to_animate.rs` decide, nesta ordem:

  | Situação | O que acontece | O que acorda a janela |
  |---|---|---|
  | Minimizada | Nada se mexe | O Windows avisa a volta |
  | "Menos movimento" | Tudo parado, e o céu muda por minuto. Depois do fim, a equipe some sem despedida | O minuto |
  | Em outro programa, com a opção de parar ligada | O mesmo, mas ninguém vai embora | O foco que volta, ou o minuto |
  | Uma tela cheia de outro programa cobre o monitor | Tudo parado, ninguém vai embora, e um quadro por segundo para olhar se ela acabou | O despertador |
  | Todo o resto, também atrás de uma janela maximizada | Se mexe | A cena |

  - O Windows não avisa quando uma tela cheia começa ou termina, então a janela olha (`look_for_a_full_screen`), no máximo uma vez
    por segundo (`BETWEEN_LOOKS`), e só em um quadro que já ia ser desenhado. Coberta, só isso marca o despertador: nem a cena, nem a rua.
  - Uma decisão só para tudo o que se mexe: escritório, rua, céu, balões, o escritório da introdução e as transições do egui leem
    `has_less_movement` depois de `live` o decidir (`LivingOffice::has_less_movement`). Nada do que é desenhado lê `reduce_motion`
    direto. O teste das transições do egui está em `tests/mouse_after_zoom.rs`, a única janela de teste com o egui de verdade.
  - Coberta, a cena recebe também `is_minimized`, para não pedir quadro. E todos ficam no próprio lugar, porque o que está desenhado
    tem até um segundo quando a tela cheia acaba, e quem estivesse no caminho pularia na frente do usuário.
  - Uma parada que acaba (`Animation::is_stopped_for_now`: a tela cheia, ou a opção com outro programa na frente) nunca faz alguém
    sumir. Quem estava indo embora volta para o próprio lugar, e a despedida recomeça, com os 15 s dela, quando o escritório volta a
    se mexer. "Menos movimento" não acaba, então vale mais que as duas: com ele, também sob uma tela cheia, a equipe some sem despedida.
  - Nunca chame `size()` nem `name()` de um `MonitorHandle` do winit 0.30: se o monitor saiu entre duas chamadas, o programa cai.
    Use `place_of_monitor`, que nesse caso devolve `None`. Sem resposta do Windows, nada está coberto e as animações seguem.
  - O tempo entre os olhares e o que é uma tela cheia são fixos no código: são mecanismo. A opção é do usuário.
  - Parado na frente do usuário é igual a "Menos movimento", e não uma cena congelada: a execução continua desenhando quadros, e
    quem parasse no meio de um andar pularia a cada mensagem.
  - Pedido, erro e fim acordam a janela pelo `Wake` da execução, que não passa por nada disso (`tests/when_nobody_looks.rs`).
  - Medido em 27/12/2026, na demonstração em 1280x800, com a equipe de 5+5 em repouso e a de 25+25 com todos trabalhando
    (`--team 25x25 --everybody works`). Processador, com um núcleo igual a 100 %:

    | Situação | Vulkan, repouso | Vulkan, trabalho | DirectX 12, repouso | DirectX 12, trabalho | Quadros por segundo |
    |---|---|---|---|---|---|
    | Com o foco | 0,2 % | 4,1 % | 0,2 % | 3,4 % | 0,2 em repouso, 7 no trabalho |
    | Sem o foco | 0,3 % | 4,4 % | 0,2 % | 3,4 % | os mesmos |
    | Coberta por uma tela cheia | 0,6 % | 1,1 % | 0,4 % | 0,7 % | 1 |
    | Sem o foco, com a opção de parar | 0,2 % | 0,2 % | 0,1 % | 0,1 % | nenhum em 15 s |
    | Minimizada | 0,1 % | 0,2 % | 0,1 % | 0,1 % | nenhum em 15 s |

  - Em repouso, a cena à vista desenha um quadro a cada 5 s. Por isso, coberta e em repouso, a janela gasta um pouco mais do que à
    vista: é o preço de perceber em um segundo que a tela cheia acabou.
  - Para medir, não tire foto da janela com `PrintWindow`: cada foto manda uma mensagem que a acorda, e ela parece se mexer sob a
    tela cheia. Copie da tela.
  - Limites: só a janela da frente conta. Um filme em tela cheia em um monitor, com o usuário trabalhando no outro, não é
    percebido, e o escritório se mexe atrás dele. Com a janela entre dois monitores, vale o que tem a maior parte dela. O Explorer em
    tela cheia não conta.
- O padrão do Bevy é para um jogo grande, e `render_settings.rs` o troca. Medido em 26/12/2026, na demonstração parada, em
  1280x800, com uma RTX 4060 Ti e 28 processadores:

  | | RAM ocupada | Memória reservada | Memória da placa | Threads |
  |---|---|---|---|---|
  | Padrão do Bevy | 266 MB | 506 MB | 250 MB | 61 |
  | `MemoryHints::MemoryUsage` e uma thread por tipo de trabalho | 262 MB | 314 MB | 86 MB | 36 |
  | E nenhum recurso opcional da placa (`disabled_features`), como está hoje | 193 MB | 239 MB | 73 MB | 36 a 37 |

  - **O que baixa a RAM é tirar os recursos da placa.** O Bevy liga todos os que ela tem. O traçado de raios e as malhas
    (`mesh shaders`), medidos juntos, fazem o driver da NVIDIA ocupar cerca de 67 MB. Na placa integrada da Intel, tirar todos
    os recursos rende 36 MB, e tirar só esses dois não rende nada.
  - O custo: sem as listas de texturas (`binding arrays`), materiais diferentes não entram no mesmo lote, e há mais chamadas de
    desenho. A mediana de um quadro foi de 1,9 para 2,0 ms, dentro do ruído.
  - Os limites continuam os da placa. Não use `priority: WebGPU` nem `WebGL2`: elas pedem limites fixos, e uma placa abaixo deles
    faz o programa fechar ao abrir. Limite também não custa memória.
  - Um recurso novo do Bevy ou do egui que dependa da placa precisa sair de `disabled_features`. Antes, meça a RAM.
  - Em 2560x1400 a RAM ocupada é 195 MB, e a reservada, 272 MB. Depois de aumentar e diminuir a janela, a reservada fica em
    cerca de 309 MB, sem crescer para sempre. A janela do programa abre maximizada, e esse caminho não foi medido.
  - Essa tabela é de antes dos blocos pequenos. O wgpu pede a memória da placa em blocos, e no `MemoryUsage` cada bloco novo
    tem o dobro do anterior, até 64 MB. Voltar de minimizada reservava um inteiro para uma textura de 8 MB. Com blocos de 4 MB,
    que é o mínimo do wgpu, isso não acontece. Uma textura maior que o bloco tem um só dela, que é devolvido com ela.
  - O custo dos blocos pequenos é só enquanto a janela muda de tamanho: a mediana de um quadro sobe de 0,7 a 2,4 ms, porque as
    texturas da tela são pedidas de novo à placa. Blocos fixos de 16 MB não têm esse custo, mas guardam cerca de 30 MB a mais
    depois disso.
  - A memória reservada ainda sobe com o uso, em degraus que não vêm desses blocos: até cerca de 25 MB com muitos quadros
    seguidos. Em até 60 minutos a subida quase parou. Um dia inteiro não foi medido.
- Minimizada, a janela tem tamanho zero, e o Bevy 0.20 deixa presas a imagem da janela e as texturas da tela inteira. No
  DirectX 12 isso fechava o programa quando a janela voltava ([bevy#23399](https://github.com/bevyengine/bevy/issues/23399)).
  `minimized_window` as solta antes de `create_surfaces`. Quando o Bevy tiver a correção
  ([bevy#27230](https://github.com/bevyengine/bevy/pull/27230)), tire o arquivo e faça o passo 1.5 do roteiro no DirectX 12.
  - Solta também o que o shader do tamanho ímpar guarda (`FullscreenMaterialBindGroup`): ele lê e escreve nas duas texturas da
    câmera, e com ele ali elas ficavam na memória. Antes de tirar o arquivo, confira se a correção do Bevy solta isso também.

- O `WinitSettings` fica fixo em `reactive_low_power(60 s)`. Mudar a espera a cada quadro faria o winit desenhar um quadro a
  mais por mudança, e o padrão de aplicativo desenha a cada 5 s e a cada movimento do mouse fora da janela.
- O Bevy compila os shaders em outras threads, deixa fora do quadro o que não ficou pronto e não avisa ninguém. Ele só força
  5 quadros ao abrir. Sem `frames_until_drawn`, a janela dormia preta, ou sem o escritório, até algo acontecer. Ele olha
  `PipelineCache::waiting_pipelines` no fim de cada quadro e chama o `Wake`, então vale também para um material novo com a
  janela aberta. Um shader que nunca carregasse manteria a janela desenhando: hoje todos vêm dentro do programa.
- Um quadro lê até 128 eventos da execução. Se chegou ao limite, pede outro.
- `request_repaint_after` do egui faz a janela desenhar sem parar até o tempo passar: só para esperas curtas.
- Enquanto o programa espera para fechar, há um quadro por segundo, para a oferta de "Fechar mesmo assim" aparecer.

### Projeto
- A janela de pastas é criada na thread da janela, com ela como dona, e aberta em um `Background`: no Windows ela fica
  sempre por cima, e um segundo clique não abre outra. A `rfd` devolve `None` tanto no cancelamento quanto em uma falha dela.
- Com ela aberta, nenhum pedido pode ser permitido (`follow_visibility`), e o programa pode fechar sem esperar por ela.
- Limite: no macOS a `rfd` só abre na thread principal. Só o Windows foi testado.
- O menu não olha o disco: só depois do clique se sabe se um projeto da lista ainda existe.

### Conferência e configurações
- `begin_what_is_not_checked` é o único lugar que começa uma conferência: tudo que o estado não sabe começa ali, e o que ele
  esqueceu é cancelado. Depois de um caminho novo há 1 segundo de pausa, para não conferir metade do que se digita.
- A conferência não instala, não atualiza e não entra em conta: o botão "Preparar os programas" leva à introdução, que faz
  isso. O endereço de uma página é só texto para copiar, e só aparece para o que a introdução não faz. Nenhum texto manda rodar
  um comando.
- "Ver o motivo", abaixo do "Começar", leva a ela. O botão tem o lugar reservado na largura da barra.
- Ligar os conectores só vale pela resposta do diálogo (`TurnConnectorsOn` com ele aberto). Desligar não pergunta.
- Um caminho dentro da pasta do projeto é recusado pelo núcleo, e a tela mostra como programa que falta. Com um caminho
  configurado, o que fazer é corrigi-lo nas configurações, e não instalar (`WhatToDo::CorrectThePath`).
- Toda cópia manda também `UserAction::Copied`. Um aviso curto (`Toast`) nunca é um erro, um pedido ou um resultado, não
  recebe clique e não aparece enquanto um pedido de permissão espera. Com o painel ampliado ele fica na parte vazia da linha
  de "Reduzir" e "Fechar" (`take_empty_part_of_the_row`), porque um painel pode ter um botão em qualquer canto.
- A faixa de avisos tem um `Id` por aviso: um clique que começou em um não fecha outro que tomou o lugar dele.

### Introdução
- Em uma janela grande, cada passo fica junto e no meio (`place_of_a_step`), com os botões perto da lista. Só as boas-vindas usam
  tudo, para o escritório ser grande.
- Abre sozinha só no primeiro uso (há pasta de dados, e o arquivo não existe nela) ou quando o programa fechou no meio dela.
  Depois, "Preparar os programas", nas configurações, leva a ela.
- `UserAction::InstallPrograms`, `InstallAgain`, `UpdateProgram` e `ReplaceProgram` são as únicas ações que levam a uma
  instalação. O botão da última sempre diz o nome do arquivo que apaga. `OpenOfficialPage` só aceita um
  `OfficialAddress`, que só o núcleo cria: nenhum texto de fora vira endereço.
- O botão que instala nunca começa com o foco: cada passo tem os próprios `Id`.
- Nenhum botão do rodapé toma o lugar de outro quando uma conferência acaba. O que continua é sempre o da direita, o que
  instala ou cancela é o último da esquerda, e cada um tem a largura do maior texto que pode ter (`least_width`).
- "Cancelar", ou fechar o programa, encerra a instalação e a conferência logo depois dela, que pode levar um minuto por
  pergunta (`IntroductionJobs::follow`). As outras conferências continuam.
- "Conferir de novo" não se desliga durante a conferência, senão perderia o foco do teclado. O clique repetido não faz nada.
- Nenhum texto daqui manda abrir um terminal. O comando do login só aparece depois que a janela não abriu duas vezes.
- O escritório das figuras é outro `OfficeLife`, com fatos inventados (`facts_of`). O do usuário continua contando só a verdade.
  A equipe já está nele e não vai embora: no do usuário ela só chega para trabalhar.
  Ninguém nele tem balão com palavras, porque nenhum agente contou nada ali; os desenhados seguem a opção "Balões".
  Ele fica na rua, no estilo escolhido. Ali ninguém passa: cada carro faria a figura toda ser refeita em cada quadro.
- O Bevy desenha atrás do egui, e a figura fica dentro de um painel. Por isso ela é montada na memória e vira uma textura do
  egui, refeita só quando algo nela muda. No tamanho ímpar ela já é montada do tamanho do monitor (`on_the_monitor`), com a
  mesma mistura do shader: a da luz, e não a dos números de cada cor.
- `Esc` sai da introdução como de qualquer painel, e o foco vai para a engrenagem. Uma instalação continua.
- Um Codex antigo aparece como "Pronto" aqui: a introdução só atualiza o Claude. Quem recusa a versão é a conferência.
- O que o instalador escreveu só aparece em "Detalhes", com `agent_text`, e nunca vai para o registro.
- A barra do pedido some enquanto ela está aberta, menos durante uma execução, que precisa dela travada à vista.

### Resultado e correção
- O painel só lê `OutcomeView` e `ShownEvidence`. As duas listas ficam logo abaixo do resultado, sempre abertas, antes das
  abas. "Nada." só aparece com `ListsState::Complete`; nos outros casos, "Não dá para saber." ou só o aviso das listas.
- As mensagens e as duas listas dividem uma parte fixa da altura (`shares`), e cada uma rola no próprio lugar. Essa conta não
  olha a aba aberta: senão as abas mudariam de lugar debaixo do mouse. Com pouca altura (zoom grande), o painel todo rola.
- Aprovado é verde e reprovado é vermelho, sempre com ícone e palavra. Sem revisão, parado e sem mudança ficam na cor do
  texto comum. O âmbar não entra aqui.
- Palavra do programa fica fora das caixas, e a de fora, dentro. O veredito de cada revisor é do programa e fica acima da
  resposta. Um texto em que o programa pôs códigos tem uma linha que diz isso, porque um `\u{...}` digitado é igual. Os
  nomes das mensagens e das duas listas têm uma linha só, acima das listas. Ela é curta de propósito: cabe em uma linha
  na menor janela e conta na altura.
- Um texto comprido quebra e nunca rola para o lado: uma linha só pode ter 2 MiB, e nada pode ficar escondido à
  direita. No diff, a quebra termina em `↩`. Em uma lista, cada nome começa em `•`, em uma coluna que só o programa usa.
- `LongText` guarda onde cada linha quebra, por largura. Guardar o desenho pronto (`Galley`) entre quadros daria letras
  erradas. As posições são `f64`: em `f32`, 2 milhões de linhas ficam umas sobre as outras.
- O tipo de uma linha do diff vem da contagem do `@@`, e não de como ela começa: um arquivo pode ter `-- a/x`, que no diff
  vira `--- a/x`.
- Os textos prontos ficam na memória do egui (`ResultTexts`), e são soltos quando o resultado some (`forget_result`).
- O painel muda sozinho só quando um resultado ou um pedido de permissão chega, e nunca tira o foco de um campo.
- A correção: "Mandar corrigir" só enche a barra, e quem envia é "Começar". O pedido original aparece só para ler. Durante
  a execução a barra é a de qualquer execução, para o cartão de permissão caber.
- Uma `ScrollArea` tem no mínimo 64 pontos de altura, mesmo com `max_height` menor: em um lugar baixo ela passa por cima do
  que vem depois. Use `min_scrolled_height`.
- A pasta do registro é só a do estado (`record_folder`), nunca um caminho de um texto. Logo antes de abrir, o núcleo
  confere que ela, `runs` e `.botbullpen` não viraram links (`check_record_folder`): um agente pode escrever ali. Um teste
  troca quem abre (`opens_with`): nenhum teste abre uma janela no computador.

### Pedidos de permissão
- `follow_visibility` é o único lugar que chama `requests_hidden` e `requests_visible_again`, pelo foco, pela janela
  minimizada e pelos diálogos. O painel fechado, outro painel ou aba, o próprio estado percebe. O cartão só acrescenta `request_shown`,
  `request_does_not_fit` e os eventos do ponteiro.
- "Permitir" não é um botão para o egui: é um lugar (`Sense::hover`), sem foco e sem ação de clique para um programa de
  acessibilidade. `allow_inputs` lê só os eventos do botão principal do mouse, na ordem, e um toque na tela só cancela.
- O clique é julgado contra o cartão do quadro anterior (`LastCard`), que é o que o usuário via quando apertou: o lugar,
  o pedido e se estava liberado. `request_shown` só vale a partir do segundo quadro seguido com o mesmo pedido.
- Mudou o zoom ou a escala do monitor, o pedido perde o aperto e os 500 ms recomeçam (`request_moved`), antes de o quadro
  ser desenhado. Vale mesmo com o lugar do mouse já corrigido: o cartão mudou de lugar debaixo dele.
- O `id` do pedido entra no `id` de tudo que está no cartão: foco, rolagem e aperto nunca passam para o seguinte. O de
  "Negar" é fixo, e não o automático do egui: o foco e o clique atravessam a troca entre o cartão inteiro e o curto.
- O texto rola por linhas inteiras, para "o fim apareceu" ser exato também com 1 MB. A linha partida termina em `↩`, em
  uma coluna só do programa, e tem a própria legenda. O `¬` e o `\u{...}` são só dos códigos. Um agente não consegue
  escrever `↩` nem `¬`: o `strict_text` troca os dois por código.
- "Permitir" só com o cartão inteiro na área visível daquele quadro (`CardParts::fits_in`). Se não couber (zoom, janela,
  aviso alto), entra o `ShortCard`: quem pede, o que fazer e os botões, com "Negar" funcionando e nada do pedido, porque
  uma parte dele engana.
- Em 1024x640 sem zoom o cartão inteiro sempre cabe, com qualquer equipe, aviso, pedido do usuário e ferramenta. O teste
  `every_card_is_whole_in_the_smallest_window_without_zoom` percorre as combinações e exige 14 pontos de folga.
- Durante a execução a barra do pedido tem duas linhas, o resto rola, e "O pedido fica travado" fica no lugar do
  "Começar". Vale para a execução toda, e não só com um pedido de permissão: assim nada se mexe quando um chega.
- Enquanto um pedido espera, a faixa de avisos é mais baixa: um agente controla o tamanho de um aviso, e não pode tirar
  o espaço do pedido.
- A ferramenta e as linhas são pintadas, e `readable` as entrega ao leitor de tela como texto, sem ação. Só as linhas
  visíveis, para 1 MB nunca ir para a árvore. Um programa de acessibilidade pode ler e negar, nunca permitir.
- O texto do agente fica com a altura que sobra, no mínimo 3 linhas. Um texto novo do programa no cartão tira altura dele:
  os testes do pior caso em 1024x640 têm de continuar passando.
- Nunca escreva "Permitido": a resposta foi enviada, e o agente ainda pode dizer que chegou tarde.
- Uma perda de foco conta mesmo que a janela já esteja em foco de novo no mesmo quadro: sem foco ela pode não
  desenhar nenhum.

### Limites das bibliotecas
- `SystemParam`, `QueryData` e `Bundle` derivados geram `unsafe`, que o projeto proíbe. Use parâmetros soltos ou
  tuplas. `Resource`, `Component` e `Message` podem ser derivados.
- Dentro de `ui.input(|input| ...)` não chame nada do `Context`: o egui espera por ele mesmo e a janela trava.
- O `EventLoopProxyWrapper` não é `Clone`: clone o que está dentro.
- O Bevy não avisa que a janela foi minimizada, nem que outra a cobriu.
