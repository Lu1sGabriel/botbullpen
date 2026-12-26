# Módulo `agents::claude`

## O que é
O adaptador do Claude Code. Usa o programa `claude` que o usuário já tem instalado, com a conta dele.

## O que faz
- `protocol.rs`: monta os argumentos do programa e traduz cada mensagem `stream-json` para um
  `ClaudeSignal`. Não faz entrada nem saída.
- `hook_server.rs`: servidor HTTP local que recebe os pedidos de permissão (hook `PermissionRequest`) e
  responde com a decisão do usuário.
- `limits.rs`: pergunta os limites de uso com o comando `/usage`, em um processo à parte, e traduz o
  `usage_report`.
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
- Os detalhes são a entrada da ferramenta. Se ela rodaria em outra pasta, viram
  `{ "cwd": ..., "tool_input": ... }`, porque o mesmo comando faz outra coisa lá. Medido na 2.1.358: um
  `cd` do agente vale para os comandos seguintes, e o pedido trouxe a pasta nova.
- Os servidores MCP do usuário (conectores) só são carregados quando a tarefa pode editar e
  `use_mcp_servers` está ligado; no resto vai `--strict-mcp-config`. O padrão é desligado, porque eles
  gastam muita cota em cada execução e, no modo automático, o agente poderia alcançar serviços externos.
  Medido na 2.1.358, em uma tarefa que edita: com ele desligado, a lista `mcp_servers` do `system/init` veio
  vazia.
- Tarefa só de leitura nunca recebe ferramentas de MCP, seja qual for o valor. Ela leva também
  `--disallowedTools mcp__*`, porque `--tools` só limita as ferramentas embutidas.
- As configurações do usuário são carregadas: o que ele já libera nelas não gera pedido.
- As do projeto não são (`--setting-sources user`). Numa pasta nunca marcada como confiável, `claude -p`
  roda os hooks, o `env` e o `apiKeyHelper` do `.claude/` do projeto, e um implementador poderia deixar um
  arquivo desses para o processo seguinte. Medido na 2.1.358: um hook `SessionStart` plantado rodou sem o
  argumento e não rodou com ele. Ficam de fora os hooks do projeto, o `.mcp.json` e as regras `allow`,
  `ask` e `deny` dele.
- Pela documentação, ficam de fora também as skills, os comandos e os subagentes do projeto, o `CLAUDE.md`
  e os `.claude/rules/*.md` dele, o `CLAUDE.local.md` e os servidores MCP locais. Os prompts mandam ler o
  `CLAUDE.md` e as regras (`orchestration/prompts.rs`).
- O nosso hook, que vai no `--settings`, continua valendo com `--setting-sources user`. Medido na 2.1.358,
  no modo manual: um pedido de `Edit` chegou a ele e foi negado.
- Toda tarefa leva, no `--settings`:
  - regras `deny` (`Read(//**/<padrão>)`) para os arquivos de segredo. Pela documentação, valem para as
    ferramentas de leitura e, no melhor esforço, para as de busca. Medido na 2.1.358: `*.pfx` cobriu
    `OUTRO.PFX`. A documentação não diz se a caixa das letras importa;
  - `blockReadsOutsideWorkingDirectories`: `Read`, `Grep` e `Glob` só abrem a pasta da tarefa e, pela
    documentação, os arquivos que o próprio Claude usa em `~/.claude`, "such as your skills, plugins, rules,
    agents, commands, and the `CLAUDE.md` memory file"
    (<https://code.claude.com/docs/en/settings-reference#permissions-blockreadsoutsideworkingdirectories>). Em
    uma execução real, uma tarefa só de leitura abriu um arquivo de `~/.claude/rules`. As regras `deny` vêm
    antes de qualquer outra e valem para qualquer pasta, então cobrem o `.credentials.json` do login
    (<https://code.claude.com/docs/en/permissions>); isso não foi medido naquela pasta. Medido na
    2.1.358, em modo automático: compilar, testar, `git status`, `npm test`, laços e variáveis de shell
    rodaram sem pedido, e um `Read` fora da pasta foi negado. O texto do Claude manda o usuário usar
    `/add-dir`, que aqui não existe: ele vira `BlockReason::OutsideOfTheProject`. O texto não está na
    documentação; se mudar, chega ao usuário como veio;
  - `autoMemoryEnabled: false` e `enableArtifact: false`: uma tarefa não deixa memória para as seguintes
    nem publica página.
- **Limite: nada disso segura um comando de shell.** Na mesma medição, `cat` de um arquivo fora da pasta
  rodou sem pedido. Em uma tarefa que edita, quem decide sobre comandos é a verificação do modo
  automático, ou o usuário no manual.
- Tarefa que edita leva regras `ask` para `git push` e `gh`, no Bash e no PowerShell: pedem o clique também
  no modo automático (medido na 2.1.358). Limite, pela documentação: a regra lê o começo de cada parte do
  comando, então `git -C . push`, `sh -c "git push"` ou um script não são reconhecidos.
- A versão mínima (`MINIMUM_VERSION`) é conferida em `system/init`, antes de qualquer evento. Medido na
  2.1.358: o `init` só vem depois que o pedido é enviado, 0,05 a 0,28 s depois, e a primeira atividade do
  modelo cerca de 1 s após o `init`. Por isso o pedido vai antes, e uma versão não aceita encerra o
  processo logo que é conhecida.
- Se o modo mudar durante o turno (`system/status`), a execução termina com erro.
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
- Enquanto espera a decisão, o servidor olha a conexão a cada 50 ms, sem bloquear (`TcpStream::peek`). Se o
  Claude a fechou (por exemplo, desistiu da ferramenta), se os 590 segundos acabaram ou se a permissão não
  pôde ser enviada, ele nega e emite `PermissionEnded`. A conexão é olhada também depois do clique em
  permitir, então um clique que chega tarde não vale.
- Um cliente que fecha só o próprio lado de envio e continua esperando parece uma conexão fechada, e o
  pedido seria negado. O Claude não faz isso. Medido uma vez na 2.1.358: um pedido de `Write` esperou 20
  segundos sem `PermissionEnded`, e a negação chegou a ele. Uma versão nova pode mudar isso.
- Limite: se o cliente mandar mais bytes depois do corpo do pedido, o servidor não vê que a conexão fechou, e
  o pedido só sai da tela quando os 590 segundos acabam.
- Limite: se a conexão cair logo depois de a resposta ser enviada, ninguém sabe se o Claude a leu, e nada é
  avisado.
- `HookServer::stop` vem antes do fim do processo: as conexões que ele fecha ao sair não são pedidos
  abandonados.
- Limites: 16 KiB na primeira linha e 16 KiB nos cabeçalhos, 1 MiB de corpo, 5 segundos para o pedido chegar, 16 conexões. A
  conexão seguinte espera uma vaga.
- As threads verificam o cancelamento e o fim da execução a cada 50 ms, porque a biblioteca padrão não
  espera a rede e um cancelamento ao mesmo tempo. O `Drop` espera todas elas.

## Fim da execução
- Depois de `result` o Claude continua aberto, esperando outra mensagem. O processo é encerrado à força
  nesse momento. Custo: os hooks `SessionEnd` do usuário não rodam. No Windows terminam também os
  programas que um comando deixou abertos; nos outros sistemas, nenhum deles.
- Comandos de shell e subagentes não vão para segundo plano (`CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1`,
  no `env` do `--settings`), senão o primeiro `result` poderia vir com um deles ainda rodando. Custo: um
  comando mais longo que o tempo limite do Bash falha, em vez de continuar em segundo plano.
- Limite: um comando que se solta sozinho no shell (`cmd &`) ainda pode não ter terminado quando a
  resposta chega. No Windows ele termina com o processo; nos outros sistemas pode continuar.
- Limite: com os servidores MCP ligados, as tarefas de MCP e a ferramenta Monitor ainda rodam em segundo
  plano, apesar da variável. O resultado delas se perde, e uma tarefa em um servidor remoto continua.
- `result` só é resposta com `subtype: "success"` e `is_error: false`. Falha da API também chega com
  `success`.
- Processo que termina sem `result` é erro, nunca resposta. Resposta antes de `system/init` também,
  porque o modo de permissão não foi confirmado.
- O `result` só explica um erro em palavras. A categoria vem antes, em `assistant.error`:
  `authentication_failed` vira `LoginRequired`, `rate_limit` vira `LimitReached` e `model_not_found` vira
  `ModelNotAvailable`. As outras ficam como `Agent`, com o texto do Claude.
- `is_error: true` com `auto_mode_unchecked` em `permission_denials` vira `ToolNotChecked`, com o nome da
  ferramenta: nesse caso o texto é a resposta normal e não explica nada. Segue a documentação; não foi
  capturado.
- Resposta vazia depois de uma negação é o erro `StoppedAfterDenial`.

## Login
- `claude auth status` imprime um JSON em várias linhas e sai com 0, ou com 1 sem login
  (<https://code.claude.com/docs/en/cli-reference>). Medido na 2.1.358, com login: o campo é `loggedIn`, e os
  outros têm dados da conta (e-mail, organização). A resposta sem login segue a documentação; não foi capturada.

## Limites de uso
- Depois da resposta ou de um erro do agente, e com o processo da tarefa já encerrado, o adaptador roda outro `claude` só para
  o `/usage`: `--safe-mode --tools "" --strict-mcp-config --setting-sources user
  --no-session-persistence`, na pasta temporária do sistema (`with_usage_folder` troca a pasta nos
  testes).
- **O `/usage` nunca vai para o processo da tarefa.** Medido na 2.1.358, no modo `stream-json`: uma
  skill ou um comando do projeto chamado `usage` substitui `/usage`, e o `system/init` fica igual; um
  chamado `cost` substitui o apelido `/cost`. Uma skill com `name: cost` em pasta de outro nome não
  aparece no `init`, e um item criado durante o turno não aparece no `init` do começo. Em todos esses
  casos o texto foi para o modelo.
- Com `--safe-mode`, medido com skill e comando `usage`, comando `cost` e skill `name: cost` no
  projeto: `/usage` respondeu sem turno do modelo, sem rodar hooks e sem tocar na pasta. Não foi medido
  com itens na pasta pessoal (`~/.claude`) nem com políticas da empresa.
- **`--safe-mode` não desliga os arquivos de configuração.** Sem `--setting-sources user`, um
  `.claude/settings.json` plantado na pasta temporária, nunca marcada como confiável, rodou o
  `apiKeyHelper` (um comando qualquer) e aplicou o bloco `env`. Com o argumento, nenhum dos dois, o
  relatório chegou e nenhuma sessão ficou gravada. Medido na 2.1.358 com o arquivo compartilhado
  (`settings.json`); o local segue a documentação.
- As configurações do usuário continuam carregadas, para manter o login, e as da empresa também.
  `--tools ""` tira só as ferramentas embutidas: não impede um comando configurado nelas.
- A pasta temporária é compartilhada: o agente, ou outro usuário do computador, pode conseguir escrever
  nela. Um programa plantado nela, que o `claude` achasse antes do verdadeiro, não foi examinado.
- A resposta é uma mensagem `assistant` com `usage_report.rate_limits.limits[]`: `kind` (`session` é a
  janela de 5 horas, `weekly_all` a semanal; os outros são ignorados), `percent` e `resets_at`. Não está
  na documentação. O processo leva de 3,6 a 4 s para responder; uma vez levou 14 s, e aí o limite de 10 s
  apenas não emite o evento.
- Na conta observada não veio `session`, só `weekly_all` e um limite por modelo (`weekly_scoped`). O
  `session` segue o plano do projeto e não foi capturado.
- A primeira mensagem `assistant` ou `result` encerra a espera, com relatório ou não. O texto do
  relatório nunca vira evento: ele descreve o uso das sessões do usuário.
- Documentação: <https://code.claude.com/docs/en/skills> ("Resolve skills that share a name") e
  <https://code.claude.com/docs/en/cli-reference> (`--safe-mode`, `--setting-sources`,
  `--no-session-persistence`).

## Mensagens
- `rate_limit_event` traz `rateLimitType`, `utilization` e `resetsAt` (segundos desde 1970). O primeiro
  campo foi observado, mas não está na documentação. Em uma execução real com status `allowed` (2.1.358),
  `utilization` não veio no primeiro nível, só em `unifiedWindows`, e então o evento não emite nada: os
  limites vêm do `/usage`.
- Viram `Notice`, pela documentação: `api_retry`, `model_refusal_fallback`, `informational` com nível
  `warning` (por exemplo, configurações do usuário que não foram carregadas) e `rate_limit_event` com
  `rejected` ou `credits_required`. Nenhuma foi capturada.
- Um resultado de ferramenta com `is_error: true` também vira `Notice`, com o nome achado pelo
  `tool_use_id`. Medido na 2.1.358: um `Read` recusado pelas regras de segredo só aparece assim, sem
  `permission_denied`. Um comando que termina com erro também aparece.
- `tests/fixtures/claude/` tem execuções reais da versão 2.1.358, sem dados pessoais.
- Documentação: <https://code.claude.com/docs/en/headless>, <https://code.claude.com/docs/en/hooks>,
  <https://code.claude.com/docs/en/agent-sdk/typescript> e
  <https://code.claude.com/docs/en/agent-sdk/claude-code-features> (o que cada origem carrega).
