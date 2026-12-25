# Módulo `orchestration`

## O que é
A sequência fixa do programa (orquestrar, implementar, revisar) e o que o usuário configura nela.

## O que faz
- `sequence.rs`: `run_sequence`, a execução inteira. A ordem é: conferir escolhas, pedido, caminho e Git,
  criar a pasta do registro, primeira foto, orquestrador, implementadores um por vez, segunda foto, diff,
  revisores em paralelo, terceira foto, resultado. Também define os eventos (`RunEvent`) e o que a execução
  devolve à tela (`RunReport`): o resultado (`RunOutcome`), as provas (`Evidence`) e de onde uma correção
  parte (`Baseline`).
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
- `../secret_files.rs`: a lista de nomes de arquivos de segredo. Fica fora deste módulo porque `agents`
  também a usa.
- `workspace_snapshot.rs`: a foto do repositório (`take_snapshot` antes, `take_snapshot_since` depois, a
  partir da anterior): os arquivos com o conteúdo, os itens escondidos e a situação do Git.
- `project_walk.rs`: percorre as pastas do projeto e separa o que entra na foto do que só é listado.
- `snapshot_files.rs`: lê os arquivos e os guarda em um pacote do Git.
- `private_repository.rs`: o repositório Git do próprio programa, onde as fotos ficam e o diff é feito.
- `temporary_folder.rs`: as pastas do programa na pasta temporária do sistema, uma por foto ou comando.
- `hidden_items.rs`: o que está no projeto e nenhuma foto mostra (`NotShown`), só com nome, tamanho e data.
- `repository.rs`: o repositório do usuário, de onde só saem listas: raiz, regras de ignorados,
  referências e configurações.
- `git_state.rs`: o que mudou no Git (`GitChange`): commit, referências, índice, configurações e hooks.
- `staged_content.rs`: `unreviewed_staged_files`, o que iria para o próximo commit sem ninguém ter visto.
- `snapshot_changes.rs`: `changes_between`, o diff e o que ele não mostra.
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
- Todo resultado, menos `Stopped`, leva `Unreviewed`: os itens que mudaram sem o conteúdo aparecer no diff
  (`not_shown`) e o que mudou no Git (`git_changes`). A tela tem de mostrar os dois junto do resultado: a
  aprovação vale só para o diff, e pode existir um commit mesmo sem revisão. Os revisores recebem as duas
  listas.
- A revisão não aconteceu (`ReviewFailure`) quando: um arquivo que era texto virou binário; o próximo commit
  teria um conteúdo que ninguém revisou; ou o projeto não pôde ser lido depois do trabalho. O que os agentes
  fizeram continua no projeto.
- O usuário pode dar `fetch` ou trabalhar em outra branch, em outro worktree, durante a execução: isso é
  contado em `git_changes`, não vira falha. O mesmo vale para um commit feito por um agente e para uma
  configuração ou um hook que mudou.
- Cancelamento pedido antes de o resultado ser decidido dá sempre `Stopped`, mesmo que os agentes
  devolvam erro. `run_sequence` só retorna depois que todos os agentes terminaram, o que pode levar
  alguns segundos. O `git` que estiver rodando é encerrado.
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
  com o canal cheio, ele pode se perder, mas o resultado também está no retorno da função.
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
- `Evidence` tem o plano, o diff, as respostas dos implementadores e as revisões até onde a execução chegou,
  também quando ela falha ou é cancelada. Vem da memória, nunca da pasta do registro, onde os agentes podem
  escrever: a tela não deve ler o registro para mostrar as provas.
- `Baseline` existe sempre que houve uma foto: a primeira e a mais recente da execução. Enquanto alguém
  guarda uma, os arquivos dessas fotos continuam na pasta temporária do sistema.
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
- Se um implementador falhar, o que já foi feito fica no projeto, e o diff disso vai para `changes.diff` e
  `Evidence`. Limite: não há diff se a segunda foto ou ele não puderem ser feitos (o resultado continua
  sendo a falha do implementador), nem se a execução for cancelada antes disso.
- Nenhum papel tem quem responda perguntas durante a execução: o prompt diz isso, e pede para contar o que
  ficou de fora. O revisor é instruído a não abrir `.git` (o `agy` encerra o turno quando a leitura é
  negada), a não dizer que o commit ou o push foram feitos ou conferidos e a só reprovar pelo pedido, por defeito ou pelas convenções listadas.

## Como a foto funciona
A foto não confia no repositório do usuário. Duas revisões acharam o mesmo tipo de defeito: uma pasta hostil
ou um agente mudava a configuração, o índice, os atributos, os filtros ou os objetos, e o diff escondia uma
mudança. Por isso:
- O programa percorre as pastas sozinho, e o Git só diz quais nomes são ignorados. O que o Git não alcança
  (nome que termina em ponto ou espaço, repositório aninhado) entra no diff em vez de sumir. Um item que não
  pode ser lido, ou com nome que não é Unicode válido, faz a foto falhar com o nome (`NotReadable`).
- O conteúdo é o do disco, sem filtro nem atributo. Ele vai para um repositório privado na pasta temporária,
  sem configuração, hooks nem objetos do usuário. Nenhum comando da configuração do projeto roda.
- Os agentes podem escrever na pasta temporária. O nome de cada objeto fica na memória, e `git index-pack`
  calcula todos de novo a partir do pacote antes do diff: um objeto trocado passa a faltar, e o diff falha.
- As árvores guardam o texto com fim de linha de Unix, para uma troca de fim de linha não encher o diff. Os
  arquivos em que ele mudou entram em `not_shown`, e também um que já existia e tenha os dois tipos: nele
  não dá para saber que linhas mudaram. Um arquivo de texto novo com os dois tipos aparece inteiro no diff.
- Um arquivo é binário pelo conteúdo (um byte nulo no começo, como no Git) ou por passar de 16 MB. O conteúdo
  dos grandes não é guardado, só o nome do objeto.
- Do que é ignorado, vale a regra da primeira foto: o que já estava na foto continua nela, mesmo que passe a
  ser ignorado, e o que estava ignorado é do usuário e nunca entra. `info/exclude` e a lista global são lidos
  uma vez, no começo. Um `.gitignore` do projeto vale como está em cada foto: o que um agente esconder nele
  aparece em `not_shown`. Uma pasta ou um link que estava ignorado e que nenhuma regra cobre mais
  fica sempre em `not_shown`: o próximo `git add` pode levar o que há ali, e ninguém sabe o que mudou dentro.
- No Windows e no macOS, os nomes do índice são comparados com os do disco sem olhar maiúsculas: o Git guarda
  o primeiro nome (`Bin/x`) mesmo que a pasta passe a ser `bin`.
- Nenhum link é seguido. Junção do Windows, link absoluto para uma pasta, link que leva para fora do
  repositório e link quebrado estão sempre em `not_shown`, porque não dá para saber se o que está atrás deles
  mudou. A exceção é um link que o Git ignora: só entra quando surge, some, muda de destino ou deixa de ser
  ignorado. O teste com links simbólicos só roda fora do Windows, e ainda não foi executado.
- A foto cobre o repositório inteiro, mesmo quando o projeto é uma subpasta dele, e nunca escreve no
  repositório do usuário.
- A comparação do que está preparado para o commit aceita quatro formas do mesmo conteúdo: igual ao disco,
  com fim de linha de Unix, o commit de um repositório aninhado e o ponteiro do Git LFS.
- Os arquivos são lidos por até 16 threads: na primeira leitura, o antivírus leva milissegundos em cada um.
- Uma pasta temporária tem uma trava enquanto é usada. Cada execução começa apagando as que ficaram de um
  programa encerrado à força: só as que têm o nome e a trava do programa, com a trava livre.

Medido com 20 mil arquivos pequenos, em compilação de depuração: de 1,5 a 2,3 s por foto, de 0,5 a 0,8 s
pelo diff e de 5 a 8 s pela execução inteira com agentes falsos, com o computador livre; em uso, de 12 a 16 s.
`git fast-import` roda com `--depth=0`: a procura de conteúdos parecidos custava mais que a leitura. Com 100
arquivos binários de 12 MB, a execução foi de 243 s para 65 s.

Limites:
- Um processo que sobreviva ao agente pode mudar o repositório privado enquanto o Git trabalha nele, e conferir
  os objetos não protege disso. Medido com um agente falso, que não tem um grupo: um laço que gravava
  `* -diff` em `info/attributes` tirou o texto do diff, e a aprovação saiu sem aviso. No Windows, o processo
  teria de escapar do Job Object; nos outros sistemas, basta se soltar (`cmd &`).
- A lista de segredos vale para nomes de arquivo, então o conteúdo de uma pasta `.env/` entra no diff.
- De uma pasta que continua ignorada só se percebe se ela surgiu ou sumiu. De um arquivo ignorado ou de segredo, só o
  tamanho e a data: uma edição que restaure os dois não é percebida, e gravar o mesmo conteúdo de novo conta
  como mudança.
- O que for escrito dentro de `.git` só aparece se for referência, índice, configuração, `info/*` ou
  `hooks/*`. O que houver em uma pasta `.git` aninhada não aparece, só o commit dela. Também não aparece o que
  mudar em `.botbullpen`.
- O conteúdo de um commit que já não está no disco nem no índice é avisado (`CurrentCommit`), não revisado.
- O que o usuário tinha preparado e saiu do índice (`git reset`, `git stash`) é avisado (`Staged`). Se o commit
  também mudou, só o commit é avisado.
- Um ponteiro do Git LFS ou um submódulo que muda e tem outra caixa no índice e no disco conta como não
  revisado: a comparação sem olhar maiúsculas vale só para o conteúdo e a remoção de arquivos.
- Um arquivo preparado com um filtro do usuário, `ident` ou `working-tree-encoding` conta como não revisado,
  porque o Git guarda outro conteúdo.
- Fluxos alternativos do NTFS não são vistos. Trocar só maiúsculas em um nome aparece como um arquivo
  removido e outro criado.
- Se um agente rodar `git clean -fdx`, a trava do projeto some, e outra execução poderia começar ao mesmo
  tempo. O registro é gravado de novo.
- Configuração nova que o Git grave sozinho no uso normal tem de entrar em `changes_in_normal_work`, para não
  virar aviso à toa.
