# Codex como agente: desenho

Data: 26/12/2026. Completa a seção "Versão seguinte: Codex" de `2026-12-24-botbullpen-design.md`.

**O adaptador ainda não foi testado com uma conta de verdade.** Ele foi escrito a partir das fontes oficiais e
testado só com um `codex` de mentira. Tudo o que o adaptador envia, e a execução de exemplo dos testes, foi conferido com o
esquema oficial da 0.180.0.

## Fontes

- Versão estável **0.180.0**, tag **`rust-v0.180.0`**, de 23/12/2026:
  <https://github.com/openai/codex/releases/tag/rust-v0.180.0>.
- "Código" é o arquivo dessa tag, `https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/<caminho>`.
- "Doc" é uma página de `https://learn.chatgpt.com/docs/<caminho>`, lida em 26/12/2026. Ela não diz a versão que descreve.

## Fatos

| Assunto | Fato | Fonte |
|---|---|---|
| Iniciar | `codex app-server` troca linhas JSON pela entrada e saída, sem o campo `jsonrpc`. `-c chave=valor`, antes do comando, muda a configuração só desse processo | Doc `app-server`; código `cli/src/main.rs` |
| Preparar | `initialize` com `clientInfo`, e depois o aviso `initialized`. A resposta traz `userAgent` (`<cliente>/<versão> (…)`), `codexHome` e `platformOs` | Doc `app-server`; código `login/src/auth/default_client.rs` |
| Conversa | `thread/start` (modelo, `approvalPolicy`, `approvalsReviewer`, `sandbox`, `config`, `ephemeral`) devolve os valores que valem. `turn/start` envia o pedido, e `turn/completed` traz `completed`, `interrupted` ou `failed` | Doc `app-server`; código `app-server-protocol/src/protocol/v2/{thread,turn}.rs` |
| Confiança | `thread/start` **com `cwd`** e permissão de escrita grava `trust_level = "trusted"` na configuração do usuário e passa a carregar o `.codex/` do projeto. Sem `cwd`, vale a pasta do processo, e nada é gravado | Código `app-server/src/request_processors/thread_processor.rs` |
| Eventos | `item/started` e `item/completed` com `agentMessage`, `commandExecution`, `fileChange`, `mcpToolCall` e outros. `item/agentMessage/delta` traz pedaços do texto; o item completo traz o texto inteiro | Doc `app-server`; código `…/v2/item.rs` |
| Pedidos | `item/commandExecution/requestApproval` e `item/fileChange/requestApproval`. `accept` vale só para aquele pedido; `acceptForSession` e as mudanças de regra valem para os próximos; `decline` nega e o turno segue. Resposta de erro ou inválida nega | Doc `app-server`; código `app-server/src/bespoke_event_handling.rs` |
| O que o pedido mostra | O de comando traz `command` e `cwd`. O de arquivo **não** traz as mudanças: elas vêm antes, no item `fileChange` | Doc `app-server` |
| Pedido de rede | Um `accept` libera todos os pedidos que esperam pelo mesmo destino | Doc `app-server` |
| Modos | `read-only`, `workspace-write` e `danger-full-access`; políticas `on-request` e `never`. `untrusted` foi retirada e virou erro | Doc `agent-approvals-security` |
| Automático sem pular verificações | `on-request` com revisor `auto_review`: outra IA avalia o que sairia da proteção. Recusa ou demora dela não executa. O aviso do resultado é marcado como instável | Doc `sandboxing/auto-review`; código `…/v2/item.rs` |
| Proteção no Windows | Sem configuração, o CLI **não tem** proteção (sandbox) no Windows. `features.prefer_mxc=true` usa a do próprio Windows 11 (24H2 26100.9278, 25H2 26200.9278 ou mais novos), sem mudar nada no sistema. Nos outros, o usuário a prepara pelo Codex. `windowsSandbox/readiness` diz se há uma | Doc `windows/windows-sandbox`; código `app-server/src/request_processors/windows_sandbox_processor.rs` |
| Interromper e encerrar | `turn/interrupt` para o turno. O fim da entrada encerra o servidor | Doc `app-server`; código `app-server/src/lib.rs` |
| Login | `account/read` com `refreshToken: false`. Sem login: `account` nulo e `requiresOpenaiAuth` verdadeiro | Doc `app-server` |
| Limites | `account/rateLimits/read`: `primary` e `secondary`, com `usedPercent`, `windowDurationMins` (300 e 10080) e `resetsAt`. Com chave de API não há resposta | Doc `app-server`; código `…/v2/account.rs` |
| Arquivos do projeto | `AGENTS.md` e `.agents/skills` são texto. O `.codex/` (configuração, hooks, regras, MCP) só é lido em um projeto que o usuário marcou como confiável | Doc `config-file/config-advanced`, `hooks`, `agent-configuration/agents-md` |
| Regras do usuário | Uma regra `allow` em `<codexHome>/rules/*.rules` roda o comando **fora da proteção e sem perguntar, também em `read-only`**. O `app-server` não tem como ignorá-las | Doc `agent-configuration/rules`; código `core/src/exec_policy.rs` |
| Opções `-c` | Uma `features.*` que a versão não conhece só gera um aviso no log. `experimentalFeature/list` com `names` diz quais existem e se estão ligadas | Código `features/src/lib.rs`, `app-server/src/request_processors` |
| Subagentes | Com `multi_agent` e `multi_agent_v2` desligados, vale a escolha do modelo, e no catálogo oficial só o `gpt-5.5`, entre os visíveis, não escolhe ter. `agents.enabled=false` vence o modelo, se `multi_agent_v2` estiver desligado | Código `core/src/config/mod.rs` (`multi_agent_version_for_model`), `config/src/loader/mod.rs`, `models-manager/models.json` |
| Configuração em uso | `config/read` diz a que vale, com o que o administrador impõe por cima do `-c`. É onde `agents.enabled` e `notify` aparecem | Código `app-server/src/config_manager_service.rs`, `config/src/config_layer_source.rs` |
| Comando permitido | Roda fora da proteção quando o Codex pediu assim (`require_escalated`). O pedido não diz isso | Código `core/src/tools/sandboxing.rs` |
| Campos experimentais | Sem `experimentalApi`, o servidor tira `additionalPermissions` do pedido de comando e não avisa | Código `app-server/src/transport.rs`, `…/v2/item.rs` |
| Hooks e `notify` do usuário | Rodam fora da proteção, também em `read-only`. O hook `PermissionRequest` responde antes do cliente e pode permitir | Doc `hooks`; código `hooks/src/engine/command_runner.rs` |
| Conectores (MCP) | Não há uma chave geral. Cada servidor tem `enabled`; plugins e apps trazem outros | Doc `config-file/config-reference` |

## Decisões

1. **Um processo por tarefa**, na pasta dela, dentro da árvore de processos, como os outros. `ephemeral: true`: a conversa não
   fica no histórico do Codex.
2. **`cwd` nunca vai no `thread/start`**, para o Codex não marcar o projeto como confiável. O adaptador confere a pasta na
   resposta.
3. **Confere tudo antes do pedido**: versão (da 0.180.0 em diante; as de teste, como `-alpha`, e as que não dá para ler são recusadas), login, proteção do Windows e, na resposta do
   `thread/start`, pasta, política, revisor, proteção e rede. Diferença é erro, e o pedido não é enviado.
4. **Modos:**

   | Tarefa | Proteção | Política | Revisor |
   |---|---|---|---|
   | Orquestrador e revisores | `read-only` | `never` | usuário (nada é perguntado) |
   | Implementador, automático | `workspace-write`, sem rede e sem outra pasta (a temporária do sistema o Codex sempre libera) | `on-request` | `auto_review` |
   | Implementador, manual | `read-only` | `on-request` | usuário |

   No manual, a proteção é `read-only`, e não `workspace-write`: com ela, cada mudança de arquivo e cada comando que escreve
   vira um pedido. Com `workspace-write`, o Codex editaria a pasta sem perguntar. Leituras não perguntam.
5. **`danger-full-access` nunca é usado.** Se o automático não estiver disponível, a execução passa para o manual e avisa.
6. **Só `accept` e `decline` são enviados.** É recusado sem perguntar: tudo em tarefa só de leitura; comando sem texto; mudança de
   arquivo que não foi mostrada; texto para um terminal já aberto; pedido de rede e o que traz `grantRoot`, porque valem para mais
   de um pedido; o que pede acesso além do comando (`additionalPermissions`); e o que rodaria em outro lugar (`environmentId`).
   Os outros pedidos do servidor recebem um erro, que nega. Um item que muda ou termina retira o pedido dele, e o que o Codex já
   mandou é lido antes de a decisão sair.
7. **Sem proteção no Windows, nada roda** (`SandboxNotReady`). O programa liga `prefer_mxc` só no próprio processo e nunca chama
   `windowsSandbox/setupStart`, que muda o sistema.
8. **Projeto com `.codex/` é recusado**, em qualquer nível até o repositório mais externo, menos com arquivos comuns
   (`README.md`, `.gitignore`...). Se o usuário já confia no projeto, um implementador poderia deixar ali um hook para o
   revisor. Também é recusado `.agents/plugins`.
9. **Tarefa só de leitura é recusada se há regras do usuário** com algo além de comentários (`UnsafeUserRules`). Ler a
   linguagem das regras para achar só as `allow` seria frágil. Nas tarefas que editam, elas valem, como as do Claude.
10. **Conectores desligados por padrão**: o adaptador lê só os nomes em `config/read`, desliga cada um e desliga plugins e apps.
    Se um servidor mesmo assim começa, a execução termina com erro. Só um implementador pode usá-los. No modo
    automático, o revisor automático do Codex pode aprovar o uso de um conector sem clique; o pedido que chega a nós é negado.
    Com eles ligados, os plugins do Codex também podem ser usados, e um deles pode usar o computador e o navegador.
11. **Subagentes do Codex desligados** (`agents.enabled=false` e as duas `features`), porque os pedidos e o texto deles vêm de
    outra conversa, e o usuário quer ver quem trabalha. O valor é conferido em `config/read`. Como nada no protocolo prova o efeito
    para o modelo em uso, o primeiro sinal de um subagente encerra a tarefa (`SubagentStarted`). Também são desligados os pedidos
    que querem mais do que um comando (`exec_permission_approvals` e `request_permissions_tool`). O adaptador não confia na
    opção: pergunta ao Codex se cada uma existe e está desligada (`experimentalFeature/list`), e recusa se não (`OptionNotOff`).
    Além disso, usa `experimentalApi: true`, para um acesso extra chegar no pedido e ser negado, em vez de sumir sem aviso.
    **Hooks do usuário:** ficam ligados para quem edita, como no Claude, e um `PermissionRequest` pode permitir sem clique. Ficam
    desligados, com o `notify`, na tarefa só de leitura, porque rodam fora da proteção. O `notify` também é conferido em `config/read`.
    **Fora da proteção:** um comando permitido pode rodar assim, e a mensagem não diz quando. A janela diz isso em todo pedido de
    comando do Codex.
12. **Conferência inicial**: `codex --version` e o próprio `app-server`, para login e limites, sem criar conversa.
13. **Nada espera para sempre.** Depois de 5 minutos sem mensagem e sem pedido na tela, o adaptador pergunta ao Codex se o turno
    continua. Sem resposta em 60 segundos, ou com um fim que não entendemos, é erro.
14. O Codex não entra na equipe padrão. A tela e o README dizem "ainda não testado com uma conta de verdade".

Alternativas recusadas: `codex exec --json`, que não tem pedidos de permissão; e uma pasta `CODEX_HOME` só nossa, que evitaria as
regras do usuário, mas pediria outro login e a cópia de um segredo.

### Configuração salva

`Codex` é um valor novo de um campo que já existe, e o caminho do programa é um campo novo. Por isso a versão do
arquivo aumenta: o novo programa abre o arquivo antigo, e um programa antigo avisa que o arquivo é de uma versão mais nova, não
usa a equipe e não o substitui.

## O que continua inseguro ou desconhecido

- Nada foi visto rodando: tempos, textos de erro e a ordem real dos avisos vêm só das fontes.
- A OpenAI marca partes do `app-server` como experimentais. Uma versão nova pode mudar mensagens; o adaptador recusa o que não
  reconhece quando isso decide uma permissão.
- `read-only` impede a escrita, mas **deixa ler o disco inteiro**, e o que é lido vai para a OpenAI. Vale também para
  arquivos de segredo.
- A proteção `unelevated` do Windows isola menos a rede, segundo a doc. Ela é aceita, porque o próprio Codex a informa como pronta.
- Regras, hooks e o programa de `notify` do usuário continuam valendo. Um administrador pode impor outros.
- Um `project_root_markers` diferente na configuração do usuário faria o Codex procurar `.codex/` acima do repositório.
- A busca na web do Codex segue a configuração do usuário. O padrão é um índice guardado pela OpenAI.
- Entre a conferência dos arquivos e o início do Codex, outro programa poderia gravar um `.codex/`.
- A doc diz que o login do ChatGPT pelo `app-server` nunca foi permitido em serviço comercial ou hospedado. Um programa
  local, para uso próprio, não é esse caso. Isso precisa ser revisto antes de vender ou hospedar o BotBullpen.

## O primeiro teste de verdade

O dono do projeto não tem conta do Codex; quem testa é um amigo dele. Por isso há duas coisas:

- `docs/testes/codex-roteiro.md`: os passos, para quem não conhece o código.
- `examples/codex_diagnosis.rs`: um comando que confere sem gastar cota, roda as tarefas em uma pasta nova e grava um
  diagnóstico. Nele só entram versões, tipos de mensagem, nomes do protocolo, tempos e o nome do erro. Texto, caminho, conta e
  comando ficam só na tela.

Se tudo passar, tire o aviso "ainda não testado" da tela, do README, do guia, dos limites, do módulo e deste arquivo.
