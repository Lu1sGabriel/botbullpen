# BotBullpen: desenho da interface (etapa 2)

Data: 25/12/2026. Situação: **aprovado pelo usuário em 25/12/2026**.

Complementa o [desenho da primeira versão](2026-12-24-botbullpen-design.md), que continua valendo. Este
documento cobre só a etapa 2: a janela com painéis e botões. Os bonecos animados são a etapa 3.

O que está marcado com **(proposta)** não foi pedido pelo usuário: foi sugerido na conversa ou definido aqui, e
pode ser trocado.

**Mudança de 26/12/2026:** a pedido do usuário, os bonecos animados entram já nesta etapa, em pixel art. O escritório
e o visual seguem o [desenho do escritório em pixel art](2026-12-26-botbullpen-pixel-office-design.md), que vale no
lugar do que este documento diz sobre eles.

## Para que serve

Usar o BotBullpen com o mouse, sem terminal, e conferir por conta própria o que cada agente fez. Quem usa é o
dono e um amigo, cada um na própria máquina e com as próprias contas.

## Objetivos

1. Fazer pela janela tudo o que o exemplo de console faz, e escolher a equipe.
2. Ver de relance quem trabalha, quem espera e quem precisa do usuário.
3. Decidir um pedido de permissão sabendo exatamente o que será feito.
4. Ler o plano, o diff, as revisões e o que ninguém revisou.

## Fora desta etapa

- Bonecos, animações, "descansando" e "trancado na sala" (etapa 3).
- Tela de histórico: há só um botão que abre a pasta dos registros.
- Texto dos agentes com formatação (Markdown): aparece como texto simples.
- Codex, implementadores em paralelo, vários projetos ao mesmo tempo, som, instalador, commit ou push pelo
  programa.
- Tradução: a tela é só em pt-BR, mas todos os textos ficam em um só módulo.

## O que não pode acontecer

- Um clique dado para um pedido decidir outro.
- "Aprovado" aparecer sem a lista do que ninguém revisou ao lado.
- A janela travar enquanto um agente trabalha.
- Fechar a janela e deixar um agente trabalhando.
- O texto de um agente se passar por texto do programa.

## A janela

Escolha do usuário: **o escritório é a tela, e o painel abre ao lado**.

```text
+--------------------------------------------------------------------------------+
| [pasta] meu-projeto   Automático v   Claude 5h 40% sem 22%   Gemini ...  PARAR |
+----------------------------------------------+---------------------------------+
|                                              | Orquestrador Implementador ...  |
|   [Orquestrador]  [Implementador]  [Revisor] |                                 |
|     terminou      PRECISA DE VOCÊ  esperando | mensagens, ferramentas, pedido  |
|                                              | de permissão ou resultado       |
|                         [+]                  |                       [ampliar] |
+----------------------------------------------+---------------------------------+
| Escreva o pedido...                                                  [Começar] |
+--------------------------------------------------------------------------------+
```

- **Barra de cima:** projeto, modo, limites de cada agente usado na equipe, engrenagem (configurações) e
  "Parar tudo".
- **Escritório:** uma mesa por papel. Nesta etapa são formas simples com nome, agente, modelo e estado. O
  estado tem texto e ícone, nunca só cor.
- **Painel lateral:** a pessoa escolhida, ou o resultado. Pode ser ampliado para a janela toda e fechado. No
  topo há uma aba por papel, então tudo também se alcança pelo teclado.
- **Barra de baixo:** o pedido, com várias linhas. Fica travada durante uma execução.
- Tamanho mínimo da janela: 1024 x 640. **(proposta)**

### Estados de uma mesa

| Estado | Quando |
|---|---|
| Esperando | ainda não começou nesta execução |
| Trabalhando | do evento `Started` até o fim |
| Precisa de você | há um pedido de permissão sem resposta |
| Terminou | evento `Finished` |
| Falhou | evento `Failed`, com o motivo no painel |
| Parado | a execução foi parada antes de ele terminar |
| Limite esgotado | o agente parou por falta de cota, ou falhou com um limite em 100%. Mostra o horário de renovação, no fuso do computador, e oferece escolher outro agente para o papel |

O aviso de limite que deixa o agente seguir (`Notice::LimitReached`) é só uma mensagem: a mesa continua
"trabalhando".

## Como se usa

### Verificação inicial
Ao abrir, e por um botão nas configurações, o programa confere Claude, Gemini e Git: instalado, versão aceita
e, nos agentes, login feito. Cada item mostra o resultado e o que fazer. Instalar, atualizar e entrar na conta levam a
"Preparar os programas" (ver `2026-12-26-botbullpen-introducao-design.md`), e nenhum texto manda abrir um terminal. O
programa não faz o login: abre o da própria ferramenta. A conferência roda fora da tela, e o usuário pode continuar
mexendo. Cada item termina em um de três resultados:

| Resultado | Efeito |
|---|---|
| Pronto | nenhum |
| Com problema (não instalado, versão antiga demais, sem login) | impede "Começar", se a equipe precisar dele |
| Não deu para conferir (sem resposta, sem internet) | só avisa |

Só o Claude tem versão mínima. Do Gemini e do Git a tela mostra a versão encontrada e, no Gemini, a testada.

### Projeto
Um botão abre a janela de pastas do sistema. O programa guarda os 8 últimos projetos **(proposta)**. Uma pasta
que não está em um repositório Git é recusada na hora, com a explicação.

### Equipe
Clicar em uma mesa abre a pessoa no painel, com duas abas: **Mensagens** e **Ajustes**. Antes da primeira
execução abre em Ajustes; depois, em Mensagens, que continuam lá até a próxima execução. Durante uma execução,
os ajustes ficam só para leitura.

Ajustes: agente, modelo (texto livre; vazio usa o padrão do agente) e instruções, com um botão para voltar ao
texto original. `+` acrescenta implementador ou revisor. O último de cada tipo não pode ser removido. Se o mesmo
agente implementa e revisa, aparece um aviso.

A escolha vale para todos os projetos e é guardada. **(proposta)**

### Antes de começar
Na primeira execução em cada projeto, a janela avisa que o pedido, o plano e o diff vão para os serviços dos
agentes, e pede confirmação. **(proposta)**

### Durante a execução
- As mensagens aparecem no painel da pessoa, na ordem. Se o usuário rolar para cima, a tela não pula para o fim.
- O painel troca sozinho só quando chega um pedido de permissão ou o resultado. **(proposta)**
- Avisos do núcleo (`Notice`, `Blocked`, `ManualModeFallback`) aparecem em português, no meio das mensagens.
- São guardadas as últimas 2.000 entradas de cada papel. Se alguma sair, o painel diz isso. **(proposta)**

### Pedido de permissão
- O painel abre no pedido, a mesa fica destacada e, se a janela não estiver em foco, o ícone pisca na barra de
  tarefas.
- O pedido aparece inteiro, seja qual for o tamanho: papel, agente, ferramenta e detalhes em fonte de largura
  fixa. O limite de 8.000 caracteres é só do console. No pedido e nos nomes de arquivo, vale a regra
  rigorosa do console: todo caractere que pode enganar aparece como código.
- **"Permitir" só é liberado** depois de o fim do texto ter aparecido na tela e de meio segundo de o pedido estar
  visível. "Negar" está sempre liberado.
- "Permitir" só funciona com o mouse, e apertar e soltar o botão precisam ser no mesmo pedido. É a regra do
  projeto ("só com um clique do usuário") e a única exceção ao uso por teclado. "Negar" funciona dos dois jeitos.
- Com vários pedidos, aparece um por vez, com a quantidade na fila.
- Perto de "Negar" há o aviso de que o Gemini costuma parar no primeiro "não".
- Um pedido que o agente abandonou, ou cujo tempo acabou, sai da tela com um aviso. Hoje o núcleo não conta
  isso à tela (ver "Mudanças no núcleo").

### Resultado
O painel mostra o resultado em português, com cor, ícone e texto, e logo abaixo, sempre abertos:
- o que mudou e nenhum revisor viu (`not_shown`);
- o que mudou no Git durante a execução (`git_changes`).

Abas: **Diff**, **Plano**, **Revisões** (a resposta original de cada um) e **Resumo do implementador**. O diff usa
cor e os sinais `+` e `-`. Um botão abre a pasta do registro.

| Resultado | O que a tela oferece |
|---|---|
| Aprovado | conferir as abas e as listas |
| Reprovado | "Mandar corrigir" |
| A revisão não aconteceu | o motivo, e o aviso de que o trabalho está no projeto sem revisão |
| Nada mudou | a última resposta do implementador |
| Falhou | o motivo, o aviso de que pode haver trabalho pela metade e o diff do que foi feito, quando existir |
| Parado | o mesmo aviso. Não há diff nem listas: calcular isso faria o "Parar tudo" demorar |

**Mandar corrigir (proposta).** Mostra o pedido original, só para leitura, e preenche a barra de baixo com as
críticas dos revisores que reprovaram. O usuário edita as críticas e clica em "Começar". Nada volta sozinho.

- **O revisor confere tudo desde o primeiro pedido**, e não só a correção: o diff e as listas partem do retrato
  tirado antes da primeira execução. Assim, um trabalho reprovado nunca vira "aprovado" sem ser revisto.
- Em uma segunda correção, o pedido original continua sendo o primeiro, com as críticas da última revisão.
- O que o usuário editar entre as execuções também entra no diff, e a tela diz isso.
- O retrato fica guardado enquanto o programa estiver aberto e nenhum outro pedido começar. Sem ele, o botão não
  aparece.

### Parar e fechar
- "Parar tudo" cancela a execução e nega o que estiver pendente. O botão mostra "Parando..." até o núcleo
  terminar.
- Fechar a janela durante uma execução pergunta antes. Com a confirmação, o programa cancela, espera o núcleo
  terminar e fecha. Depois de 10 segundos, oferece fechar mesmo assim **(proposta)**, avisando que revisões
  prontas se perdem e, se o Gemini estiver trabalhando, que o `agy` pode retomar essa conversa sozinho depois. No
  Windows, os agentes terminam junto.

### Avisos
Ação pequena (salvar, copiar) mostra um aviso curto que some sozinho. Permissão, erro e resultado ficam até o
usuário agir.

### Configurações
Tema (claro, escuro ou o do sistema), "menos movimento", caminho do `claude` e do `agy`, a verificação e os
conectores do Claude nos implementadores.

Os conectores vêm desligados. Ligar mostra o aviso de custo e de alcance a serviços externos, e enquanto
estiverem ligados há um sinal na barra de cima. A opção não vale para o Gemini, que sempre carrega os que o
usuário configurou nele: a tela diz isso quando ele é implementador.

## Visual

- Dois temas, com cores, espaços, raios e durações em um só lugar.
- Contraste mínimo WCAG AA, foco visível e uso por teclado. Botão só com ícone tem dica e nome acessível.
- Transições de 200 a 400 ms, desligadas quando o usuário escolher "menos movimento" nas configurações.
- Arte própria. Nada copiado de outros jogos.

## Construção

### Caminhos considerados

| Caminho | A favor | Contra | Decisão |
|---|---|---|---|
| Pacote separado no mesmo repositório | O núcleo e os testes dele não compilam o Bevy | Um `Cargo.toml` a mais | **Escolhido** |
| Tudo no pacote atual | Menos arquivos | Todo teste do núcleo compila o Bevy | Recusado |
| Interface como opção de compilação | Um pacote só | Fácil testar a combinação errada | Recusado |

### Peças

```text
desktop/ (pacote novo)
  estado da tela    sem Bevy nem egui: recebe eventos e cliques, decide o que mostrar
  ligação           uma thread chama run_sequence; os eventos chegam por um canal e acordam a janela
  tela              Bevy desenha o escritório; bevy_egui desenha barras e painéis a partir do estado
  textos            tudo o que aparece em pt-BR
  configurações     lê e grava o arquivo do usuário
src/ (núcleo, como hoje)
```

- O **estado** tem as regras que importam para a segurança (qual pedido um clique decide, quando "Permitir" é
  liberado, o que acompanha "Aprovado"), para ser testado sem janela.
- A thread da janela nunca espera: lê o canal com `try_recv`, um número limitado de eventos por quadro. O canal
  tem lugar para mais de um evento.
- A janela só é redesenhada quando algo muda (`WinitSettings` no modo de aplicativo do Bevy), e a thread da execução
  a acorda.
- O texto dos agentes entra na tela só como texto: sem link clicável, imagem ou comando. Em mensagens, plano,
  revisões e diff, acentos, travessões e outros alfabetos aparecem normais; só caracteres invisíveis, de controle ou
  que mudam a direção do texto viram código.

### Configurações guardadas
Um JSON na pasta de dados do usuário (`%APPDATA%\BotBullpen\settings.json` no Windows): tema, equipe, últimos
projetos, modo, conectores, "menos movimento", caminhos e projetos já avisados. Sem senha, token ou texto de
pedidos. Se o arquivo estiver quebrado, o programa avisa, guarda uma cópia e usa os valores padrão.

### Registro de falhas
Um arquivo de log na mesma pasta, em inglês e com tamanho limitado (o antigo é substituído), e a captura de
falhas inesperadas do programa. Sem pedidos, textos de agentes, conteúdo de arquivos ou dados da conta. As
configurações têm um botão que abre a pasta. É exigência das regras de Rust do usuário.

### Mudanças no núcleo
1. Conferir um agente sem executar uma tarefa: instalado, versão, login e limites de uso. Do Claude, usar
   `claude auth status`, aproveitando só se há login: o resto da resposta tem dados da conta e é descartado. Do
   Gemini, a consulta de limites que já existe; confirmar na implementação como ela responde sem login.
2. Avisar quando um pedido de permissão deixa de valer, com uma identificação por pedido.
3. Oferecer à tela a conferência de "esta pasta é um repositório Git utilizável".
4. Mover do exemplo de console para um lugar comum a regra que mostra caracteres enganosos como código.
5. Devolver à tela, da memória, o plano, o diff, as revisões com o veredito de cada uma e a última resposta de cada
   implementador. A tela não os lê da pasta do registro, onde os agentes podem escrever.
6. Devolver o diff também quando um implementador falha e o retrato puder ser tirado.
7. Aceitar uma execução de correção, que parte do retrato da primeira.

O exemplo de console continua funcionando.

**Pré-requisito:** as correções da caça a bugs estão no projeto sem commit. Precisam virar commits antes da
primeira tarefa, para o plano partir delas.

## Bibliotecas

**Nenhuma foi instalada.** Precisam da aprovação do usuário, com a conferência completa (segurança, licença,
manutenção, `unsafe`, `build.rs`, MSRV, tamanho e tempo de compilação) na primeira tarefa do plano.

| Biblioteca | Versão | Licença | Para quê |
|---|---|---|---|
| `bevy` (sem os padrões, com `2d`) | 0.20.1 | MIT ou Apache-2.0 | Janela e escritório |
| `bevy_egui` | 0.43.2, para Bevy 0.20 | MIT | Barras, painéis e botões |
| `rfd` | 0.18.0 | MIT | Janela de escolher pasta |
| `jiff` | 1.1.1 | MIT ou Unlicense | Mostrar o horário de renovação no fuso do computador |

Com as três primeiras, o `Cargo.lock` passa de 39 para cerca de 600 pacotes, contando os de outros sistemas (medido em
25/12/2026, antes de cortar opções). As versões duplicadas já são só aviso no `deny.toml`. Vulnerabilidades e licenças
continuam bloqueando, e a lista de licenças aceitas vai precisar crescer: cada uma nova é mostrada ao usuário.

## Testes

- **Estado da tela, automáticos:** clique duplo com dois pedidos na fila, pedido que expira, permitir antes da
  hora, parar com pedido pendente, resultado sempre com as listas, fechar durante a execução, equipe inválida.
- **Correção, no núcleo:** o diff traz o trabalho da primeira execução e o da correção.
- **Ligação:** uma execução inteira com agentes falsos, sem janela.
- **Configurações:** arquivo ausente, quebrado e de versão anterior.
- **Janela, à mão:** um roteiro escrito, nos dois temas, com escala do Windows em 100% e 150%, só com o teclado, e
  uma execução real com um "Permitir" e um "Negar" do usuário.

## Fica a critério de quem implementa

Desenho das mesas, cores exatas, ícones, medidas dos painéis, nomes e divisão dos módulos, formato interno do
arquivo de configurações.

## Riscos

- O Bevy e o `bevy_egui` mudam de API a cada versão: as versões ficam fixas.
- Piscar o ícone na barra de tarefas depende de acesso à janela do `winit`, que a documentação do Bevy chama de
  temporário. Se não der, fica só o destaque dentro da janela, e o usuário é avisado.
- Leitor de tela depende de uma opção do `bevy_egui` que vem desligada: será ligada e testada, sem promessa.
- Só o Windows será testado.
