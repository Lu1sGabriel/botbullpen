# Módulo `agents`

## O que é
A camada que conversa com os agentes de IA (Claude Code e Antigravity/Gemini).

## O que faz
- `types.rs`: os tipos comuns. Quem é o agente, o modo (automático ou manual), o acesso (só leitura ou
  pode editar), o pedido de permissão, os eventos, os limites de uso e os erros.
- `process.rs`: inicia o programa do agente e troca linhas JSON com ele (`send` e `receive`).
- `cancel.rs`: o sinal de "Parar tudo" (`CancelToken`), um por execução, compartilhado por clones.
- `locate.rs`: acha o programa de cada agente no computador.
- `adapter.rs`: o que a orquestração pede a um agente (`Agent` e `AgentTask`) e a entrega de eventos
  (`tell`), que um cancelamento interrompe mesmo com o canal cheio. A orquestração usa a mesma entrega
  (`deliver`) para os eventos dela.
- `claude/`: o adaptador do Claude Code (tem o próprio CLAUDE.md).
- `gemini/`: o adaptador do Antigravity CLI (tem o próprio CLAUDE.md).

Cada protocolo tem um adaptador que traduz as próprias mensagens para os eventos comuns.

## Limites de uso
- Cada adaptador pergunta os limites da conta (janela de 5 horas e semanal) e emite `AgentEvent::Quota`,
  antes de `Finished` (cada `limits.rs` explica como).
- É no melhor esforço: só depois que o resultado é conhecido, com no máximo 10 segundos, e nunca muda o
  resultado. Falha, demora ou saída desconhecida não emitem nada. Pergunta depois de uma resposta e de
  `AgentError::Agent` (a cota pode ter acabado); nunca depois de cancelamento, programa que falta, versão
  antiga ou erro de protocolo.
- O cancelamento vale também durante a pergunta: a execução termina na hora, com `Cancelled`.
- Isso aumenta cada execução em 3 a 5 segundos, e no pior caso em 10.
- `resets_at` diz o formato que veio (`ResetTime`): `Iso8601` (`agy usage` e `/usage`) ou
  `UnixSeconds` (`rate_limit_event` do Claude). Nada é convertido aqui.
- Janela que o agente não informa não aparece: não é o mesmo que 0% usado.

## Por que existe
Para que a orquestração e a tela não saibam qual agente está por trás: um agente novo entra como
mais um adaptador, sem refazer a sequência.

## Regras
- Nunca passar opção que pule todas as verificações de permissão.
- Permissão só é concedida por decisão explícita do usuário; erro, tempo esgotado, cancelamento ou
  canal fechado significam negar.
- O último evento de uma execução é `Finished` ou `Failed`; depois de um cancelamento não vem nenhum.
- `run` não deixa nenhuma cópia do canal de eventos viva ao retornar: a orquestração espera o canal fechar.
- Canal de eventos cheio faz o agente esperar. Sem ninguém ouvindo, a execução continua, e todo pedido
  de permissão é negado.
- Os erros levam variantes, não textos de tela (a tradução fica na interface). `AgentEvent::Failed` leva o
  próprio `AgentError`.
- O processo termina no cancelamento e no `Drop`. Quando é o programa que o encerra, no Windows vão junto
  os descendentes (`taskkill /T`), menos aqueles cujo pai já saiu; nos outros sistemas, só o próprio
  agente.
- Um agente que precisa gravar o próprio estado antes de sair (`start_with_grace`) tem um prazo depois do
  cancelamento. Quem o usa se despede com `end_gracefully`; no fim do prazo ele é encerrado de qualquer
  forma. Só o Gemini usa isso; os outros terminam na hora.
- Só a thread supervisora é dona do processo e o encerra, enquanto o sistema ainda reserva o número dele
  (PID). Assim nunca se encerra outro programa que recebeu o mesmo número.
- As threads que leem e escrevem não são esperadas (`join`): um processo deixado para trás pelo agente
  pode manter os canais abertos, e a espera travaria.
- `receive` e `send` bloqueiam, mas o cancelamento e o fim do processo os acordam. O que o agente enviou
  antes de sair ainda é entregue.
- O stderr do agente é descartado: ninguém o lê, e um canal cheio travaria o agente.
- Linha de até 16 MiB; acima disso é erro. Linha que não é JSON é ignorada.
- O agente não herda as variáveis `CLAUDE*`, `ANTHROPIC*` (inclusive `ANTHROPIC_API_KEY`) e `AI_AGENT*`:
  elas o fariam achar que roda dentro de outro agente. Exceções: `CLAUDE_CONFIG_DIR` e
  `CLAUDE_CODE_GIT_BASH_PATH`, que só dizem onde estão a conta do usuário e o Git Bash.
- Caminho configurado que não existe não é trocado por outro programa. Caminho relativo nunca vale, e no
  Windows só `.exe`.
- Limite: se o agente sair sozinho, também depois de `end_gracefully`, encerrar o que ele iniciou é
  responsabilidade dele. O que ele deixar aberto não é encerrado. O `agy` 1.6.4 encerra (medições no
  CLAUDE.md de `gemini/`).
- `src/bin/fake_agent.rs` é só ajudante dos testes de `tests/agent_process.rs`,
  `tests/claude_session.rs`, `tests/gemini_session.rs` e `tests/sequence.rs`.
