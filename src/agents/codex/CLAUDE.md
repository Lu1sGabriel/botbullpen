# Módulo `agents::codex`

## O que é
O adaptador do Codex CLI (OpenAI). Usa o programa que o usuário já tem instalado, com a conta dele.

**Ainda não testado com uma conta de verdade.** Foi escrito a partir do código e da documentação da versão 0.180.0 (tag
`rust-v0.180.0`), e testado só com um `codex` de mentira. O desenho, os fatos e as fontes estão em
`docs/superpowers/specs/2026-12-26-botbullpen-codex-design.md`. O primeiro teste de verdade segue
`docs/testes/codex-roteiro.md`.

## O que faz
- `protocol.rs`: monta e traduz as mensagens do `codex app-server`, uma linha JSON por mensagem, sem o campo `jsonrpc`.
  Escolhe a proteção de cada tarefa e diz o que pode ser perguntado ao usuário. Não faz entrada nem saída.
- `connection.rs`: inicia o processo e confere versão, login e proteção do Windows antes de qualquer uso.
- `session.rs`: `CodexAgent`, que executa uma tarefa e segue o turno até o fim.
- `limits.rs`: traduz `account/rateLimits/read`. Só mostra as janelas de 300 e 10080 minutos.
- `project_files.rs`: recusa o projeto com arquivos que mudam as permissões do Codex.
- `user_rules.rs`: recusa a tarefa só de leitura quando o usuário tem regras próprias.
- `trace.rs`: `CodexTrace`, a sequência dos tipos de mensagem, para achar uma falha. Desligado por padrão.

## Por que existe
Para que os pedidos de permissão do Codex virem um clique do usuário, e para que o resto do programa não conheça o
protocolo dele. Não está na equipe padrão.

## Regras de permissão
- Só `accept` e `decline` são enviados. `acceptForSession` e as mudanças de regra valem para mais de um pedido, e nunca
  são usados.
- É negado sem perguntar: tudo em tarefa só de leitura; pedido sem comando ou sem as mudanças do arquivo; pedido de rede,
  com `grantRoot` ou que não oferece `accept`. Qualquer outro pedido recebe um erro, que para o Codex é uma negação.
- O pedido de arquivo não traz as mudanças: elas vêm antes, no item `fileChange`. Se o item vier de novo com outra coisa
  (`type`, `command`, `cwd` ou `changes`), ou terminar, com o pedido na tela, ele é negado e retirado.
- Antes de enviar uma decisão, o adaptador lê o que o Codex já tinha mandado, porque pode retirar o pedido. Ele espera no
  máximo 1 segundo por elas, para mensagens sem fim não segurarem o clique.
- **Janela que sobra:** uma troca que o Codex manda depois dessa leitura e antes de ler o `accept`. O protocolo não tem uma versão
  das mudanças na resposta, então não há como fechá-la daqui.
- Também é negado o que pede mais do que o comando mostra (`additionalPermissions`) e o que rodaria em outro lugar
  (`environmentId` que não é nulo nem `local`). O pedido de arquivo não diz o lugar, então a conversa inteira é recusada se tiver
  um ambiente que não é `local`.
- Canal fechado, cancelamento e fim negam. Dois pedidos abertos com o mesmo `id` encerram a execução.
- O pedido (`turn/start`) só vai depois que a resposta do `thread/start` repete a proteção, a política, o revisor, a pasta e o
  modelo pedidos.
- Só leitura: `read-only` com `never`. Manual: `read-only` com `on-request`, para cada mudança virar um pedido. Automático:
  `workspace-write` sem rede, com `auto_review`. Se a conta não aceita `auto_review`, vira manual, com `ManualModeFallback`.
- `danger-full-access` nunca é usado.
- `thread/settings/updated` com outras regras no meio do turno encerra a execução com erro.
- O primeiro sinal de um subagente encerra a tarefa (`SubagentStarted`): um item `subAgentActivity` ou `collabAgentToolCall`, ou
  qualquer aviso ou pedido de outra conversa, que também é negado. Só não conta a conversa que o próprio adaptador deixou, quando
  o automático vira manual.

### O que o pedido traz e o usuário não vê
Para cada nome em `NOT_SHOWN`, a pergunta é: "ele poderia permitir algo que não viu?". Qualquer nome fora da lista aparece na
tela, também um que não conhecemos.

| Nome | Por que não |
|---|---|
| `threadId` | Outra conversa é negada, e a tarefa termina |
| `turnId` | Só existe um turno, e ele não diz nada sobre a ação |
| `itemId` | As mudanças do item são o que a tela mostra |
| `approvalId` | Só separa dois pedidos do mesmo item. A resposta vai pelo `id` da mensagem |
| `startedAtMs` | É só a hora |
| `environmentId` | É negado se não for nulo nem `local` |
| `kind` | É negado se não for nulo nem `command` |
| `commandActions` | É a leitura que o Codex faz do mesmo comando que aparece |
| `proposedExecpolicyAmendment`, `proposedNetworkPolicyAmendments` | Só valem com outras respostas. `accept` não muda regra |
| `availableDecisions` | É negado se não tiver `accept` |

O pedido não diz uma coisa: um comando permitido pode rodar **fora da proteção** do Codex. O protocolo não conta em qual pedido
isso acontece, então todo pedido de comando sai com `may_run_unprotected`, e a tela mostra uma frase fixa antes dos botões. O de
arquivo não: ele só faz as mudanças que mostra.

## Opções desligadas
- O Codex só avisa no log dele quando não conhece uma opção `-c`, e quem administra o computador pode manter uma ligada. Por isso,
  antes do pedido, o adaptador pergunta (`experimentalFeature/list`) se cada uma existe e está desligada. Se não, `OptionNotOff`.
  Um Codex que não sabe responder a essa pergunta dá o mesmo erro.
- **A lista não basta para os subagentes.** Com `multi_agent` e `multi_agent_v2` desligados, quem decide é o modelo, e quase todos
  os do catálogo oficial escolhem ter. Quem desliga mesmo é `agents.enabled=false`, junto com `multi_agent_v2` desligado. Ele e o
  `notify` não são `features`: são conferidos na configuração que o Codex diz usar (`config/read`), que já conta o que o
  administrador impõe.
- Nenhuma mensagem diz se o modelo em uso pode chamar outro agente. Por isso, também vale o primeiro sinal de um (acima).
- O custo: uma versão nova que tire ou troque um desses nomes faz tudo ser recusado, até alguém conferir a versão e mudar a lista.
- `experimentalApi: true` é a segunda defesa. Sem ele, o Codex tira `additionalPermissions` do pedido e não avisa. Na 0.180.0, ele
  também liga avisos que o adaptador ignora (menos `thread/settings/updated`) e permite pedidos experimentais, que não enviamos.
- Tarefa só de leitura roda sem os hooks do usuário (`features.hooks=false`) e sem o programa do `notify` (`notify=[]`): os dois
  rodam **fora da proteção** e poderiam escrever. Isso também desliga um hook que protege o usuário.
- Tarefa que edita mantém os hooks. Um `PermissionRequest` do usuário responde antes de nós e pode permitir **sem clique**. A
  janela e `docs/limites.md` dizem isso.

## Cuidados
- **Nunca envie `cwd` no `thread/start`.** Com ele, o Codex marca o projeto como confiável nas configurações do usuário e
  passa a carregar o `.codex/` dele.
- Nunca chame `windowsSandbox/setupStart`: ele muda o sistema. Sem proteção pronta, a execução termina com `SandboxNotReady`.
- As opções `-c` valem só para o nosso processo.
- Uma regra `allow` do usuário roda o comando fora da proteção, também em `read-only`. Por isso, `UnsafeUserRules`.
- `read-only` impede a escrita, não a leitura: o Codex pode ler o disco inteiro.
- **Com os conectores ligados, no modo automático, o revisor automático do Codex pode aprovar o uso de um conector sem clique**
  (`request_reviewer_approval`, em `core/src/tools/approvals.rs` da 0.180.0). No manual, ou se esse revisor não decide, o
  pedido chega a nós e recebe um erro, que nega. Uma ferramenta que se declara só de leitura pode nem pedir.
- `features.computer_use=false` e `features.browser_use=false` não desligam nada na 0.180.0: os dois são plugins do Codex
  (`computer-use` e `chrome`), e quem os desliga é `features.plugins=false`. Com os conectores ligados, eles podem existir.
- Se um conector começa com os conectores desligados, a execução termina com erro.

## Tempo
- 60 segundos para ficar pronto. O turno não tem limite.
- Depois de 5 minutos sem nenhuma mensagem, e sem pedido na tela, o adaptador pergunta (`thread/read`) se o Codex ainda
  trabalha. Sem resposta em 60 segundos, ou se ele já parou e o fim não veio em mais 5, é erro. Assim um fim que não
  entendemos não vira espera para sempre.
- No fim: `thread/unsubscribe`, ou `turn/interrupt` na parada, fim da entrada e até 5 segundos para sair.

## Versões
- Aceita da 0.180.0 em diante, com três números. Uma versão de teste (`-alpha`, `-beta`) ou que não dá para ler é recusada.
- Ao subir a versão mínima, confira as mensagens no esquema oficial da nova versão
  (`codex-rs/app-server-protocol/schema/json`), os nomes das opções (`codex-rs/features/src/lib.rs`) e os campos marcados como
  experimentais.

## Testes
- `tests/codex_session.rs` (o turno), `tests/program_check.rs` (a conferência) e `tests/codex_diagnosis.rs` (o diagnóstico).
- `tests/fixtures/codex/manual_run.jsonl` foi montado a partir do esquema e dos testes oficiais. Não é uma execução real.
- O `CodexTrace` nunca pode guardar texto, caminho, conta, comando nem `id`: o arquivo é enviado a outra pessoa.
