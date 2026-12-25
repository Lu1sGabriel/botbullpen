# Módulo `agents::gemini`

## O que é
O adaptador do Antigravity CLI (`agy`), que roda o Gemini. Usa o programa que o usuário já tem
instalado, com a conta dele.

## O que faz
- `protocol.rs`: monta e traduz as mensagens do Agent Client Protocol (ACP) versão 1, que são JSON-RPC,
  uma por linha. Escolhe o modo da sessão e a resposta de cada pedido de permissão. Não faz entrada nem
  saída.
- `limits.rs`: executa `agy usage --json` e traduz os limites de uso.
- `session.rs`: `GeminiAgent`, que executa uma tarefa: inicia `agy acp`, abre a sessão, escolhe modelo e
  modo, envia o pedido, segue as mensagens até a resposta e encerra a sessão.

## Por que existe
Para que os pedidos de permissão do Gemini virem um clique do usuário, sem terminal, e para que o resto
do programa não conheça o protocolo do `agy`. Por padrão o Gemini é o revisor.

## Regras de permissão
- Só `Decision::Allow`, recebido no canal daquele pedido, libera, e só uma vez (`allow_once`).
  `allow_always` nunca é escolhido. A opção é achada pelo `kind`; se faltar, o pedido é cancelado.
- Canal fechado nega. Cancelamento, fim da execução e pedido retirado pelo agente (`$/cancel_request`)
  cancelam. Pedido sem descrição (nem título, nem entrada, nem conteúdo) recebe erro, sem perguntar ao
  usuário: ele não veria o que está aprovando.
- Vários pedidos podem esperar ao mesmo tempo, cada um com o próprio canal. Enquanto isso o adaptador
  continua lendo o agente e olha as decisões a cada 50 ms, porque a biblioteca padrão não espera as duas
  coisas juntas.
- Tarefa só de leitura usa o modo `plan`, nega sem perguntar e emite `Blocked`.
- O pedido só é enviado depois que o agente confirma o modo (`current_mode_update`). Só `auto` recusado
  vira `default`, com o evento `ManualModeFallback`. Qualquer outra recusa ou troca de modo é erro.

## Limites do `agy` (observados na 1.6.4)
- **O modo `plan` não protege.** Ele só pede ao modelo que planeje antes. Quem protege a tarefa só de
  leitura é a nossa negação, e o `agy` só pergunta o que as configurações do usuário mandam perguntar:
  uma regra `allow` ou `toolPermission: "always-proceed"` libera sem pedido.
- **Edição na pasta temporária do sistema não gera pedido**, nem no modo `default`. Não use essa pasta
  como projeto.
- **Um pedido negado encerra o turno**, com `end_turn` e em geral sem texto. A resposta fica vazia, e uma
  revisão vazia não tem veredito.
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
- Se o `agy` não responder e for encerrado à força, vale a regra de `process.rs`: no Windows, os
  descendentes vão junto, menos aqueles cujo pai já saiu.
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
- Medido em uma pasta vazia: o comando não deixa nenhum arquivo nela. Isso importa porque um arquivo
  novo no projeto invalidaria a revisão.

## Mensagens
- A resposta é o texto depois da última ferramenta. O texto de antes vira evento, mas não faz parte dela:
  assim, um turno cortado por uma negação não parece uma resposta.
- Só `stopReason: "end_turn"` é resposta. Qualquer outro motivo é erro. Resposta vazia não é erro.
- Pedaços de texto com outro `messageId` começam em outra linha. Sem isso, o veredito ficaria colado no
  texto anterior. Ao lado de um pedaço sem `messageId` nunca há quebra: no pior caso falta o veredito, mas
  meia frase nunca vira uma aprovação.
- O `agy` tem 60 segundos, no total, para ficar pronto para o pedido (iniciar, abrir a sessão, trocar o
  modelo e confirmar o modo). Depois disso a execução termina com erro. O turno não tem limite de tempo.
- Atualizações de outras sessões (subagentes) são ignoradas; os pedidos de permissão deles, não.
- O modelo é escolhido pela opção de sessão da categoria `model`, com um nome de `agy models`. Modelo
  recusado, agente sem essa opção ou resposta que informa outro modelo é erro. O `agy` informa
  `gemini-4-carbon-low` como modelo `gemini-4-carbon` e nível `low`, em duas opções.
- `tests/fixtures/gemini/` tem execuções reais da versão 1.6.4, sem dados pessoais. O texto do raciocínio
  foi trocado, e as mensagens que nenhum teste usa foram retiradas.
- Documentação: <https://agentclientprotocol.com/protocol/v1/overview> e
  <https://antigravity.google/docs/ide/extensions/acp>.
