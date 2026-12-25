# BotBullpen

Programa para orquestrar agentes de IA: um **orquestrador** planeja, um **implementador** altera o
projeto e um **revisor** julga o diff. Por padrão, o Claude Code orquestra e implementa e o Gemini
revisa.

Por enquanto existe o núcleo (a biblioteca) e um exemplo de console para testá-lo. Ainda não há tela.

## Requisitos

- Claude Code (`claude`) 2.1.295 ou mais novo, instalado e com login feito. Uma versão mais antiga
  segue em frente quando o programa não responde a um pedido de permissão. O programa confere a versão
  em cada tarefa: com uma mais antiga, ou que não dê para ler, a tarefa termina com erro. O Claude só
  informa a versão depois de receber o pedido, então o texto do pedido já foi enviado a ele.
- Antigravity CLI (`agy`), instalado e com login feito (testado na 1.6.4).
- Git. A pasta do projeto precisa estar em um repositório Git.
- Rust. A versão certa vem do `rust-toolchain.toml`.
- Windows. Nos outros sistemas nada foi testado.
- Um terminal com pelo menos 80 colunas de largura.

Cada execução gasta cota das suas contas. O pedido, o plano e as mudanças nos arquivos são enviados
aos serviços dos agentes.

## Como rodar

```text
cargo run --example run_in_console -- <pasta do projeto> "<pedido>" [--manual]
```

- O programa mostra o que cada agente escreve e usa. O texto que veio do agente fica em linhas
  começadas por `    | `, cortadas pelo programa para caber em 80 colunas. Em uma janela mais
  estreita, a quebra de linha do terminal cria linhas sem a marca, que podem imitar o programa.
- Os sinais `¬` e `¶` são sempre do programa. No fim de uma linha, `¬` diz que ela foi cortada ali e
  continua na linha de baixo, e `¶` que ela termina em espaço. `¬120 espaços¬` é uma contagem de
  espaços. Escritos por um agente, os dois aparecem como código.
- No texto de um agente, só aparecem como são as letras sem acento, números e sinais comuns, as letras
  acentuadas do português e de outras línguas da Europa ocidental e alguns sinais de pontuação. O
  resto (travessões, aspas curvas, `×` e `÷`, emoji, outros alfabetos, caracteres invisíveis) aparece
  como código, por exemplo `\u{fe0f}`. Ainda há caracteres parecidos entre si (`l` e `1`): leia com
  atenção.
- Quando aparecer `Permitir?`, confira o papel, a ferramenta e os detalhes. Cada pergunta tem um número,
  e a resposta precisa dele: `s 3` permite a pergunta 3 e `n 3` nega. Assim, uma resposta digitada duas
  vezes não decide a pergunta seguinte. Qualquer outra linha não decide nada, e o programa pergunta de
  novo.
- Negar pode encerrar o trabalho do agente no meio. O Gemini costuma parar no primeiro "não", e a
  execução termina com erro.
- Se os detalhes trouxerem `cwd`, a ferramenta vai agir naquela pasta, e não na raiz do projeto.
- Um pedido com mais de 8.000 caracteres, contados depois dessa conversão, é negado sem perguntar: não dá para conferi-lo no console.
  Por isso, com `--manual`, escrever um arquivo com mais de 8.000 caracteres nunca pode ser aprovado
  neste exemplo. Quando o pedido passa de 15 linhas, o programa avisa: role para cima e leia tudo.
- Se a saída do programa não for um terminal (redirecionada para um arquivo, por exemplo), todo pedido
  é negado sem perguntar.
- Para parar, digite `parar` e Enter. O programa espera os agentes terminarem e mostra o resultado.
- "Aprovado" vale só para o diff. Embaixo do resultado, o programa lista pelo nome o que mudou sem o
  revisor ver o conteúdo e o que mudou no Git durante a execução. Confira essa lista.
- O código de saída é 0 só quando o resultado é "aprovado" ou quando não houve diff, mesmo que essa lista
  não esteja vazia.

### Use `parar`, não Ctrl+C

Ctrl+C fecha o programa na hora: não há resultado e o `verdict.txt` não é gravado. No Windows, os
agentes e o que eles iniciaram terminam junto, mesmo quando o programa é encerrado à força (medido com
um agente falso). A exceção é um processo preso no próprio Windows: o programa o espera por 5 segundos e
segue. Nos outros sistemas, eles podem continuar rodando.

Uma conversa do `agy` interrompida assim fica marcada como interrompida, e o `agy server` a executa de
novo quando inicia.

## Modo automático e manual

- **Automático** (padrão): o implementador usa o modo automático do próprio agente, que age sozinho na
  maior parte do tempo e bloqueia ou pergunta o que é arriscado. Nunca pula todas as verificações.
- **Manual** (`--manual`): o implementador pergunta antes de agir. O que as suas configurações do
  agente já liberam continua sem pergunta.

O orquestrador e o revisor são sempre só leitura. O modo vale só para o implementador. Servidores MCP
(conectores) ficam desligados no Claude.

## Onde fica o registro

Em `.botbullpen/runs/<número>/`, dentro do projeto: `request.txt`, `plan.md`, `changes.diff`,
`review-1.md` e `verdict.txt`. A pasta se esconde do Git sozinha. O programa mostra o caminho. Os agentes
podem escrever ali, então tudo é gravado de novo no fim. As respostas dos revisores só aparecem ali no fim
da execução, para um revisor não ler a de outro.

Só uma execução por vez trabalha em cada pasta de projeto.

Um diff com mais de 400 KB não vai para nenhum revisor, e o resultado é "a revisão não aconteceu". Ele
fica em `changes.diff`: confira esse arquivo ou divida o pedido em partes. Pedido, plano e listas também
contam: nenhum agente recebe mais de 500 KB.

## Limites conhecidos

**O que muda e o revisor não vê por inteiro.** O programa lista estes itens pelo nome, no pedido do revisor
e no resultado:

- arquivos binários, e os que o `.gitattributes` do projeto marca com `-diff`;
- arquivos guardados por um filtro do Git, como o Git LFS (o diff mostra o que o filtro gravou), ou com o
  atributo `ident`;
- arquivos de segredo (`.env`, `.env.*`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa*`, `id_ed25519*`,
  `*credentials*.json`). A lista vale para nomes de arquivo: o conteúdo de uma pasta `.env/` entra no diff;
- arquivos e pastas ignorados pelo Git que surgiram, sumiram ou mudaram. De uma pasta que já era ignorada,
  o que muda dentro dela **não** é percebido;
- submódulos e repositórios aninhados;
- atalhos para outra pasta (junções do Windows). O programa não os segue e os lista em toda execução.

**A revisão não vale** (o resultado é "a revisão não aconteceu") se, durante a execução:

- a configuração do repositório mudar: opções locais, hooks, `info/exclude`, `info/attributes`. Se você
  mudar uma delas nesse meio tempo, o resultado é o mesmo;
- um arquivo de texto virar binário;
- o que está preparado para o próximo commit (`git add`) for diferente do que foi revisado;
- o Git não conseguir ler um arquivo ou uma pasta. O programa diz qual, quando o Git informa.

**O que ninguém percebe:**

- o que o agente fizer fora do repositório do projeto, ou em outras partes de `.git`;
- uma mudança em um arquivo ignorado ou de segredo que mantenha o tamanho e a data. O mesmo vale para um
  arquivo com filtro, se o que o Git guarda dele também não mudar;
- com `core.autocrlf`, uma mudança só de fim de linha.

**Um repositório com filtro próprio é recusado.** Se a configuração local dele mandar o Git rodar um comando
em cada arquivo (`filter.*.clean` ou `filter.*.process`), a execução não começa. Os comandos do Git LFS e os
filtros da sua configuração global são aceitos.

**Arquivos de segredo:**

- Os nomes da lista acima ficam fora do diff, e todos os agentes recebem a instrução de não abrir nem
  mostrar esses arquivos. Uma instrução não é garantia.
- O Claude, em qualquer papel, também recebe regras que negam a leitura deles pelas ferramentas de
  leitura, e só pode ler com elas dentro da pasta do projeto. Medido com o Claude real. Nas ferramentas de
  busca, a documentação só promete o melhor esforço.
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

**Onde os programas são procurados:** `claude`, `agy` e `git`, no `PATH` (os dois primeiros, também na pasta
do instalador), nunca dentro do repositório do projeto nem por um atalho que passe por ele. Vale o
repositório mais externo: se a sua pasta pessoal inteira for um repositório Git, os programas instalados nela
não são achados, e este exemplo não tem opção para informar o caminho.

**Variáveis de ambiente:** os agentes não recebem as que começam com `CLAUDE`, `ANTHROPIC`, `AI_AGENT` e
`HERDR`, inclusive `ANTHROPIC_API_KEY`: use o login do próprio `claude`. As exceções são `CLAUDE_CONFIG_DIR` e
`CLAUDE_CODE_GIT_BASH_PATH`.

**Outros:**

- No Windows, tudo o que um agente iniciou termina com ele. Nos outros sistemas, um comando que se solta
  sozinho (`cmd &`), ou o que o agente deixou aberto, pode continuar rodando, mudar o projeto depois do
  "aprovado" e sobreviver ao `parar`.
- Em projetos grandes, cada execução lê todos os arquivos três vezes para comparar o conteúdo: medido entre
  3 e 6 segundos por vez, com 20 mil arquivos pequenos.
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
- Se o implementador falhar ou você parar antes da revisão, o que já foi feito fica no projeto.
- Depois de cada resposta, ou de um erro informado pelo agente (cota esgotada, por exemplo), o programa
  consulta os limites de uso da conta: são 3 a 5 segundos a mais por agente, no máximo 10. Sem resposta, o limite não aparece.
- Com proxy (`HTTP_PROXY` ou `HTTPS_PROXY`), defina também `NO_PROXY=127.0.0.1`: os pedidos de
  permissão do Claude vão para um servidor local. Sem isso, não foi conferido se eles chegam (se não
  chegarem, o Claude nega).

## Dependências

O motivo de cada uma, o que ela traz junto e as alternativas estão em
[docs/adr/0002-dependencias.md](docs/adr/0002-dependencias.md).

- `serde`, `serde_json`: o JSON dos protocolos dos agentes.
- `thiserror`: a declaração dos erros.
- `getrandom`: os códigos aleatórios secretos.
- `process-wrap`: encerra o agente e o Git com tudo o que eles iniciaram, também quando o BotBullpen é fechado à
  força (no Windows).
