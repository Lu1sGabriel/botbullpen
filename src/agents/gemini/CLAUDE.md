# Módulo `agents::gemini`

## O que é
O adaptador do Antigravity CLI (`agy`), que roda o Gemini. Usa o programa que o usuário já tem
instalado, com a conta dele.

## O que faz
- `protocol.rs`: monta e traduz as mensagens do Agent Client Protocol (ACP) versão 1, que são JSON-RPC,
  uma por linha. Escolhe o modo da sessão e a resposta de cada pedido de permissão. Não faz entrada nem
  saída.
- `project_files.rs`: recusa o projeto cujos arquivos fazem o `agy` rodar comandos.
- `limits.rs`: executa `agy usage --json` e traduz os limites de uso.
- `session.rs`: `GeminiAgent`, que executa uma tarefa: inicia `agy acp`, abre a sessão, escolhe modelo e
  modo, envia o pedido, segue as mensagens até a resposta e encerra a sessão.

## Por que existe
Para que os pedidos de permissão do Gemini virem um clique do usuário, sem terminal, e para que o resto
do programa não conheça o protocolo do `agy`. Por padrão o Gemini é o revisor.

## Regras de permissão
- Só `Decision::Allow`, recebido no canal daquele pedido, libera, e só uma vez (`allow_once`).
  `allow_always` nunca é escolhido. A opção é achada pelo `kind`. Pedido sem `allow_once` é negado com
  `Blocked`, sem perguntar: o clique não teria o efeito que a tela promete.
- Canal fechado nega. Cancelamento, fim da execução e pedido retirado pelo agente (`$/cancel_request`)
  cancelam. O pedido retirado também emite `PermissionEnded`, mesmo que o usuário tenha acabado de decidir.
- No protocolo, o pedido pode trazer só o que mudou na ferramenta. O adaptador guarda o que já foi dito
  de cada `toolCallId` da nossa sessão, também depois de uma negação, e mostra tudo junto. Sem entrada nem
  conteúdo, o título só basta para `read`, `search`, `think` e `fetch`. Qualquer outro tipo, ou nenhum, é
  negado com `Blocked`: o usuário não veria o que está aprovando. O pedido de um subagente depende só do que ele mesmo traz. Na
  1.6.4, os pedidos capturados de arquivo e de comando trazem tudo.
- Vários pedidos podem esperar ao mesmo tempo, cada um com o próprio canal. Enquanto isso o adaptador
  continua lendo o agente e olha as decisões a cada 50 ms, porque a biblioteca padrão não espera as duas
  coisas juntas.
- Tarefa só de leitura usa o modo `plan`, nega sem perguntar e emite `Blocked`.
- O pedido só é enviado depois que o agente confirma o modo (`current_mode_update` ou
  `config_option_update` da categoria `mode`). Só `auto` recusado vira `default`, com o evento
  `ManualModeFallback`. Qualquer outra recusa ou troca de modo é erro.

## Arquivos do projeto que rodam comandos
- Medido na 1.6.4, no Windows: hooks `SessionStart` e `PreInvocation` de `.agents/hooks.json` rodaram em
  uma tarefa só de leitura, sem pedido. Um implementador poderia deixar esse arquivo para o revisor.
- Antes de cada início do `agy` (a tarefa e a consulta de limites), `check_project_files` olha a pasta da
  tarefa e cada pasta acima, até o repositório mais externo. Em `.agents`, `.agent`, `_agents` e `_agent` só
  são aceitos os nomes que a documentação descreve como texto (`rules`, `rules.json`, `skills`,
  `skills.json`, `AGENTS.md`, `GEMINI.md`), a pasta `workflows` só com arquivos `.md` (a documentação cita
  também workflows em Python) e arquivos comuns de qualquer pasta (`README.md`, `.gitignore`, `.gitkeep`,
  `.DS_Store`, `Thumbs.db`). Qualquer outro item, ou um `.gemini/config.json`, recusa o início
  (`UnsafeProjectFile`), mesmo sem prova de que rode comandos. Uma pasta que não pode ser lida também
  (`ProjectFolderNotReadable`). Custo: um projeto com plugins ou subagentes nessas pastas não roda com o
  Gemini até que o usuário os tire.
- Medido uma vez de cada jeito na 1.6.4: hooks gravados depois de a sessão ficar pronta, mas antes do
  primeiro pedido, rodaram; gravados no meio do turno, depois da primeira ferramenta, não rodaram naquela
  sessão. Então um implementador não ganha comandos na própria sessão com esse arquivo, e a próxima é
  recusada.
- Medido uma vez na 1.6.4: com hooks na pasta da tarefa e em duas pastas acima, e um `.git` com um `HEAD`
  vazio na pasta da tarefa, só rodaram os da própria pasta. O `agy` para no `.git` mais próximo, mesmo que o
  Git não o aceite. A nossa busca continua até o mais externo, porque um agente poderia criar esse `.git`, e
  outra versão pode olhar mais longe. Custo: um submódulo é recusado pelos hooks do repositório de fora.
- Se a pasta da tarefa é um atalho, são olhadas as pastas acima do atalho e as acima do destino.
- Limites: as configurações pessoais do `agy` não são olhadas, e sobra a janela entre a conferência e o
  primeiro pedido (perto de 2 segundos), em que outro programa poderia gravar o arquivo.

## Limites do `agy` (observados na 1.6.4)
- **O modo `plan` não protege.** Ele só pede ao modelo que planeje antes. Quem protege a tarefa só de
  leitura é a nossa negação, e o `agy` só pergunta o que as configurações do usuário mandam perguntar:
  uma regra `allow` ou `toolPermission: "always-proceed"` libera sem pedido.
- **Edição na pasta temporária do sistema não gera pedido**, nem no modo `default`. Não use essa pasta
  como projeto.
- **Um pedido negado encerra o turno**, com `end_turn` e em geral sem texto. Se o turno acaba sem texto
  depois de uma negação, sem nova ferramenta no meio, a execução termina com o erro `StoppedAfterDenial`.
  No modo manual, então, um "não" costuma encerrar a implementação pela metade.
- **No modo `plan` o modelo pode escrever um plano e pedir aprovação, em vez de responder.** O plano fica
  na pasta de dados do `agy`, não no projeto. O texto do pedido de uma tarefa só de leitura precisa dizer
  para não executar comandos, não escrever arquivos, não criar plano e responder direto.
- **Servidores MCP do usuário são sempre carregados**, mesmo com `mcpServers: []`, e não há opção para
  desligá-los em uma sessão: `agy --settings ... acp` é aceito, mas ignorado. Por isso
  `use_mcp_servers` não tem efeito aqui. As ferramentas deles pedem permissão no modo `default`, e a
  tarefa só de leitura nega. O usuário pode bloqueá-las com a regra `mcp(*)` em `permissions.deny`, nas
  configurações do `agy`.

## Fim da execução
- `agy acp` não usa o servidor compartilhado (`agy server`): cada processo tem o próprio servidor
  interno. Encerrar o nosso processo não afeta as outras sessões do usuário.
- No encerramento normal, quem encerra os programas iniciados pelos comandos é o próprio `agy`, não nós.
  Medido na 1.6.4, no Windows: pararam um programa em primeiro plano, um em segundo plano, um
  `npm run dev`, um cujo pai já tinha saído e um servidor MCP que ignora o fim da entrada. Os casos foram
  medidos no cancelamento, no fim normal do turno ou nos dois. Uma versão nova do `agy` pode mudar isso.
- O que sobrar depois da saída dele, ou se ele for encerrado à força, segue a regra de `process.rs`: no
  Windows termina junto.
- Mas uma conversa encerrada à força fica marcada como interrompida, **mesmo depois de uma resposta
  normal**, e o `agy server` a executa de novo quando inicia. Por isso toda execução termina assim:
  `session/close`, espera da resposta, pausa de 1,5 s, fim da entrada e espera da saída.
- `session/close` para o turno, os comandos em segundo plano e os pedidos pendentes. A pausa existe porque
  a resposta vem antes de o `agy` gravar que os comandos em segundo plano terminaram.
- Tudo isso leva perto de 2 segundos e no máximo 5. Depois o processo é encerrado à força.
- Quem cancela precisa esperar `run` voltar antes de fechar o programa. Se o BotBullpen for encerrado no
  meio de um turno, o trabalho para, mas a conversa fica marcada como interrompida.

## Limites de uso
- Depois de uma resposta ou de um erro do agente, e com a conversa já encerrada, o adaptador roda
  `agy usage --json` na pasta da tarefa. Ele não cria conversa nem gasta tokens. Levou de 3 a 4 segundos.
- A saída é uma linha: `command.data.groups[].buckets[]`, com `window` (`5h` ou `weekly`),
  `remaining_fraction` e `reset_time`, que pode faltar. Só vale o grupo `Gemini Models`. Usado = 100 menos
  o restante. Data vazia ou de 1970 é sem data.
- O programa imprime a linha e sai sozinho pouco depois; o adaptador espera a saída, dentro do mesmo
  limite. Passado o limite, ou no cancelamento, o processo é encerrado.
- Na conferência inicial, limites recebidos querem dizer que há login. Como `agy usage` responde sem login **não
  foi verificado**: seria preciso sair da conta. A documentação só diz que uma execução sem terminal e sem login
  termina com `authentication required`, no erro e no campo `error` do JSON
  (<https://antigravity.google/docs/cli/headless>). Esse texto só vira `LoginRequired` se for a
  mensagem inteira: uma linha do erro, com ou sem `Error: ` antes, ou o campo `error` exato. No meio de outra
  frase, ele pode ser de um servidor MCP ou de um proxy. Qualquer outra falha deixa o login como desconhecido.
- A documentação cita `agy login --status`, que sai com 0 com login e 1 sem
  (<https://antigravity.google/docs/cli/install>). Não é usado: não diz desde qual versão existe, e em uma versão
  que não conheça a opção o comando poderia começar um login.
- Medido em uma pasta vazia: o comando não deixa nenhum arquivo nela. Isso importa porque um arquivo
  novo no projeto invalidaria a revisão.

## Mensagens
- A resposta é o texto depois da última ferramenta. O texto de antes vira evento, mas não faz parte dela:
  assim, um turno cortado por uma negação não parece uma resposta.
- Só `stopReason: "end_turn"` é resposta. Qualquer outro motivo é erro. Resposta vazia só é erro depois de
  uma negação.
- O texto entre duas ferramentas tem limite de 1 MiB (`AnswerTooLong`): ele chega em pedaços, e o limite
  por linha não o segura.
- O erro ACP -32000 vira `LoginRequired`. Os outros ficam como `Agent`, com o texto do `agy`.
- Pedaços de texto com outro `messageId` começam em outra linha. Sem isso, o veredito ficaria colado no
  texto anterior. Ao lado de um pedaço sem `messageId` nunca há quebra: no pior caso falta o veredito, mas
  meia frase nunca vira uma aprovação.
- O `agy` tem 60 segundos, no total, para ficar pronto para o pedido (iniciar, abrir a sessão, trocar o
  modelo e confirmar o modo). Depois disso a execução termina com erro. O turno não tem limite de tempo.
- O `initialize` pede dois avisos opcionais do ACP: `notice` (vira `Notice::Warning`, menos os de nível
  `info`) e `compaction_update`. Quando o começo da conversa vira um resumo, a tarefa só de leitura termina
  com `ContextLost`, porque o texto a revisar estava lá; a que edita só avisa. Se o `agy` os envia, não
  sabemos: nenhum foi capturado.
- Atualizações de outras sessões (subagentes) são ignoradas; os pedidos de permissão deles, não.
- O modelo é escolhido pela opção de sessão da categoria `model`, com um nome de `agy models`. Modelo
  recusado, agente sem essa opção ou resposta que informa outro modelo é erro. O `agy` informa
  `gemini-4-carbon-low` como modelo `gemini-4-carbon` e nível `low`, em duas opções.
- `tests/fixtures/gemini/` tem execuções reais da versão 1.6.4, sem dados pessoais. O texto do raciocínio
  foi trocado, e as mensagens que nenhum teste usa foram retiradas.
- Documentação: <https://agentclientprotocol.com/protocol/v1/overview> e
  <https://antigravity.google/docs/ide/extensions/acp>.
