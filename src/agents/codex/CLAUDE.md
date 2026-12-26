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
- O pedido de arquivo não traz as mudanças: elas vêm antes, no item `fileChange`. Se mudarem com o pedido na tela, ele é
  negado e retirado.
- Canal fechado, cancelamento e fim negam. Dois pedidos abertos com o mesmo `id` encerram a execução.
- O pedido (`turn/start`) só vai depois que a resposta do `thread/start` repete a proteção, a política, o revisor, a pasta e o
  modelo pedidos.
- Só leitura: `read-only` com `never`. Manual: `read-only` com `on-request`, para cada mudança virar um pedido. Automático:
  `workspace-write` sem rede, com `auto_review`. Se a conta não aceita `auto_review`, vira manual, com `ManualModeFallback`.
- `danger-full-access` nunca é usado.

## Cuidados
- **Nunca envie `cwd` no `thread/start`.** Com ele, o Codex marca o projeto como confiável nas configurações do usuário e
  passa a carregar o `.codex/` dele.
- Nunca chame `windowsSandbox/setupStart`: ele muda o sistema. Sem proteção pronta, a execução termina com `SandboxNotReady`.
- As opções `-c` valem só para o nosso processo. Entre elas, as que desligam subagentes e pedidos com campos experimentais: o
  usuário não veria tudo o que aprova.
- Uma regra `allow` do usuário roda o comando fora da proteção, também em `read-only`. Por isso, `UnsafeUserRules`.
- `read-only` impede a escrita, não a leitura: o Codex pode ler o disco inteiro.
- O Codex só avisa uma troca de proteção no meio do turno (`thread/settings/updated`) a quem liga os campos experimentais, e
  nós não ligamos. Na 0.180.0, só um cliente muda isso, e o nosso não muda.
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
  (`codex-rs/app-server-protocol/schema/json`).

## Testes
- `tests/codex_session.rs` (o turno), `tests/program_check.rs` (a conferência) e `tests/codex_diagnosis.rs` (o diagnóstico).
- `tests/fixtures/codex/manual_run.jsonl` foi montado a partir do esquema e dos testes oficiais. Não é uma execução real.
- O `CodexTrace` nunca pode guardar texto, caminho, conta, comando nem `id`: o arquivo é enviado a outra pessoa.
