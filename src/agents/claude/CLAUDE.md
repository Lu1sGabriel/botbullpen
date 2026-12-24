# Módulo `agents::claude`

## O que é
O adaptador do Claude Code. Usa o programa `claude` que o usuário já tem instalado, com a conta dele.

## O que faz
- `protocol.rs`: monta os argumentos do programa e traduz cada mensagem `stream-json` para um
  `ClaudeSignal`. Não faz entrada nem saída.
- `hook_server.rs`: servidor HTTP local que recebe os pedidos de permissão (hook `PermissionRequest`) e
  responde com a decisão do usuário.
- `session.rs`: `ClaudeAgent`, que executa uma tarefa: inicia o hook e o processo, envia o pedido pela
  entrada e segue as mensagens até a resposta.

## Por que existe
Para que os pedidos de permissão do Claude virem um clique do usuário, sem terminal, e para que o resto
do programa não conheça o protocolo do Claude.

## Regras de permissão
- Só `Decision::Allow`, recebido no canal daquele pedido, libera. JSON inválido, pedido grande demais,
  canal fechado, tempo esgotado, cancelamento e fim da execução negam.
- Se o hook não responder, o próprio Claude nega (`onFailure: "block"`, versão 2.1.295 ou mais nova;
  conferido na 2.1.358). Sem essa opção ele seguiria em frente.
- O usuário tem 590 segundos para decidir, menos que os 600 que o Claude espera, para a negação ainda
  chegar a ele.
- Tarefa só de leitura nega sem perguntar e emite `Blocked`.
- Os servidores MCP do usuário (conectores) só são carregados quando a tarefa pode editar e
  `use_mcp_servers` está ligado; no resto vai `--strict-mcp-config`. O padrão é desligado, porque eles
  gastam muita cota em cada execução e, no modo automático, o agente poderia alcançar serviços externos.
- Tarefa só de leitura nunca recebe ferramentas de MCP, seja qual for o valor. Ela leva também
  `--disallowedTools mcp__*`, porque `--tools` só limita as ferramentas embutidas.
- As configurações do usuário são carregadas: o que ele já libera nelas não gera pedido.
- O modo informado em `system/init` precisa ser o pedido. A única troca aceita é de `auto` para
  `default`, com o evento `ManualModeFallback`.

## Regras do servidor do hook
- Só em `127.0.0.1`, em porta aleatória, com 32 bytes aleatórios no caminho. Outro caminho ou método
  recebe 404.
- O endereço vai nos argumentos do processo, que outros programas do usuário conseguem ler. Quem o ler
  consegue no máximo mostrar um pedido falso: a decisão volta só pela conexão que perguntou.
- O caminho secreto é apagado das mensagens do Claude e dos detalhes do pedido: quando um hook falha, o
  Claude repete o endereço dele no motivo, no texto e na resposta.
- Caminho certo com cabeçalho ou corpo inválido recebe a negação explícita, não 404.
- Quando o Claude fecha a conexão antes da decisão (por exemplo, desistiu da ferramenta), o servidor
  não percebe: o pedido continua aberto para o usuário por até 590 segundos, e o clique não faz nada.
  Os painéis precisam contar com isso.
- Limites: 16 KiB na primeira linha e 16 KiB nos cabeçalhos, 1 MiB de corpo, 5 segundos para o pedido chegar, 16 conexões. A
  conexão seguinte espera uma vaga.
- As threads verificam o cancelamento e o fim da execução a cada 50 ms, porque a biblioteca padrão não
  espera a rede e um cancelamento ao mesmo tempo. O `Drop` espera todas elas.

## Fim da execução
- Depois de `result` o Claude continua aberto, esperando outra mensagem. O processo é encerrado à força
  nesse momento. Custo: os hooks `SessionEnd` do usuário não rodam. No Windows terminam também os
  programas que um comando deixou abertos; nos outros sistemas, não.
- Comandos de shell e subagentes não vão para segundo plano (`CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1`,
  no `env` do `--settings`), senão o primeiro `result` poderia vir com um deles ainda rodando. Custo: um
  comando mais longo que o tempo limite do Bash falha, em vez de continuar em segundo plano.
- Limite: um comando que se solta sozinho no shell (`cmd &`) ainda pode não ter terminado quando a
  resposta chega.
- `result` só é resposta com `subtype: "success"` e `is_error: false`. Falha da API também chega com
  `success`.
- Processo que termina sem `result` é erro, nunca resposta. Resposta antes de `system/init` também,
  porque o modo de permissão não foi confirmado.

## Mensagens
- `rate_limit_event` traz `rateLimitType`, `utilization` e `resetsAt` (segundos desde 1970). O primeiro
  campo foi observado, mas não está na documentação.
- `tests/fixtures/claude/` tem execuções reais da versão 2.1.358, sem dados pessoais.
- Documentação: <https://code.claude.com/docs/en/headless>, <https://code.claude.com/docs/en/hooks> e
  <https://code.claude.com/docs/en/agent-sdk/typescript>.
