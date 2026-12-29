# Roteiro de teste da janela

Para conferir a janela com o mouse e o teclado, sem conhecer o código. São duas partes:

- **Parte 1, com a demonstração:** agentes de mentira, em uma pasta temporária. Não gasta cota, não usa internet e não
  toca nas suas configurações.
- **Parte 2, com os agentes de verdade:** gasta cota da sua conta. Só você pode fazer.

Em cada passo, faça o que está escrito e compare com o que vem depois da seta (→). Deu certo, marque a caixa. Não deu,
anote o número do passo e o que apareceu. O resultado do último teste está no [fim da página](#resultados).

Os comandos são para o PowerShell, na pasta do BotBullpen. A primeira compilação leva alguns minutos.

## Parte 1: com a demonstração

### 1. Abrir

```powershell
cargo run --release -p botbullpen-desktop --example demo
```

- [ ] **1.1** Espere a janela. → Ela já aparece maximizada, sem uma janela pequena antes, com o escritório e quatro placas:
  Orquestrador, Implementador 1, Revisor 1 e Revisor 2. Todas dizem "Esperando". Só o Orquestrador já chegou, e as outras
  salas estão no escuro.
- [ ] **1.2** Olhe a barra de cima e a de baixo. → Em cima: projeto, "Modo automático", limites "não informado", "Parar
  tudo" apagado e a engrenagem. Embaixo: o campo do pedido, "Começar" apagado e o motivo: "Escreva o pedido."
- [ ] **1.3** Olhe o céu. → Combina com a hora do seu computador.
- [ ] **1.4** Olhe em volta do escritório por um minuto. → Ele fica em uma esquina, com calçada e rua. Passam um carro e, em
  outra hora, alguém a pé, sempre olhando para onde vão.
- [ ] **1.5** Minimize a janela, espere 5 segundos e abra de novo, três vezes. → Volta igual todas as vezes. A cada atualização do
  Bevy ou do wgpu, repita com o DirectX 12 (passo 8.10).
- [ ] **1.6** Clique em restaurar, ao lado do X, e depois em maximizar. → A janela diminui (1280x800 por dentro) e volta a
  ocupar a tela.

### 2. Projeto e conferência

- [ ] **2.1** Clique no projeto, na barra de cima. → Abre um menu com "Escolher pasta" e "Recentes". Esc fecha.
- [ ] **2.2** Clique em "Escolher pasta" e escolha uma pasta que não seja um projeto do Git. → Um aviso amarelo diz que o
  projeto não abriu e por quê. O projeto de antes continua escolhido.
- [ ] **2.3** Crie uma pasta com um projeto do Git (comando abaixo) e escolha essa pasta. → O nome dela aparece na barra
  de cima. Não feche a janela até o 6.11: a demonstração esquece as pastas ao fechar.

  ```powershell
  git init "$env:TEMP\projeto-de-teste"
  ```

- [ ] **2.4** Escreva um pedido e comece, nesse projeto. → Depois da confirmação, aparece "Falhou": os agentes da
  demonstração só trabalham na pasta da demonstração.
- [ ] **2.5** Volte ao projeto da demonstração, pelo menu "Recentes". → O nome dele volta para a barra de cima.
- [ ] **2.6** Clique na engrenagem e em "Ver a conferência". → Claude, Gemini, Codex, Git e a pasta do projeto, todos com
  "Pronto". Na demonstração, as versões são inventadas.

- [ ] **2.7** Feche a demonstração e abra com `--introduction` (comando abaixo). Passe pelos cinco passos. → O Claude está
  antigo e tem "Atualizar". O Antigravity para pela metade, e o botão que o conserta diz o nome do arquivo. O Codex perde a
  conexão e funciona em "Tentar de novo"; a janela do login dele só abre na terceira vez. O primeiro login do Antigravity
  fecha sem entrar.
  Nada é instalado de verdade.

  ```powershell
  cargo run --release -p botbullpen-desktop --example demo -- --introduction
  ```

### 3. Configurações e equipe

- [ ] **3.1** Na engrenagem, clique em "Claro" e em "Escuro". → As cores dos painéis mudam na hora. Perto de um segundo
  depois, aparece "Salvo".
- [ ] **3.2** Clique em "Menos movimento". → As pessoas e as nuvens param de se mexer sozinhas. Volte para "Normal".
  Em "Balões", clique em "Esconder" e depois em "Mostrar". → Some e volta o que aparece de vez em quando sobre quem espera.
- [ ] **3.3** Em "Conectores dos implementadores", clique em "Ligados". → Uma pergunta explica o custo. "Cancelar" ou Esc
  não liga nada. "Ligar os conectores" liga, e a barra de cima mostra "Conectores ligados".
- [ ] **3.4** Clique em "Desligados". → O aviso some da barra, sem pergunta.
- [ ] **3.5** Na barra de cima, troque para "Manual" e volte para "Automático". → O nome do modo muda.
- [ ] **3.6** Clique na placa "Sala livre, + Implementador". → A sala passa a ser do Implementador 2, com a placa
  dele, e outra sala livre é montada ao lado. Ninguém está na sala ainda: ele chega quando tiver trabalho.
- [ ] **3.7** Clique no Implementador 2, em "Ajustes" e em "Gemini". → A placa dele passa a dizer Gemini.
- [ ] **3.8** Clique em "Remover o implementador 2". → A sala fica livre de novo, com o botão, e a última é desmontada.
- [ ] **3.9** Na engrenagem, em "Tela cheia", clique em "Ligada" e depois em "Desligada". → O título da janela e a barra de
  tarefas somem na hora. Na volta, a janela fica maximizada.
- [ ] **3.10** Clique no Revisor 1 e clique nele de novo. Repita na placa com o nome. → O painel abre e fecha. Com ele aberto,
  um clique em outra pessoa mostra a outra.
- [ ] **3.11** Com o painel de uma pessoa aberto, arraste o céu para o lado e depois clique nele. → Arrastar não fecha. O clique
  fecha.
- [ ] **3.12** Abra os ajustes de uma pessoa, clique no campo das instruções e aperte Esc duas vezes. → A primeira só sai do
  campo. A segunda fecha o painel.
- [ ] **3.13** Abra as configurações e clique no céu. Depois aperte Esc. → O clique não fecha. Esc fecha.
- [ ] **3.14** Em "Escritório", escolha cada um dos três. → O escritório muda na hora, sem ninguém sair do lugar, e a
  miniatura parece com ele. Feche e abra o programa: o escolhido continua. Repita durante uma execução.
- [ ] **3.15** Durante uma execução, deixe a janela em um monitor e trabalhe em outro programa, no outro monitor. → As pessoas
  continuam se mexendo.
- [ ] **3.16** Abra um jogo, um filme ou o navegador em tela cheia (F11) **no outro** monitor. → O escritório continua se mexendo.
  Agora abra em tela cheia **no mesmo** monitor da janela e feche. → Em até 2 segundos o escritório está se mexendo de novo.
- [ ] **3.17** Na engrenagem, em "Quando você estiver em outro programa", clique em "Parar as animações", e depois clique em outro
  programa. → As pessoas e as nuvens param. Clique na janela: voltam a se mexer. Deixe em "Continuar as animações".
- [ ] **3.18** Com "Parar as animações" ligada, espere o fim de uma execução aprovada. Quando alguém acenar ou sair andando (uns 15
  segundos depois), clique em outro programa. → Quem ainda se via está na própria mesa, e ninguém some. Volte. → Em uns 15 segundos a
  despedida recomeça. Repita com "Continuar as animações" e uma tela cheia sobre a janela no lugar do outro programa.

- [ ] **3.19** Na engrenagem, em "Aparência das pessoas", clique em "Implementador 1". Troque o cabelo, a roupa e a cor da cadeira.
  → O boneco grande muda na hora, e o escritório não. Clique em "Salvar". → O escritório muda.
- [ ] **3.20** Abra de novo, clique em "Sortear" algumas vezes e em "Cancelar". → Nada muda no escritório. Abra, clique em "Usar o
  padrão" e em "Salvar". → Ele volta a ser o do começo.
- [ ] **3.21** Durante uma execução, abra "Mudar a aparência" nos ajustes de uma pessoa e espere um pedido de permissão. → O pedido
  toma o painel. Responda e abra a aparência de novo. → O que você tinha escolhido ainda está lá.

### 4. Execução

- [ ] **4.1** Escreva qualquer pedido e clique em "Começar". → Na primeira vez no projeto, uma pergunta diz para onde vão
  o pedido e as mudanças. Clique em "Enviar e começar".
- [ ] **4.2** Olhe. → O Orquestrador trabalha primeiro, na mesa grande, de frente para você. Depois o Implementador 1 sai
  de trás da casa ao lado, anda pela calçada, entra pela porta, vai até a sala dele e a luz acende. O pedido, o modo e o
  projeto ficam travados, e "Parar tudo" acende.
- [ ] **4.3** Olhe os balões. → O Orquestrador diz o que faz ("Lendo LEIAME.txt") e o que escreveu. Quando ele leva a folha
  ao Implementador 1, os dois se encontram na mesa, o começo do plano aparece no balão, e o outro responde com um desenho.
  De um comando aparece só o programa ("Rodando git diff"); o comando inteiro está no painel da pessoa.
- [ ] **4.4** Espere o fim e olhe por meio minuto. → Quem terminou acena, sai pela porta e vai embora pela calçada, um de cada
  vez, com distância entre um e outro. O Orquestrador fica. Durante a execução, quem espera às vezes senta, joga ou toma um café, e volta.
  Depois de um "reprovado", ficam também os implementadores e quem reprovou, e todos ficam depois de uma correção parada. A
  sala vazia ainda abre com um clique.

### 5. Permissão

A execução para no Implementador 1, que levanta a mão. Há dois pedidos seguidos ("1 de 2").

- [ ] **5.1** Ponha o mouse sobre "Permitir", **sem clicar**, e aperte Enter e Espaço. → Nada acontece.
- [ ] **5.2** Aperte o botão do mouse em "Permitir", arraste para fora e solte. → Nada acontece.
- [ ] **5.3** Dê um clique duplo em "Permitir". → Só o primeiro pedido (`Write`) é permitido. O segundo (`Bash`) aparece e
  continua esperando.
- [ ] **5.4** Clique em "Negar". → A mensagem "Negado por você." aparece, e o trabalho continua.
- [ ] **5.5** No pedido seguinte, muito longo, tente "Permitir". → Está apagado. Um aviso diz quantas linhas faltam.
- [ ] **5.6** Arraste até o fim a barra que fica à direita do texto. → Aparece "O texto acaba aqui.", e "Permitir" acende.
  Clique nele.
- [ ] **5.7** No pedido, espere 5 segundos. → Ele some, e um aviso diz que nada foi permitido.

### 6. Resultado e correção

- [ ] **6.1** Espere o fim. → O painel diz "Reprovado", com duas listas do que ninguém revisou. O Revisor 2 dorme na mesa,
  com "Limite esgotado".
- [ ] **6.2** Passe pelas abas Diff, Plano, Revisões e Resumo. → Cada uma tem texto. No Diff, o que
  entrou tem `+` e fundo verde, e o que saiu, `-` e fundo vermelho.
- [ ] **6.3** Clique em "Ampliar", "Reduzir", "Fechar" e "Ver resultado". → O painel cresce, volta, some e reaparece.
- [ ] **6.4** Clique em "Copiar" e cole em outro programa. → O texto da aba inteiro.
- [ ] **6.5** Clique em "Abrir a pasta do registro". → O Explorador abre a pasta da execução.
- [ ] **6.6** Escolha outro projeto. → Uma pergunta avisa que o trabalho reprovado não poderá mais ser corrigido por ali.
  Clique em "Continuar neste".
- [ ] **6.7** Clique em "Mandar corrigir". → Embaixo aparecem o pedido original, travado, e a crítica do revisor, que você
  pode mudar. Clique em "Começar".
- [ ] **6.8** Espere. → "Aprovado".
- [ ] **6.9** Faça um pedido novo, negue os pedidos de permissão que aparecerem e espere ser reprovado. No lugar
  de corrigir, escreva outro pedido. → Embaixo aparece: "O trabalho reprovado antes não entra na revisão deste pedido."
- [ ] **6.10** Comece uma execução. Se aparecer um pedido de permissão, negue. Clique em "Parar tudo". →
  "Parado", com o aviso de que pode haver trabalho pela metade.
- [ ] **6.11** Sem fechar a janela desde o 2.3, apague a pasta criada nele (comando abaixo). Escolha-a no menu "Recentes". →
  Um aviso diz que a pasta não existe, e o projeto da demonstração continua escolhido. "Tirar da lista" a remove do menu.

  ```powershell
  Remove-Item -Recurse -Force "$env:TEMP\projeto-de-teste"
  ```

- [ ] **6.12** Comece outra execução e espere o pedido de permissão. Feche o painel com Esc e abra de novo com um clique na
  pessoa. Feche com um clique no céu e abra outra vez. → Nada é permitido nem negado. Com o painel fechado, a mesa diz
  "Precisa de você", e o mesmo pedido volta com o clique. Termine com "Parar tudo".

### 7. Fechar

- [ ] **7.1** Durante uma execução, feche a janela pelo X. → Uma pergunta. "Continuar a execução" volta a ela.
- [ ] **7.2** Feche de novo e clique em "Parar e fechar". → O programa espera os agentes e fecha sozinho.
- [ ] **7.3** Abra, mude o tema e feche logo em seguida, sem execução. → Fecha sem pergunta.

### 8. Tela

- [ ] **8.1** Abra na menor janela, com o tema claro (comando abaixo), e faça uma execução até o fim. No primeiro pedido
  de permissão, só confira os botões. Depois, negue todos. → Nada fica fora da janela, e "Permitir" acende.

  ```powershell
  cargo run --release -p botbullpen-desktop --example demo -- --size 1024x640 --light
  ```

- [ ] **8.2** Repita com `--dark` no lugar de `--light`. → O mesmo.
- [ ] **8.3** Aperte Ctrl e + várias vezes, depois Ctrl e -, e Ctrl e 0. → Tudo cresce até um limite, diminui e volta ao
  tamanho normal.
- [ ] **8.4** Na menor janela, com o maior zoom, espere um pedido de permissão. → Ele diz que não cabe e o que fazer.
  "Permitir" fica apagado, e "Negar" funciona.
- [ ] **8.5** Abra com a equipe grande, à noite (comando abaixo). → Sete pessoas, céu escuro e luzes acesas. A
  barra embaixo do escritório mostra o que não cabe na janela.

  ```powershell
  cargo run --release -p botbullpen-desktop --example demo -- --large-team --hour 22:30
  ```

- [ ] **8.6** No Windows, mude a escala da tela para 150 % (Configurações, Sistema, Tela) e repita 5.3 e 6.1. Depois volte
  ao valor de antes. → Tudo maior, sem borrão, e os cliques acertam o lugar.
- [ ] **8.7** Com o tema "Do sistema", troque o tema do Windows. → A janela acompanha.
- [ ] **8.8** A cada atualização do Bevy ou do wgpu, abra uma vez com o DirectX 12 e outra com o Vulkan (comandos abaixo). → O
  escritório é igual nos dois: pessoas, móveis, paredes e céu nos mesmos lugares, sem faltar nada.

  ```powershell
  $env:WGPU_BACKEND = "dx12"
  cargo run --release -p botbullpen-desktop --example demo -- --large-team --hour 12:00 --less-movement
  $env:WGPU_BACKEND = "vulkan"
  cargo run --release -p botbullpen-desktop --example demo -- --large-team --hour 12:00 --less-movement
  Remove-Item Env:WGPU_BACKEND
  ```

  Repita em um monitor de 2560x1440, com a janela maximizada e a equipe normal (sem `--large-team`), ou com `--size 1000x640
  --scale 1.5`: ali cada par de pixels da arte ocupa 3 do monitor, e um shader amplia o escritório. Role, abra e feche um
  painel, minimize e volte. → As linhas têm todas a mesma grossura, nada treme e nada fica preto.

  Com o Windows em 100 %, abra também com a equipe grande e aperte Ctrl e `-` cinco vezes (50 %). Role até os quatro cantos,
  aperte mais três vezes e volte com Ctrl e `+`, um passo por vez. → Em todos os tamanhos o escritório enche o espaço dele, sem listras
  nem partes repetidas.

  ```powershell
  cargo run --release -p botbullpen-desktop --example demo -- --size 1600x900 --scale 1 --team 5x4 --hour 12:00
  ```

  Este passo é necessário porque nenhum teste automático desenha na placa de vídeo. O Bevy 0.20 usa o wgpu 30, que tem um
  defeito no DirectX 12: as imagens trocam de lugar. O programa desvia dele, e a correção (do naga) está no wgpu 31.
- [ ] **8.9** Abra com "Menos movimento" ligado (comando abaixo) e não mexa no mouse. → O escritório inteiro aparece sozinho.

  ```powershell
  cargo run --release -p botbullpen-desktop --example demo -- --less-movement
  ```
- [ ] **8.10** Abra com o DirectX 12 (comandos abaixo) e repita o 1.5. → Volta igual as três vezes, e a janela nunca fecha sozinha.
  Deixe esta janela aberta até o 8.13.

  ```powershell
  $env:WGPU_BACKEND = "dx12"
  cargo run --release -p botbullpen-desktop --example demo
  ```

- [ ] **8.11** Bloqueie a tela (tecla Windows e L), espere um minuto e entre de novo. → O escritório está inteiro, e as pessoas
  continuam se mexendo.
- [ ] **8.12** Suspenda o computador (Iniciar, Ligar/Desligar, Suspender), espere um minuto e ligue de novo. → O mesmo do 8.11, e
  o céu combina com a hora.
- [ ] **8.13** Em Configurações, Sistema, Tela, troque a resolução e depois a escala. Volte cada uma ao valor de antes. → A cada
  troca a janela se ajusta: nada cortado, nada preto, e os cliques acertam o lugar.
- [ ] **8.14** Feche a janela, rode os comandos abaixo e repita do 8.11 ao 8.13, agora com o Vulkan. → O mesmo.

  ```powershell
  Remove-Item Env:WGPU_BACKEND
  cargo run --release -p botbullpen-desktop --example demo
  ```

Os passos 8.15 a 8.20 são os movimentos da tela. Cada um dura menos de um quarto de segundo, e o texto já pode ser lido desde o
começo.

- [ ] **8.15** Clique em uma pessoa, em "Ampliar", em "Reduzir" e em "Fechar". → O painel entra pela direita, cresce até a
  esquerda, volta e sai. Atrás dele aparece o escritório, sem nenhum pedaço vazio.
- [ ] **8.16** Clique no projeto e depois no modo, na barra de cima. → Cada menu desce um pouco e aparece. Pare o mouse sobre o
  modo. → A dica aparece sem andar.
- [ ] **8.17** Repita o 3.3. → A pergunta sobe um pouco, e o fundo escurece junto. Cancele, troque o tema e espere. → As cores
  trocam de uma vez, e "Salvo" sobe no canto e depois só desaparece.
- [ ] **8.18** Repita o 6.11. → O aviso sai de trás da barra de cima. O escritório muda de lugar uma vez só.
- [ ] **8.19** Comece uma execução e olhe as placas. → Quando o estado muda, as palavras trocam na hora, e o fundo delas acende
  e apaga. No fim, feche o painel do resultado. → "Ver resultado" acende ao aparecer.
- [ ] **8.20** Repita o 8.15 com um pedido de permissão esperando. → O painel já aparece no lugar. Só o escritório rola até quem
  pede. Repita com "Menos movimento". → Nada se move, nem o escritório.

### 9. Só com o teclado

Solte o mouse. Tab avança, Shift+Tab volta, Enter ou Espaço aperta. O controle escolhido tem uma borda azul.

- [ ] **9.1** Abra os ajustes de uma pessoa, troque o tema, escreva um pedido e comece. → Tudo funciona.
- [ ] **9.2** Em um pedido de permissão, procure "Permitir" com Tab. → Não dá para chegar nele: só o mouse permite.
- [ ] **9.3** Chegue em "Negar" e aperte Enter. → O pedido é negado.
- [ ] **9.4** Mande corrigir e comece. → A correção termina em "Aprovado".

### 10. Casos ruins

- [ ] **10.1** Tire as fotos das telas de configuração (comando abaixo) e abra as que começam com
  `configuracoes-arquivo`. → Cada uma explica o que houve com o arquivo (estragado, não lido, de versão mais nova) e
  o que será guardado.

  ```powershell
  cargo run --release -p botbullpen-desktop --example demo -- --settings "$env:TEMP\fotos-do-botbullpen"
  ```

## Parte 2: com os agentes de verdade

Esta parte usa a pasta `botbullpen-teste`, ao lado
da pasta do BotBullpen. Não use um projeto importante. Se ela ainda não existe, crie:

```powershell
git init ..\botbullpen-teste
```

### 11. Abrir e conferir

```powershell
cargo run --release -p botbullpen-desktop
```

Não feche esse terminal: a janela fecha junto.

- [ ] **11.1** Abra o programa pela primeira vez neste computador. → A introdução abre sozinha. Em "Programas", o que já
  existe diz "Pronto" ou "Sem sessão", e o que falta diz "Falta instalar". Nada é instalado antes do seu clique.
- [ ] **11.1.1** Se faltar algum, clique em "Instalar tudo". → Uma linha por programa, um de cada vez. Um que falhar diz o
  motivo e não para os outros. **Nenhum instalador de verdade foi rodado nos testes: este passo é a primeira vez.** Quem
  cancela enquanto a linha diz "Conferindo..." não espera: ela passa para "Não conferido", e não para "Não instalou".
- [ ] **11.1.2** Em "Entrar", clique no botão de um programa. → Abre uma janela do próprio programa, e o navegador. Termine por
  lá e feche a janela. → A linha passa para "Com sessão" sozinha.
- [ ] **11.1.3** Feche a introdução e volte por Configurações, "Preparar os programas". → Ela abre em "Programas", e não oferece
  instalar o que já existe.
- [ ] **11.1.4** Abra a conferência, em Configurações. → Claude, Gemini e Git dizem "Pronto", com a versão de cada um. Se algum tiver problema, o painel diz o que fazer. O Codex pode dizer
  que não foi encontrado: ele só é preciso se alguém da equipe usar. O teste dele é o
  [roteiro do Codex](codex-roteiro.md).
- [ ] **11.2** Escolha a pasta `botbullpen-teste`. → O nome aparece na barra de cima, e a pasta do projeto fica "Pronto".
- [ ] **11.3** Mude o tema, espere "Salvo", feche e abra de novo. → O tema e o projeto continuam os mesmos.

### 12. Uma execução de verdade

- [ ] **12.1** Troque para "Manual", para o Claude perguntar antes de agir.
- [ ] **12.2** Escreva o pedido abaixo, clique em "Começar" e confirme.

  ```text
  Crie dois arquivos, um de cada vez: primeiro.txt com a palavra um, e segundo.txt com a palavra dois.
  ```

- [ ] **12.3** Quando o Implementador 1 pedir para criar `primeiro.txt`, leia tudo e clique em **"Permitir"**. → O arquivo
  aparece na pasta.
- [ ] **12.4** Quando ele pedir para criar `segundo.txt`, clique em **"Negar"**. → O arquivo não é criado. Se ele tentar de
  outro jeito, negue de novo.
- [ ] **12.5** Espere o fim. → Um resultado, com o diff só de `primeiro.txt`. "Reprovado" é normal: falta um arquivo.
- [ ] **12.6** Olhe os limites de uso na barra de cima. → Combinam com os da sua conta.

Se nenhum pedido aparecer em 12.3, as suas configurações do Claude já liberam essa ação. Anote isso.

### 13. Casos ruins

- [ ] **13.1** Clique na engrenagem e em "Ver a conferência". Desligue a internet, clique em "Conferir de novo" e tente uma
  execução. → A janela continua respondendo, e a execução termina com um motivo que dá para entender. Ligue a internet de
  novo.
- [ ] **13.2** Feche o programa. Guarde uma cópia das suas configurações e estrague o arquivo, com os dois comandos
  abaixo. Abra o programa. → Um aviso diz que o arquivo estava estragado, que tudo voltou ao padrão e onde está o antigo.

  ```powershell
  Copy-Item "$env:APPDATA\BotBullpen\settings.json" "$env:APPDATA\BotBullpen\settings.guardado.json"
  ```

  ```powershell
  Set-Content "$env:APPDATA\BotBullpen\settings.json" "estragado"
  ```

- [ ] **13.3** Feche o programa e devolva as suas configurações. Abra de novo. → Tudo como antes.

  ```powershell
  Move-Item -Force "$env:APPDATA\BotBullpen\settings.guardado.json" "$env:APPDATA\BotBullpen\settings.json"
  ```

- [ ] **13.4** Durante uma execução, feche a janela e clique em "Parar e fechar". → O programa fecha, e nenhum `claude`
  dele continua no Gerenciador de Tarefas.

## Parte 3: o instalador

Gere o arquivo com `pwsh installer/build.ps1`. Ele fica em `target/installer`.

### 14. Instalar, usar e remover

- [ ] **14.1** Mande o arquivo para o outro computador e abra. → Pode aparecer "O Windows protegeu o computador". Em "Mais
  informações", "Executar assim mesmo". O instalador abre em português, com o escritório ao lado.
- [ ] **14.2** Marque o atalho da área de trabalho e avance até o fim, com "Iniciar o BotBullpen" marcado. → Nenhuma senha é pedida. O
  programa abre sem nenhuma janela preta, nem ao começar um pedido. O ícone aparece nos dois atalhos.
- [ ] **14.3** Em Configurações, clique em "Abrir a pasta das licenças". → Abre a pasta com os dois arquivos.
- [ ] **14.4** Com o programa aberto, abra o instalador de novo e avance. → Ele diz que o programa está aberto e não o fecha.
  Feche o programa e clique em "Tentar Novamente". → Instala, e as suas configurações continuam.
- [ ] **14.5** Desinstale em "Aplicativos instalados" e responda "Não" à pergunta. → O programa e os atalhos somem, e
  `%APPDATA%\BotBullpen` continua.

## Resultados

### 26/12/2026: Parte 1, feita pelo Claude

No Windows 11, com a tela em 100 %. O mouse e o teclado foram simulados, com mensagens enviadas só para a janela da
demonstração. "Passou" quer dizer que o resultado foi visto na janela.

Foram duas compilações da demonstração, com `--release`: a do commit `1e5614c`, nos passos 2.1, 2.2, 2.6 e 3.1 a 3.4, e a do
`9c3d19f`, nos outros. Entre os dois commits só mudou um teste. O que veio depois do `9c3d19f` não foi visto aqui.

| Passos | Resultado | Observação |
|---|---|---|
| 1.1 a 1.4 | Passou | |
| 2.1 a 2.6 | Passou | A pasta foi escolhida na janela de verdade do Windows |
| 3.1 a 3.8 | Passou | O 3.6 mudou em 2026-12-27, com a sala livre, e foi visto de novo. O 3.8 novo só tem o teste automático |
| 4.1 e 4.2 | Passou | A chegada pela porta foi vista em 2026-12-27, na demonstração |
| 4.3 | Passou | Visto em 2026-12-27, na demonstração: a saída depois de "aprovado", quem fica depois de "reprovado", uma pausa do Orquestrador e a volta depois de 40 s minimizada |
| 5.1 a 5.7 | Passou | Em 5.3 e 5.4, os arquivos da pasta também foram conferidos |
| 6.1 a 6.3 | Passou | |
| 6.4 | Não feito à mão | Trocaria o que você tinha copiado. O teste automático `copy_gives_the_whole_tab_as_it_is_kept` confere o texto |
| 6.5 | Não feito nesta data | Abriu a pasta certa com um clique de verdade em uma etapa anterior |
| 6.6 a 6.11 | Passou | 2.3 a 2.5 e 6.9 a 6.11 foram feitos de novo, na ordem e na mesma janela |
| 7.1 a 7.3 | Passou | |
| 8.1 a 8.5 | Passou | Execução inteira em 1024x640, nos dois temas |
| 8.6 | Não feito | A escala do Windows não foi mudada. No lugar, uma cópia temporária da demonstração teve a escala 1,5 forçada na própria janela, e 5.3 e 6.1 passaram. Falta fazer com o Windows em 150 % |
| 8.7 | Não feito | O tema do Windows não foi mudado |
| 9.1 a 9.4 | Passou | Em 1024x640, com o maior zoom |
| 10.1 | Passou | |

Também com a janela da demonstração, fora dos passos: um arquivo de configurações preso por outro programa, um estragado e
um de versão mais nova, com a janela aberta. A janela avisou do primeiro e do último. O estragado foi guardado com outro
nome, e as configurações foram gravadas em um arquivo novo.

Não deu para testar com mensagens simuladas: permitir depois de minimizar e voltar, porque a janela não recuperou o foco,
e sem foco "Permitir" fica apagado, como deve. Confira você mesmo no passo 5.3: minimize a janela, volte e só então dê o
clique duplo.

### 26/12/2026: passos novos da Parte 1, feitos pelo Claude

Depois da tabela acima, a janela passou a abrir maximizada, ganhou a tela cheia e outros jeitos de fechar o painel. Entraram os
passos 1.5, 3.9 a 3.13 e 6.12, e o 1.1 mudou. Mesmo computador e mesmo jeito de testar: 100 %, `--release`, mensagens só para a
janela da demonstração. Os outros passos não foram repetidos por inteiro.

| Passos | Resultado | Observação |
|---|---|---|
| 1.1 | Passou | A janela nunca apareceu pequena. Já maximizada, ela aparece, some por uns 10 a 40 milésimos de segundo e volta: vem da biblioteca que abre a janela |
| 1.4 e 1.5 | Passou | Restaurada, tem 1280x800 por dentro. Minimizada e aberta de novo, volta maximizada. Os botões foram trocados por ordens do Windows com o mesmo efeito |
| 3.9 | Passou | Também abrindo já em tela cheia (`--full-screen`) e ligando com a janela pequena: ao desligar, fica maximizada |
| 3.10 a 3.13 | Passou | Também com o painel ampliado, um menu e uma pergunta abertos |
| 6.12 | Passou | Nenhum arquivo da pasta mudou. A janela estava sem o foco do Windows, então "Permitir" ficou apagado o tempo todo |

Não deu para ver na janela: permitir com um clique depois de fechar e abrir o painel, porque a janela não recebeu o foco. Os
testes `closing_never_answers_a_request_and_a_click_brings_it_back` e `after_closing_the_end_of_the_request_has_to_be_seen_again`
conferem isso. Confira você mesmo no passo 6.12: abra o painel de novo e clique em "Permitir".

### Parte 2

| Passos | Resultado | Observação |
|---|---|---|
| 11.1 a 13.4 | Não feito | Precisa das suas contas e do seu clique. Preencha aqui quando fizer |

O que os testes automáticos já conferem desta parte, com agentes e arquivos de mentira:

| Passo | Teste |
|---|---|
| 11.3 | `the_newest_recent_project_is_chosen_at_the_start` e `closing_right_after_a_change_keeps_it` |
| 13.1 | `what_nobody_could_tell_stops_nothing`: só a conferência sem resposta, não a execução |
| 13.2 | `a_broken_file_opens_with_the_defaults_and_a_change_makes_a_new_one` |
| 13.4 | `closing_during_a_run_asks_and_then_waits_for_the_end` |

### Parte 3

| Passos | Resultado | Observação |
|---|---|---|
| 14.1 a 14.5 | Não feito | Precisa do outro computador e do programa instalado. Preencha aqui quando fizer |
