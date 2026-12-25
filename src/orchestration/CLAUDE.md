# Módulo `orchestration`

## O que é
A sequência fixa do programa (orquestrar, implementar, revisar) e o que o usuário configura nela.

## O que faz
- `sequence.rs`: `run_sequence`, a execução inteira. A ordem é: conferir escolhas, pedido, caminho e Git,
  criar a pasta do registro, primeira foto, orquestrador, implementadores um por vez, segunda foto, diff,
  revisores em paralelo, terceira foto, resultado. Também define os eventos (`RunEvent`) e os resultados
  (`RunOutcome`) que a tela recebe.
- `prompts.rs`: o texto que cada papel recebe, em pt-BR. Começa com as instruções escolhidas pelo
  usuário; as frases fixas são do programa.
- `run_record.rs`: as provas de cada execução, em `.botbullpen/runs/<segundos-unix>/` no projeto:
  `request.txt`, `plan.md`, `changes.diff`, `review-<n>.md` (a partir de 1) e `verdict.txt`. Também
  segura a trava do projeto, `.botbullpen/lock`.
- `settings.rs`: agente, modelo e instruções de cada papel, o modo automático ou manual, e se os
  implementadores usam os servidores MCP do usuário (desligado por padrão). O padrão é Claude orquestra e
  implementa e Gemini revisa. As instruções padrão vão para os agentes em pt-BR.
- `verdict.rs`: lê o veredito na última linha não vazia da revisão (`APROVADO` ou `REPROVADO`,
  ignorando espaços e `*`) e junta os vereditos de todos os revisores: uma reprovação reprova, e
  aprovar exige todos. Revisão que também tem o veredito oposto sozinho em outra linha é sem veredito.
- `../secret_files.rs`: a lista de arquivos de segredo e os pathspecs do git que os tiram de um comando
  como `git diff`. Fica fora deste módulo porque `agents` também a usa.
- `workspace_snapshot.rs`: a foto do repositório (`take_snapshot` antes, `take_snapshot_since` depois, a
  partir da anterior). É uma árvore do Git mais o que a árvore não tem: itens escondidos, situação do Git
  e configuração do repositório.
- `temporary_index.rs`: a cópia do índice do usuário onde a árvore é montada, em uma pasta temporária
  sempre apagada.
- `hidden_items.rs`: o que está no projeto e nenhuma foto mostra (`NotShown`), só com nome, tamanho e
  data. Também acha os atalhos de pasta que o Git seguiria.
- `git_state.rs`: branch, commit, referências e o que está preparado para o commit (`GitChange`).
- `repository.rs`: onde está o repositório e a configuração dele que pode mudar uma foto ou rodar um
  comando.
- `snapshot_changes.rs`: `changes_between` (o diff e o que ele não mostra) e `unreviewed_staged_files`.
- `git_command.rs`: como todo `git` deste módulo roda: opções fixas, sem janela, encerrado no
  cancelamento. O `git` usado nunca vem do repositório do projeto (`GitNotFound` se só houver esse), com a
  mesma busca que acha os agentes.
- `../process_tree.rs`: um processo que termina com tudo o que iniciou. Fica fora deste módulo porque
  `agents` também o usa.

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
- Um resultado aprovado, reprovado ou "nada mudou" leva `Unreviewed`: os itens que mudaram sem o conteúdo
  aparecer no diff (`not_shown`) e o que mudou no Git (`git_changes`). A tela tem de mostrar os dois junto
  do resultado: a aprovação vale só para o diff. Os revisores recebem a lista `not_shown` pelo nome.
- A revisão não aconteceu (`ReviewFailure`) quando: a configuração do repositório mudou durante a execução;
  um arquivo que era texto virou binário; o próximo commit teria um conteúdo que ninguém revisou; ou o
  projeto não pôde ser lido depois do trabalho. O que os agentes fizeram continua no projeto.
- O usuário pode dar `fetch` ou trabalhar em outra branch, em outro worktree, durante a execução: isso é
  contado em `git_changes`, não vira falha. O mesmo vale para um commit feito por um agente.
- Cancelamento pedido antes de o resultado ser decidido dá sempre `Stopped`, mesmo que os agentes
  devolvam erro. `run_sequence` só retorna depois que todos os agentes terminaram, o que pode levar
  alguns segundos. O `git` que estiver rodando é encerrado. No Windows, o que ele iniciou termina junto,
  também quando ele acaba sozinho: um filtro não deixa nada rodando.
- Diff maior que `LARGEST_DIFF_BYTES` (400 KB) não vai para nenhum revisor: `DiffTooLarge`, com o
  `changes.diff` guardado. O valor é uma estimativa: a uns 4 bytes por token, ocupa cerca de metade de um
  contexto de 200 mil tokens. Nenhum prompt passa de `LARGEST_PROMPT_BYTES` (500 KB).
- Uma execução que não pode começar não grava nada na pasta: as conferências vêm antes do registro. Uma
  delas pergunta ao agente de cada papel se ele recusa o projeto (`Agent::check_project`), para a recusa do
  revisor não vir depois do trabalho dos outros. O agente confere de novo a cada início.
- Uma execução por pasta de projeto. A trava é do sistema (`File::try_lock`): se o programa cair, ela é
  solta. Limite: duas pastas do mesmo repositório não se travam, e cada execução vê o que a outra mudar.
- Falha leva variante (`RunFailure`, `AgentFailure`), e a tela traduz.
- Canal de eventos cheio faz a execução esperar, e só o cancelamento interrompe a espera: quem chama lê os
  eventos em outra thread. O canal precisa de lugar para pelo menos um evento. Se ninguém mais ouve, a
  execução para no próximo evento, como em um cancelamento: ninguém veria o que os agentes fazem. Um
  pedido de permissão que ninguém recebe é negado. `Finished` é o último evento; depois de um cancelamento,
  com o canal cheio, ele pode se perder, mas o resultado também é o retorno da função.
- Os arquivos de convenção (`CLAUDE.md` em qualquer pasta do projeto e `.claude/rules/**/*.md`) vão no
  prompt pelo nome, ou o prompt diz que não há nenhum. Orquestrador e implementadores os seguem. O revisor
  só os usa como critério, porque um implementador ou um repositório baixado pode escrever neles; ele
  também recebe os nomes dos arquivos de instrução para agentes que mudaram. São instruções: o efeito nos
  modelos reais não foi medido.
- Pedido, plano, diff e listas vão no prompt entre marcas com um código aleatório, novo em cada
  prompt: um texto escrito antes não consegue imitar a marca de fim.
- O registro tem um `.gitignore` com `*`, escrito antes da primeira foto. Se já existir com outro conteúdo,
  é trocado. A foto também deixa `.botbullpen` de fora por conta própria: a pasta é do programa. A pasta de
  uma execução nunca é reutilizada.
- Cada arquivo do registro é gravado assim que o conteúdo existe, no lugar do que um agente tenha deixado
  com o mesmo nome, e todos são gravados de novo no fim, a partir da memória: os agentes podem escrever na
  pasta. Se não der para gravar, o resultado é `Failed`, nunca uma aprovação; só `Stopped` continua
  `Stopped`.
- As revisões são a exceção: só vão para o disco no fim, também depois de uma falha ou de um cancelamento.
  Antes disso, um revisor poderia ler a resposta de outro. Limite: se o BotBullpen for fechado à força
  durante a revisão, as que já tinham terminado se perdem.
- O registro nunca segue um link (link simbólico ou junção do Windows): `.botbullpen`, `runs` e a pasta da
  execução têm de ser pastas de verdade, conferidas na criação e antes de cada gravação. Um repositório
  clonado pode trazer um link, e um agente pode criar um. No começo, isso impede a execução sem rodar
  nenhum agente. Limite: a troca feita exatamente entre a conferência e a gravação não é percebida.
- `verdict.txt`: só a primeira linha é fixa, um identificador em inglês (`approved`, `failed`,
  `review_did_not_happen: missing_verdict`...). O motivo de uma falha, ou o que não foi revisado, vem a
  partir da segunda linha e é para log. A tela traduz a variante.
- Limite: o que o usuário editar durante a execução é visto como feito pelos agentes; durante a revisão, é
  visto como feito pelo revisor e a invalida.
- Limite: revisor que falhou não deixa `review-<n>.md`. Se outro reprovar, a falha só aparece nos eventos.
- Limite: se um implementador falhar ou a execução for cancelada antes da segunda foto, não há
  `changes.diff`: o que já foi feito fica no projeto.
- A foto nunca altera o índice, a branch nem os commits do usuário. Ela só grava objetos soltos no
  repositório, que o `git gc` apaga depois.
- O índice temporário começa como cópia do índice do usuário: vazio, ele perderia arquivos versionados
  que também estão no `.gitignore`. Os arquivos de segredo saem da cópia antes do `git add`.
- A cópia recebe uma data de 1970, para o Git ler o conteúdo de todo arquivo. Com a data original, uma
  edição que mantém o tamanho e a data não aparece. Isso custa a leitura de todos os arquivos a cada foto:
  de 3 a 6 s com 20 mil arquivos, contra 0,3 s se confiasse na data.
- Na cópia, os arquivos marcados com `assume-unchanged` ou `skip-worktree` perdem a marca: uma mudança
  fora do diff seria aprovada sem ninguém ver. Só fica marcado o que o sparse checkout já deixava fora do
  disco na primeira foto. Reduzir o sparse checkout durante a execução aparece como exclusão.
- O que estava na primeira foto continua acompanhado, mesmo que passe a ser ignorado, e o que estava
  ignorado nela é do usuário e nunca entra no diff. Um item ignorado que surge ou muda entra em
  `not_shown`.
- A configuração do repositório é comparada antes de qualquer comando que leia os arquivos: opções locais,
  `core.*` e `filter.*` globais, `info/*`, `hooks/*` e `refs/replace`. Ficam de fora as que mudam no uso
  normal (`branch.*`, `info/refs` e duas do Git LFS). Opção nova que o Git grave sozinho no uso normal tem
  de entrar em `changes_in_normal_work`.
- Um filtro `clean` ou `process` na configuração do próprio repositório, diferente dos comandos exatos do
  Git LFS, recusa a execução: o `git add` da foto o rodaria sem perguntar. Os da configuração global do
  usuário valem. Em um repositório aninhado, o filtro não roda, e ele entra sempre em `not_shown`.
- O conteúdo dos objetos novos é conferido (`--verify-objects`): um agente poderia gravar antes um objeto
  falso com o nome do verdadeiro.
- Os atributos do diff vêm da foto anterior: um `-diff` acrescentado durante a execução não esconde nada.
- Junção do Windows e link absoluto para uma pasta não são seguidos, e estão sempre em `not_shown`, porque
  não dá para saber se o que está atrás deles mudou. Link relativo o Git guarda como link.
- Aviso do Git de que não leu um arquivo ou uma pasta faz a foto falhar com o nome (`NotReadable`).
- A foto cobre o repositório inteiro, mesmo quando o projeto é uma subpasta dele.
- O diff não pode depender da configuração do Git do usuário nem de variáveis `GIT_*`: opção nova vai no
  comando ou em `FIXED_SETTINGS`. Os hooks do usuário não rodam. `core.hooksPath` aponta para a pasta
  temporária, nunca para `/dev/null`: o Git LFS grava hooks ali, e no Windows isso criava `dev/null` no
  projeto.
- Limite: a lista de segredos vale para nomes de arquivo, então o conteúdo de uma pasta `.env/` entra no diff.
- Limite: repositório aninhado sem commits faz a foto falhar. De um repositório aninhado ou submódulo só
  aparece no diff a troca de commit; ele entra em `not_shown` quando muda, também sem commit. Um repositório
  dentro dele não é olhado.
- O submódulo com `ignore = all` também aparece: `git add` o pula, então a foto grava o commit dele com
  `git update-index`, e o diff usa `--ignore-submodules=none`.
- Um arquivo com filtro ou com o atributo `ident` pode mudar no disco sem mudar no Git. Por isso, a foto
  também guarda o tamanho e a data dele, e ele entra em `not_shown` quando mudam.
- Limite: de uma pasta ignorada só se percebe se ela surgiu ou sumiu, nunca o que mudou dentro. De um
  arquivo ignorado, de segredo ou com filtro que o Git guarde igual, só o tamanho e a data: uma edição que
  restaure os dois não é percebida, e gravar o mesmo conteúdo de novo conta como mudança.
- Limite: uma mudança só de fim de linha com `core.autocrlf` não aparece em lugar nenhum.
- Limite: o que for escrito dentro de `.git` fora da lista acima, ou em uma pasta `.git` que não seja um
  repositório, não aparece. Também não aparece o que mudar em `.botbullpen`.
- Limite: `git gc --prune=now` durante a execução pode apagar os objetos da primeira foto. A revisão então
  não acontece.
- Limite: um agente que instale os hooks do Git LFS durante a execução muda `hooks/*`, e a revisão não
  acontece.
