# Módulo `agents`

## O que é
A camada que conversa com os agentes de IA (Claude Code, Antigravity/Gemini e Codex).

## O que faz
- `types.rs`: os tipos comuns. Quem é o agente, o modo (automático ou manual), o acesso (só leitura ou
  pode editar), o pedido de permissão, os eventos, os limites de uso e os erros.
- `process.rs`: inicia o programa do agente e troca linhas JSON com ele (`send` e `receive`).
- `program_output.rs`: faz uma pergunta a um programa (`--version`, `auth status`) e lê a saída inteira, de até
  64 KiB, em até um minuto (`LONGEST_ANSWER`). Serve para o que não vem em uma linha JSON.
- `json_text.rs`: lê o JSON dos agentes, também com um texto cortado no meio de um caractere.
- `repository.rs`: acha a raiz do repositório mais externo que contém uma tarefa.
- `cancel.rs`: o sinal de "Parar tudo" (`CancelToken`), um por execução, compartilhado por clones.
- `locate.rs`: acha o programa de cada agente, e o Git, no computador: no `PATH` e depois nas pastas que a documentação de cada
  um diz (`installer_folders`), porque o que se instala com o BotBullpen aberto não entra no `PATH` dele. Só essas pastas,
  constantes, contam.
- `../program_check.rs`: `check_agent` e `check_git`, a conferência que a tela faz antes de qualquer execução.
  Fica fora deste módulo porque também confere o Git.
- `adapter.rs`: o que a orquestração pede a um agente (`Agent` e `AgentTask`) e a entrega de eventos
  (`tell`), que um cancelamento interrompe mesmo com o canal cheio. A orquestração usa a mesma entrega
  (`deliver`) para os eventos dela.
- `claude/`: o adaptador do Claude Code (tem o próprio CLAUDE.md).
- `gemini/`: o adaptador do Antigravity CLI (tem o próprio CLAUDE.md).
- `codex/`: o adaptador do Codex CLI (tem o próprio CLAUDE.md). Ainda não testado com uma conta de verdade.
- `version.rs` e `project_items.rs`: o que mais de um adaptador usa para comparar versões e olhar as pastas do projeto.

Cada protocolo tem um adaptador que traduz as próprias mensagens para os eventos comuns.

## Limites de uso
- Cada adaptador pergunta os limites da conta (janela de 5 horas e semanal) e emite `AgentEvent::Quota`,
  antes de `Finished` (cada `limits.rs` explica como).
- É no melhor esforço: só depois que o resultado é conhecido, com no máximo 10 segundos, e nunca muda o
  resultado. Falha, demora ou saída desconhecida não emitem nada. Pergunta depois de uma resposta e de um
  erro em que o agente chegou a trabalhar (a cota pode ter acabado); nunca depois de cancelamento, programa
  que falta, falta de login, modelo indisponível, versão antiga ou erro de protocolo (`may_tell_quota`).
- O cancelamento vale também durante a pergunta: a execução termina na hora, com `Cancelled`.
- Isso aumenta cada execução em 3 a 5 segundos, e no pior caso em 10.
- `resets_at` diz o formato que veio (`ResetTime`): `Iso8601` (`agy usage` e `/usage`) ou
  `UnixSeconds` (`rate_limit_event` do Claude). Nada é convertido aqui.
- Janela que o agente não informa não aparece: não é o mesmo que 0% usado.

## Conferência dos programas (`../program_check.rs`)
- Responde `Ready`, `Problem` (só o que é certo: programa que falta, versão antiga, sem login) ou `Unknown`
  (não deu para saber, e a execução ainda pode funcionar). Um programa que não inicia é `Unknown`: uma
  atualização ou o antivírus pode segurar o arquivo por um momento, e um programa quebrado falha na execução.
- A versão só vale sozinha na linha, ou com uma observação entre parênteses: um aviso pode ter outros números.
  Uma versão do Claude que não são três números é `Unknown` aqui, e a execução a recusa.
- O resultado de uma conferência cancelada não quer dizer nada, nem `Ready`: a tela o descarta.
- Limite: se o programa responde e sai, mas deixa outro processo com a saída aberta, a conferência espera um minuto
  e só avisa (`NotReadyInTime`).
- Um programa que responde não espera nada a mais. Um que trava é esperado por até um minuto em cada pergunta, o mesmo prazo
  que uma execução dá ao agente para ficar pronto: com 10 segundos, um computador ocupado fazia a tela dizer que o programa não
  responde. Os limites de uso do Claude e do Codex, que são só informação, continuam com 10.
- Por isso nunca na thread da tela. Enquanto espera, a tela diz "Conferindo...", e uma execução pode começar. A exceção é a
  conferência que termina uma instalação: ela conta como instalação, então segura a execução e o fechamento. Nela, "Cancelar"
  ou "Cancelar e fechar" encerra a espera na hora, e o programa fica como "Não conferido".
- Não há segunda tentativa: "Conferir de novo" já existe, e repetir sozinho só dobraria a espera por um programa travado.
- Os dados da conta não saem dela: do `claude auth status` só se lê `loggedIn`, e nenhum texto de um programa,
  nem o erro do leitor de JSON, entra no resultado.
- As perguntas de versão e de login rodam na pasta do próprio programa, porque um `.claude/settings.json` plantado
  na pasta onde o `claude` inicia pode rodar comandos. A de limites roda na pasta temporária, como no fim de
  uma tarefa.
- `find_agent_program` acha o programa ou diz por que não achou. A janela usa a mesma função antes de uma execução,
  para a conferência e a execução darem o mesmo motivo.
- Se a pasta do projeto sumiu, nenhum programa é procurado, e o resultado é `Unknown(FolderNotFound)`, não
  "programa que falta".

## Por que existe
Para que a orquestração e a tela não saibam qual agente está por trás: um agente novo entra como
mais um adaptador, sem refazer a sequência.

## Regras
- Nunca passar opção que pule todas as verificações de permissão.
- Permissão só é concedida por decisão explícita do usuário; erro, tempo esgotado, cancelamento ou
  canal fechado significam negar.
- Cada `PermissionRequest` tem um `id` único no programa (`PermissionId`). `AgentEvent::PermissionEnded` diz
  que ninguém mais espera a resposta daquele pedido e que nada foi permitido, mesmo que o usuário tenha
  acabado de clicar: a tela tira o botão. Nunca vem para um pedido cuja decisão chegou ao agente, nem para
  os que estão abertos quando a execução termina ou é parada, porque o fim já diz isso. Se o processo do
  agente sair sozinho, ele ainda pode vir antes de `Failed`.
- O último evento de uma execução é `Finished` ou `Failed`; depois de um cancelamento não vem nenhum.
- `run` não deixa nenhuma cópia do canal de eventos viva ao retornar: a orquestração espera o canal fechar.
- Canal de eventos cheio faz o agente esperar. O canal precisa ter lugar para pelo menos um evento: com
  zero, uma tela que só olha de vez em quando (`try_recv`) nunca recebe nada, e a execução fica parada até
  o cancelamento. O tipo do canal (`SyncSender`) não deixa conferir isso no código.
- Soltar o recebedor dos eventos vale como cancelamento: a tela sumiu, e ninguém veria o que o agente faz.
  O agente termina no próximo evento dele (`tell`), com `Cancelled`; se estiver calado, só quando voltar a
  dizer algo.
- `AgentEvent::Notice` é o que o usuário deve saber e que não encerra a execução: nova tentativa do
  serviço, outro modelo no lugar, limite atingido, ferramenta que falhou, aviso do agente. A falha de uma
  ferramenta já negada não se repete, e o motivo leva só os primeiros 500 caracteres.
- Troca de modo de permissão no meio do turno é erro.
- Os erros e o motivo de uma ferramenta bloqueada (`BlockReason`) levam variantes, não textos de tela (a
  tradução fica na interface). `AgentEvent::Failed` leva o próprio `AgentError`.
- O processo termina no cancelamento e no `Drop`. No Windows ele fica em um Job Object (`process-wrap`),
  então tudo o que ele iniciou termina junto em qualquer caso: parada, saída do próprio agente e fim do
  BotBullpen, mesmo à força. Nos outros sistemas a parada encerra só o próprio agente, e o fim do
  BotBullpen à força não encerra nada. Quem encerra espera o grupo acabar por até 5 segundos
  (`LONGEST_END`): um processo preso no Windows não trava o programa, mas pode sobrar depois da parada.
- O fim do agente é o fim do processo dele, não do grupo: um programa que ele deixou aberto não pode
  parecer um agente que ainda trabalha.
- Um agente que precisa gravar o próprio estado antes de sair (`start_with_grace`) tem um prazo depois do
  cancelamento. Quem o usa se despede com `end_gracefully`; no fim do prazo ele é encerrado de qualquer
  forma. O Gemini e o Codex usam isso; o Claude termina na hora.
- Só a thread supervisora é dona do processo e o encerra, pelo identificador do grupo e nunca pelo número
  (PID), que o sistema pode dar a outro programa.
- As threads que leem e escrevem não são esperadas (`join`): fora do Windows, um processo deixado para
  trás pelo agente pode manter os canais abertos, e a espera travaria.
- `receive` e `send` bloqueiam, mas o cancelamento e o fim do processo os acordam. O que o agente enviou
  antes de sair ainda é entregue.
- O stderr do agente é sempre lido, porque um canal cheio travaria o agente. Só os últimos 2 KB são
  guardados, para explicar uma saída antes da hora (`ExitedWithError`; sem texto, `ExitedEarly`). O Claude
  pode repetir ali os próprios argumentos, e o adaptador dele apaga o endereço secreto do hook. De uma
  última linha maior que isso fica o fim, sem a primeira palavra: ela pode ser um pedaço desse endereço,
  que o adaptador não reconheceria.
- Linha de até 16 MiB; acima disso é erro. Linha que não começa com `{` é ignorada, a não ser que tenha o
  começo de uma mensagem depois de outro texto. Cada adaptador diz como as mensagens do seu agente começam (`MESSAGE_STARTS`):
  o começo de um não pode encerrar a execução de outro. Essa linha, e a que começa e não
  é JSON válido é erro: ela podia ser o fim do turno, e ignorá-la travaria a execução. Metade de um
  caractere (`\ud83d` sozinho) vira o caractere de substituição (`json_text.rs`).
- O agente não herda as variáveis `CLAUDE*`, `ANTHROPIC*` (inclusive `ANTHROPIC_API_KEY`), `CODEX*`, `AI_AGENT*` e
  `HERDR*`: elas o fariam achar que roda dentro de outro agente, ou do Herdr, cujas regras mandam abrir
  outros agentes. Exceções: `CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_GIT_BASH_PATH`, `CODEX_HOME`, `CODEX_SQLITE_HOME` e
  `CODEX_CA_CERTIFICATE`, que só dizem onde estão a conta do usuário, o Git Bash e o certificado da rede.
- Caminho configurado que não existe não é trocado por outro programa. Caminho relativo nunca vale, e no
  Windows só `.exe`.
- Caminho configurado de dentro da pasta do projeto, ou que passe por ela, não é usado (`find_agent_program`): um
  agente escreve ali. O resto de um repositório de fora continua livre para ele, porque é a saída de quem tem a
  pasta pessoal inteira em um repositório.
- `locate_program` só recebe `None` como projeto enquanto nenhum foi escolhido: aí vale qualquer pasta do `PATH`.
- O repositório da tarefa nunca fornece o programa, nem decide onde ele está: um agente poderia gravar um
  lá, ou trocar uma pasta do `PATH` por um atalho (junção). Cada pasta do caminho e cada alvo de atalho são
  conferidos (`depends_on`).
- O repositório da tarefa é o mais externo que a contém (`repository.rs`), porque um agente poderia criar um
  `.git` na pasta da tarefa. Custo: um submódulo ou um worktree conta como parte do de fora, e, se a pasta
  pessoal inteira for um repositório Git, os programas instalados nela não são achados. A saída é passar o
  caminho configurado a `locate_program`; para o Git não há essa opção.
- `src/bin/fake_agent.rs` é só ajudante dos testes em `tests/`.
