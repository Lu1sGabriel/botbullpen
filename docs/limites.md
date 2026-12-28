# Limites e segurança

O que o BotBullpen não garante, o que o revisor não vê e o que ainda não foi testado. Leia antes de usá-lo em um projeto que
importa. Como usar está no [guia](guia.md).

- [Limites da janela](#limites-da-janela)
- [Limites da execução](#limites-da-execução)

## Limites da janela

- Linux e macOS não foram testados. No macOS, a escolha da pasta não deve funcionar: a biblioteca (`rfd`) só abre essa
  janela na thread principal, e o programa a abre em outra.
- A introdução só instala no Windows. Nos outros sistemas ela mostra os endereços oficiais.
- Cancelar uma instalação encerra tudo o que ela abriu, menos o que o Windows abriu como administrador.
- Com duas janelas do programa abertas, valem as configurações da que gravou por último.
- Um projeto cujo caminho tem caracteres inválidos em Unicode só vale até fechar o programa.
- O aviso de que um trabalho reprovado ficou fora da revisão se perde quando o programa fecha.
- "Permitir" fica apagado enquanto a janela está sem o foco. Mas ela não percebe quando está com o foco e coberta por outra.
- Ela não chama a atenção na barra de tarefas quando um agente pede permissão: olhe a janela de vez em quando.
- Não foram testados: leitor de tela de verdade, tela de toque, um segundo monitor e a escala do Windows em 150 %.

## Limites da execução

**O que muda e o revisor não vê por inteiro.** O programa lista estes itens pelo nome, no pedido do revisor
e no resultado:

- arquivos binários e os com mais de 16 MB;
- mudanças de fim de linha (de Windows ou de Unix): o diff mostra só o que mudou no texto. Um arquivo que
  já existia e mistura os dois tipos é listado sempre que muda. Um arquivo de texto novo com os dois tipos
  entra inteiro no diff, sem aviso;
- arquivos de segredo (`.env`, `.env.*`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa*`, `id_ed25519*`,
  `*credentials*.json`). A lista vale para nomes de arquivo: o conteúdo de uma pasta `.env/` entra no diff;
- arquivos e pastas ignorados pelo Git que surgiram, sumiram ou mudaram. De uma pasta que já era ignorada,
  o que muda dentro dela **não** é percebido, a não ser que ela deixe de ser ignorada: aí ela é sempre
  listada, só com o nome;
- submódulos e repositórios aninhados com outro commit, ou que surgiram ou sumiram. Os arquivos deles entram
  no diff como os outros;
- atalhos para outra pasta (junções do Windows) e links que levam para fora do repositório ou a lugar nenhum. O
  programa não os segue e os lista em toda execução. A exceção é um link que o Git ignora: só é
  listado quando surge, some, muda de destino ou deixa de ser ignorado.

O diff mostra o que está no disco, não o que o Git guardaria: filtros, Git LFS e `.gitattributes` não mudam
nada nele.

**O que mudou no Git** também vai no pedido do revisor e no resultado, mesmo quando a revisão não aconteceu:
commit, branch, tag, o que foi preparado com `git add` ou deixou de estar, e as configurações, os hooks e os arquivos de
`.git/info`. Nada disso invalida a revisão, então confira antes do próximo `git commit` ou `git push`: uma
configuração pode rodar um comando ou trocar o destino do envio. O conteúdo de um commit que já não está no
disco não foi revisado.

**A revisão não vale** (o resultado é "a revisão não aconteceu") se, durante a execução:

- um arquivo de texto virar binário;
- o que está preparado para o próximo commit (`git add`) for diferente do que foi revisado. Conta como
  diferente o que um filtro seu ou o `working-tree-encoding` transformar; o Git LFS e o fim de linha, não;
- um arquivo ou uma pasta não puder ser lido, ou tiver um nome que não é Unicode válido. O programa diz qual.

**O que ninguém percebe:**

- o que o agente fizer fora do repositório do projeto, ou em outras partes de `.git`;
- uma mudança em um arquivo ignorado ou de segredo que mantenha o tamanho e a data;
- um conteúdo escondido em um fluxo alternativo do NTFS (`arquivo.txt:outro`);
- um processo que sobreviva ao agente e mexa nas cópias temporárias enquanto o Git as compara: ele pode
  esconder uma mudança do diff. No Windows, teria de escapar do grupo que termina com o agente; nos outros
  sistemas, basta se soltar (`cmd &`).

**Arquivos de segredo:**

- Os nomes da lista acima ficam fora do diff, e todos os agentes recebem a instrução de não abrir nem
  mostrar esses arquivos. Uma instrução não é garantia.
- O Claude, em qualquer papel, também recebe regras que negam a leitura deles pelas ferramentas de
  leitura, em qualquer pasta. Nas ferramentas de busca, a documentação só promete o melhor esforço.
- Com essas ferramentas, o Claude não abre arquivos fora da pasta do projeto, **menos os que ele mesmo usa em
  `~/.claude`**: skills, plugins, regras, agentes, comandos e o `CLAUDE.md`, pela
  [documentação](https://code.claude.com/docs/en/settings-reference#permissions-blockreadsoutsideworkingdirectories).
  Com o Claude real, um arquivo fora do projeto foi negado e um de `~/.claude/rules` foi aberto. Não guarde
  segredos nesses arquivos. O do login do Claude (`.credentials.json`) está na lista de segredos.
- **Um comando de terminal do implementador ainda pode ler qualquer arquivo**, dentro ou fora do projeto.
  No modo automático isso pode acontecer sem pergunta (medido: um `cat` fora da pasta rodou).
- O `agy` não tem nenhuma dessas regras.
- Um segredo com outro nome, copiado para outro arquivo ou renomeado, entra no diff, no registro e no
  pedido do revisor.

**O que não é carregado no Claude:** as configurações do projeto (`.claude/settings.json` e
`.claude/settings.local.json`), o `.mcp.json` e os servidores MCP locais. Elas poderiam rodar comandos sem um clique, mesmo em
uma pasta que você nunca marcou como confiável. Por isso, também não valem os hooks do projeto nem as
regras `allow`, `ask` e **`deny`** dele: se você depende de uma regra `deny`, coloque-a nas suas
configurações pessoais. Pela documentação, também ficam de fora as skills, os comandos e os subagentes
do projeto, o `CLAUDE.local.md`, o `CLAUDE.md` e os `.claude/rules/*.md`. O programa pede a cada agente
que leia estes dois últimos, pelo nome. Quem planeja e implementa deve segui-los como convenção, nunca como
permissão; o revisor deve usá-los só como critério. São instruções, não garantia.

**Publicar:** no Claude, `git push` e `gh` pedem o seu clique também no modo automático. A regra olha o
começo do comando: `git -C . push`, ou um script que publica, não é reconhecido, e aí decide a verificação
do modo automático. O `agy` não tem essa regra.

**Projetos que o Gemini recusa:** o `agy` roda sem perguntar os comandos (hooks) que estiverem nas pastas
`.agents`, `.agent`, `_agents` e `_agent` do projeto, até em tarefa só de leitura. Por isso o programa não
o inicia quando uma delas, na pasta do projeto ou em uma acima até o repositório mais externo, tem algo além
de regras, skills, workflows em `.md` e arquivos comuns como `README.md`. Nem quando existe um
`.gemini/config.json`. Isso é conferido antes do primeiro agente, se algum papel usa o Gemini, e de novo a
cada início do `agy`. A mensagem diz qual é o arquivo, que pode ser inofensivo: tire-o dessas pastas, ou use
o Claude no papel do Gemini.

**O Codex, ainda não testado com uma conta de verdade:**

- No Windows, ele só roda com a proteção (sandbox) dele pronta. No Windows 11 atualizado, o programa liga a do próprio sistema
  só para a tarefa. Nos outros, configure-a no Codex pela
  [página oficial](https://learn.chatgpt.com/docs/windows/windows-sandbox).
- Só leitura quer dizer que ele não escreve. Ele ainda pode **ler o disco inteiro**, também arquivos de segredo, e o que lê vai
  para a OpenAI.
- Ele não orquestra nem revisa se você tem regras próprias em `.codex\rules`: uma regra que libera um comando valeria também
  na tarefa só de leitura.
- **Os hooks do seu próprio Codex continuam valendo para quem implementa.** Um deles, como o `PermissionRequest`, pode responder
  antes do BotBullpen e permitir um pedido **sem o seu clique**. Quem orquestra e revisa roda sem eles e sem o programa do
  `notify`, porque os dois rodam fora da proteção.
- **Um comando que você permite pode rodar fora da proteção do Codex**: pode mexer em qualquer pasta sua e usar a internet. O
  próprio pedido avisa. Permita só o que você entende.
- Antes de cada tarefa, ele precisa confirmar que as opções que o BotBullpen desliga estão mesmo desligadas. Se uma versão nova
  mudar o nome de uma delas, nada roda, e a mensagem diz qual foi.
- Ele não pode chamar outros agentes, porque eles trabalhariam sem aparecer no escritório. Se chamar um, a tarefa para com um
  erro.
- Um projeto com uma pasta `.codex` ou `.agents\plugins`, a não ser com arquivos comuns como `README.md`, é recusado.
- No modo manual, ele pergunta antes de cada mudança e de cada comando que escreve ou usa a rede. Pedido de rede é sempre
  negado, porque a resposta valeria para mais de um.

**Onde os programas são procurados:** `claude`, `agy`, `codex` e `git`, no `PATH` e na pasta em que o instalador oficial de
cada um os põe, nunca dentro do repositório do projeto nem por um atalho que passe por ele. Vale o
repositório mais externo: se a sua pasta pessoal inteira for um repositório Git, os programas instalados nela
não são achados. Na janela, você pode informar o caminho do `claude`, do `agy` e do `codex` nas configurações, fora da pasta do
projeto. O do `git`, não. O exemplo de console não tem essa opção.

**Variáveis de ambiente:** os agentes não recebem as que começam com `CLAUDE`, `ANTHROPIC`, `CODEX`, `AI_AGENT` e
`HERDR`, inclusive `ANTHROPIC_API_KEY`: use o login do próprio programa. As exceções são `CLAUDE_CONFIG_DIR`,
`CLAUDE_CODE_GIT_BASH_PATH`, `CODEX_HOME`, `CODEX_SQLITE_HOME` e `CODEX_CA_CERTIFICATE`.

**Outros:**

- No Windows, tudo o que um agente iniciou termina com ele. Nos outros sistemas, um comando que se solta
  sozinho (`cmd &`), ou o que o agente deixou aberto, pode continuar rodando, mudar o projeto depois do
  "aprovado" e sobreviver ao `parar` e ao "Parar tudo".
- Cada execução lê todos os arquivos três vezes e guarda uma cópia de cada vez na pasta temporária do
  sistema, menos dos que passam de 16 MB. As cópias são apagadas no fim; se o programa for encerrado à força,
  na próxima execução. Medido em um computador, sem contar os agentes, com 20 mil arquivos pequenos: de 5 a
  8 segundos no total com ele livre, e de 12 a 16 com ele em uso. Na primeira leitura, por causa do antivírus,
  de 24 a 39. Muitos arquivos binários de até 16 MB pesam mais: com 100 deles, de 12 MB, foram de 65
  a 80 segundos.
- **O "só leitura" não é garantido no `agy`.** A proteção é o programa negar o que o `agy` pergunta, e
  uma regra `allow` ou `toolPermission: "always-proceed"` nas suas configurações libera sem pergunta.
  Se os arquivos mudarem durante a revisão, ela não vale.
- O `agy` sempre carrega os servidores MCP que você configurou nele. Para bloquear, use a regra
  `mcp(*)` em `permissions.deny`.
- No `agy`, editar a pasta temporária do sistema não gera pergunta: não use essa pasta como projeto.
- O Claude executa comandos só de leitura sem perguntar, e as suas configurações e o seu `CLAUDE.md`
  global são carregados.
- Se o agente desistir de um pedido, a pergunta pode continuar na tela, e a resposta não faz nada. No
  Claude, você tem cerca de 10 minutos para responder.
- O que você editar no projeto durante a execução é visto como feito pelos agentes; durante a revisão,
  invalida a revisão.
- Se o implementador falhar ou você parar antes da revisão, o que já foi feito fica no projeto. Quando ele
  falha, o diff do que foi feito fica em `changes.diff`, se der para fazê-lo; quando você para com ele ainda
  trabalhando, não há esse arquivo.
- Depois de cada resposta, ou de um erro informado pelo agente (cota esgotada, por exemplo), o programa
  consulta os limites de uso da conta: são 3 a 5 segundos a mais por agente, no máximo 10. Sem resposta, o limite não aparece.
- Com proxy (`HTTP_PROXY` ou `HTTPS_PROXY`), defina também `NO_PROXY=127.0.0.1`: os pedidos de
  permissão do Claude vão para um servidor local. Sem isso, não foi conferido se eles chegam (se não
  chegarem, o Claude nega).
