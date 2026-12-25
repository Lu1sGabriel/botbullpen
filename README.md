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
- Quando aparecer `Permitir? (s/n)`, confira o papel, a ferramenta e os detalhes. Só `s` (ou `S`)
  permite; qualquer outra resposta nega. Uma linha enviada com Enter antes da pergunta não vale.
  **Atenção:** um `s` digitado antes, ainda sem Enter, permite se você apertar Enter depois que a
  pergunta aparecer.
- Um pedido com mais de 8.000 caracteres, contados depois dessa conversão, é negado sem perguntar: não dá para conferi-lo no console.
  Por isso, com `--manual`, escrever um arquivo com mais de 8.000 caracteres nunca pode ser aprovado
  neste exemplo. Quando o pedido passa de 15 linhas, o programa avisa: role para cima e leia tudo.
- Se a saída do programa não for um terminal (redirecionada para um arquivo, por exemplo), todo pedido
  é negado sem perguntar.
- Para parar, digite `parar` e Enter. O programa espera os agentes terminarem e mostra o resultado.
- O código de saída é 0 só quando o resultado é "aprovado" ou "nada mudou".

### Use `parar`, não Ctrl+C

Ctrl+C fecha o programa na hora: não há resultado, o `verdict.txt` não é gravado e o programa não
tem chance de encerrar os agentes. O Windows envia o Ctrl+C aos processos do mesmo console; os que
estão em outro grupo ou em outro console não o recebem. Medido no Windows:

- com um agente falso, um processo em outro grupo ou em outro console **continuou rodando** depois do
  Ctrl+C. Com `parar`, a mesma árvore falsa terminou inteira, o que não vale para todo caso (veja os
  limites abaixo);
- com o `claude` real, interrompido no planejamento, nada ficou rodando. Com um comando ou um servidor
  MCP em andamento, e com o `agy`, não foi medido.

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
`review-1.md` e `verdict.txt`. A pasta se esconde do Git sozinha. O programa mostra o caminho.

Um diff com mais de 400 KB não vai para nenhum revisor, e o resultado é "a revisão não aconteceu". Ele
fica em `changes.diff`: confira esse arquivo ou divida o pedido em partes.

## Limites conhecidos

**O que pode ficar fora do diff, mesmo com o resultado "aprovado":**

- Arquivos de segredo (`.env`, `.env.*`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa*`, `id_ed25519*`,
  `*credentials*.json`). Se só eles mudarem, o resultado é "nada mudou". A lista vale para nomes de
  arquivo: o conteúdo de uma pasta `.env/` entra no diff.
- Arquivos ignorados pelo Git, inclusive uma pasta nova que traz o próprio `.gitignore` com `*`
  (ambientes virtuais e caches), e arquivos novos em uma pasta que já era ignorada.
- O conteúdo de um submódulo ou de um repositório aninhado. De um repositório novo com commits, o
  revisor vê só a linha `+Subproject commit <id>`; de um que já existia, só a troca de commit. Os
  arquivos e as edições sem commit dentro dele não aparecem.
- O que `.git/info/exclude`, `.git/info/attributes` ou um driver de diff configurado esconderem.
- A exclusão de um arquivo que o agente tenha marcado antes com `skip-worktree`.

**O que o diff nunca mostra:** o que o agente fizer fora do repositório do projeto, ou dentro de `.git`
(hooks e configuração, por exemplo). Nada disso é revisado.

**Arquivos de segredo:**

- Os nomes da lista acima ficam fora do diff, e todos os agentes recebem a instrução de não abrir nem
  mostrar esses arquivos. Uma instrução não é garantia.
- O Claude que orquestra ou revisa também recebe regras que negam a leitura deles pelas ferramentas de
  leitura. Nas de busca, a documentação do Claude só promete o melhor esforço, e um comando de terminal
  ainda pode ler o arquivo. O efeito dessas regras não foi medido com o Claude real. O implementador e
  o `agy` não as têm.
- Um segredo com outro nome, copiado para outro arquivo ou renomeado, entra no diff, no registro e no
  pedido do revisor.

**O que não é carregado no Claude:** as configurações do projeto (`.claude/settings.json` e
`.claude/settings.local.json`), o `.mcp.json` e os servidores MCP locais. Elas poderiam rodar comandos sem um clique, mesmo em
uma pasta que você nunca marcou como confiável. Por isso, também não valem os hooks do projeto nem as
regras `allow`, `ask` e **`deny`** dele: se você depende de uma regra `deny`, coloque-a nas suas
configurações pessoais. Pela documentação, também ficam de fora as skills, os comandos e os subagentes
do projeto, o `CLAUDE.local.md`, o `CLAUDE.md` e os `.claude/rules/*.md`. O programa pede a cada agente
que leia estes dois últimos e os siga como convenção, nunca como permissão.

**Variáveis de ambiente:** os agentes não recebem as que começam com `CLAUDE`, `ANTHROPIC` e `AI_AGENT`,
inclusive `ANTHROPIC_API_KEY`: use o login do próprio `claude`. As exceções são `CLAUDE_CONFIG_DIR` e
`CLAUDE_CODE_GIT_BASH_PATH`.

**Outros:**

- Um comando que se solta sozinho (`cmd &`), ou um programa cujo processo pai já terminou, pode
  continuar rodando depois da resposta, mudar o projeto depois do "aprovado" e sobreviver ao `parar`.
- `parar` espera o Git terminar a foto do projeto que estiver fazendo. Em projetos muito grandes isso
  pode demorar.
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

O motivo de cada uma está em [docs/adr/0002-dependencias.md](docs/adr/0002-dependencias.md).
