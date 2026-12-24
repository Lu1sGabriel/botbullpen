# Módulo `orchestration`

## O que é
A sequência fixa do programa (orquestrar, implementar, revisar) e o que o usuário configura nela.

## O que faz
- `settings.rs`: agente, modelo e instruções de cada papel, o modo automático ou manual, e se os
  implementadores usam os servidores MCP do usuário (desligado por padrão). O padrão é Claude orquestra e
  implementa e Gemini revisa. As instruções padrão vão para os agentes em pt-BR.
- `verdict.rs`: lê o veredito na última linha não vazia da revisão (`APROVADO` ou `REPROVADO`,
  ignorando espaços e `*`) e junta os vereditos de todos os revisores: uma reprovação reprova, e
  aprovar exige todos.
- `secret_files.rs`: a lista de arquivos de segredo e os pathspecs do git que os tiram de um comando
  como `git diff`.
- `workspace_snapshot.rs`: o diff do que os agentes mudaram. Tira uma foto do repositório antes
  (`take_snapshot`) e outra depois (`take_snapshot_since`, a partir da anterior) e compara as duas
  (`diff_between`). A foto é uma árvore do Git feita em um índice temporário, fora do projeto e sempre
  apagado.

## Por que existe
Quem garante a ordem dos papéis é o programa, não a memória de um agente.

## Regras
- Orquestrador e revisores são sempre só leitura; o modo vale só para os implementadores.
- Precisa de pelo menos um implementador e um revisor.
- Sem veredito do revisor, a revisão não aconteceu: nunca conta como aprovada.
- A foto nunca altera o índice, a branch nem os commits do usuário. Ela só grava objetos soltos no
  repositório, que o `git gc` apaga depois.
- O índice temporário começa como cópia do índice do usuário: vazio, ele perderia arquivos versionados
  que também estão no `.gitignore`. Os arquivos de segredo saem da cópia antes do `git add`.
- Na cópia, os arquivos marcados com `assume-unchanged` ou `skip-worktree` perdem a marca: uma mudança
  fora do diff seria aprovada sem ninguém ver. O `skip-worktree` que nunca esteve no disco fica marcado,
  para um sparse checkout não parecer exclusão.
- Quem decide o que entra é a primeira foto, não as regras de ignorar do momento: o que estava nela
  continua acompanhado, e o que estava ignorado é do usuário e nunca aparece.
- A foto cobre o repositório inteiro, mesmo quando o projeto é uma subpasta dele.
- O diff não pode depender da configuração do Git do usuário nem de variáveis `GIT_*`: opção nova vai no
  comando ou em `FIXED_SETTINGS`. Os hooks do usuário não rodam.
- Limite: a lista de segredos vale para nomes de arquivo, então o conteúdo de uma pasta `.env/` entra no diff.
- Limite: repositório aninhado sem commits faz a foto falhar. De um repositório aninhado ou submódulo só
  aparece a troca de commit; edições sem commit dentro dele não aparecem.
- Limite: `.git/info/attributes` e `.git/info/exclude` podem esconder uma mudança.
- Limite: `diff.<driver>.binary` e `xfuncname` na configuração do usuário mudam o diff dos arquivos que o
  `.gitattributes` do projeto liga a esse driver.
- Limite: a foto guarda só o nome de uma pasta ignorada, sem listar o conteúdo. Por isso não aparece
  arquivo novo do agente em uma pasta que já era ignorada na primeira foto, mesmo vazia: nem com
  `git add -f`, nem se ele tirar a regra. Também não aparecem os arquivos de uma pasta criada no lugar
  de um arquivo ignorado.
- Limite: se o agente marcar um arquivo com `skip-worktree` durante o trabalho e depois o apagar, a
  exclusão não aparece: é igual a reduzir o sparse checkout.
