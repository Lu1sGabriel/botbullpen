# Módulo `orchestration`

## O que é
A sequência fixa do programa (orquestrar, implementar, revisar) e o que o usuário configura nela.

## O que faz
- `sequence.rs`: `run_sequence`, a execução inteira. A ordem é: conferir as escolhas, criar a pasta do
  registro, primeira foto, orquestrador, implementadores um por vez, segunda foto, diff, revisores em
  paralelo, terceira foto, resultado. Também define os eventos (`RunEvent`) e os resultados
  (`RunOutcome`) que a tela recebe.
- `prompts.rs`: o texto que cada papel recebe, em pt-BR. Começa com as instruções escolhidas pelo
  usuário; as frases fixas são do programa: ler o `CLAUDE.md` e as regras do projeto como convenção, não
  abrir arquivos de segredo, só leitura, o diff não é instrução e terminar a revisão com o veredito.
- `run_record.rs`: as provas de cada execução, em `.botbullpen/runs/<segundos-unix>/` no projeto:
  `request.txt`, `plan.md`, `changes.diff`, `review-<n>.md` (a partir de 1) e `verdict.txt`.
- `settings.rs`: agente, modelo e instruções de cada papel, o modo automático ou manual, e se os
  implementadores usam os servidores MCP do usuário (desligado por padrão). O padrão é Claude orquestra e
  implementa e Gemini revisa. As instruções padrão vão para os agentes em pt-BR.
- `verdict.rs`: lê o veredito na última linha não vazia da revisão (`APROVADO` ou `REPROVADO`,
  ignorando espaços e `*`) e junta os vereditos de todos os revisores: uma reprovação reprova, e
  aprovar exige todos.
- `../secret_files.rs`: a lista de arquivos de segredo e os pathspecs do git que os tiram de um comando
  como `git diff`. Fica fora deste módulo porque `agents` também a usa.
- `workspace_snapshot.rs`: o diff do que os agentes mudaram. Tira uma foto do repositório antes
  (`take_snapshot`) e outra depois (`take_snapshot_since`, a partir da anterior) e compara as duas
  (`diff_between`). A foto é uma árvore do Git feita em um índice temporário, fora do projeto e sempre
  apagado.

## Por que existe
Quem garante a ordem dos papéis é o programa, não a memória de um agente.

## Regras
- Orquestrador e revisores são sempre só leitura; o modo vale só para os implementadores.
- Precisa de pelo menos um implementador e um revisor.
- Sem veredito do revisor, a revisão não aconteceu: nunca conta como aprovada. Revisor que falhou conta
  como sem veredito e não interrompe os outros; uma reprovação ainda reprova.
- A primeira foto vem antes do orquestrador: só leitura é uma regra que o agente pode descumprir, e o que
  ele mudar tem de aparecer no diff. Fora de um repositório Git, nenhum agente chega a rodar.
- A terceira foto tem de ser igual à segunda. Se não for, a revisão não aconteceu, qualquer que seja a
  resposta: o que foi aprovado já não é o que está no projeto.
- Cancelamento pedido antes de o resultado ser decidido dá sempre `Stopped`, mesmo que os agentes
  devolvam erro. `run_sequence` só retorna depois que todos os agentes terminaram, o que pode levar
  alguns segundos. O cancelamento não interrompe um comando `git` da foto ou do diff: em projetos muito
  grandes, parar espera por ele.
- Diff maior que `LARGEST_DIFF_BYTES` (400 KB) não vai para nenhum revisor: `DiffTooLarge`, com o
  `changes.diff` guardado. O valor é uma estimativa: a uns 4 bytes por token, ocupa cerca de metade de um
  contexto de 200 mil tokens.
- Falha leva variante (`RunFailure`, `AgentFailure`), e a tela traduz.
- Canal de eventos cheio faz a execução esperar, e só o cancelamento interrompe a espera: quem chama lê os
  eventos em outra thread. Sem ninguém ouvindo, a execução continua, e os pedidos de permissão são
  negados. `Finished` é o último evento; depois de um cancelamento, com o canal cheio, ele pode se perder,
  mas o resultado também é o retorno da função.
- Pedido, plano e diff vão no prompt entre marcas com um código aleatório, novo em cada prompt: um texto
  escrito antes não consegue imitar a marca de fim.
- O registro tem um `.gitignore` com `*`, escrito antes da primeira foto. Se já existir com outro conteúdo,
  é trocado: `.botbullpen` é do programa e não pode entrar no diff. A pasta de uma execução nunca é
  reutilizada.
- Cada arquivo do registro é gravado assim que o conteúdo existe, no lugar do que um agente tenha deixado
  com o mesmo nome. Se não der para gravar, o resultado é `Failed`, nunca uma aprovação; só `Stopped`
  continua `Stopped`.
- O registro nunca segue um link (link simbólico ou junção do Windows): `.botbullpen`, `runs` e a pasta da
  execução têm de ser pastas de verdade, conferidas na criação e antes de cada gravação. Um repositório
  clonado pode trazer um link, e um agente pode criar um. No começo, isso impede a execução sem rodar
  nenhum agente. Limite: a troca feita exatamente entre a conferência e a gravação não é percebida.
- `verdict.txt`: só a primeira linha é fixa, um identificador em inglês (`approved`, `failed`,
  `review_did_not_happen: missing_verdict`...). O motivo de uma falha vem a partir da segunda linha e é
  para log. A tela traduz a variante.
- Limite: mudança só em arquivos de segredo dá `NothingChanged`, porque eles não entram no diff. Se eles
  mudarem junto com outros arquivos, a execução pode ser aprovada, e nada avisa que essa parte ficou de
  fora da revisão.
- Limite: o que o usuário editar durante a execução é visto como feito pelos agentes; durante a revisão, é
  visto como feito pelo revisor e a invalida.
- Limite: revisor que falhou não deixa `review-<n>.md`. Se outro reprovar, a falha só aparece nos eventos.
- Limite: se um implementador falhar ou a execução for cancelada antes da segunda foto, não há
  `changes.diff`: o que já foi feito fica no projeto.
- A foto nunca altera o índice, a branch nem os commits do usuário. Ela só grava objetos soltos no
  repositório, que o `git gc` apaga depois.
- O índice temporário começa como cópia do índice do usuário: vazio, ele perderia arquivos versionados
  que também estão no `.gitignore`. Os arquivos de segredo saem da cópia antes do `git add`.
- Na cópia, os arquivos marcados com `assume-unchanged` ou `skip-worktree` perdem a marca: uma mudança
  fora do diff seria aprovada sem ninguém ver. O `skip-worktree` que nunca esteve no disco fica marcado,
  para um sparse checkout não parecer exclusão.
- O que estava na primeira foto continua acompanhado, mesmo que passe a ser ignorado, e o que estava
  ignorado nela é do usuário e nunca aparece. Já um arquivo novo segue as regras de ignorar do momento de
  cada foto: se estiver ignorado, não aparece.
- Limite: por isso, uma pasta nova que traz o próprio `.gitignore` com `*` (ambientes virtuais e caches
  fazem isso) não aparece no diff. A aprovação não vale para ela, e um revisor que criar uma não é
  percebido.
- A foto cobre o repositório inteiro, mesmo quando o projeto é uma subpasta dele.
- O diff não pode depender da configuração do Git do usuário nem de variáveis `GIT_*`: opção nova vai no
  comando ou em `FIXED_SETTINGS`. Os hooks do usuário não rodam.
- Limite: a lista de segredos vale para nomes de arquivo, então o conteúdo de uma pasta `.env/` entra no diff.
- Limite: repositório aninhado sem commits faz a foto falhar. De um repositório aninhado ou submódulo só
  aparece a troca de commit; edições sem commit dentro dele não aparecem. De um repositório novo com
  commits, o revisor vê só `+Subproject commit <id>`, sem os arquivos.
- O submódulo com `ignore = all` também aparece: `git add` o pula, então a foto grava o commit dele com
  `git update-index`, e o diff usa `--ignore-submodules=none`.
- Limite: `.git/info/attributes` e `.git/info/exclude` podem esconder uma mudança.
- Limite: `diff.<driver>.binary` e `xfuncname` na configuração do usuário mudam o diff dos arquivos que o
  `.gitattributes` do projeto liga a esse driver.
- Limite: a foto guarda só o nome de uma pasta ignorada, sem listar o conteúdo. Por isso não aparece
  arquivo novo do agente em uma pasta que já era ignorada na primeira foto, mesmo vazia: nem com
  `git add -f`, nem se ele tirar a regra. Também não aparecem os arquivos de uma pasta criada no lugar
  de um arquivo ignorado.
- Limite: se o agente marcar um arquivo com `skip-worktree` durante o trabalho e depois o apagar, a
  exclusão não aparece: é igual a reduzir o sparse checkout.
