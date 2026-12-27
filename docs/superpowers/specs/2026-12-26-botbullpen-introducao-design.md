# Introdução que prepara os programas: desenho

Pedido do usuário: uma introdução que instala sozinha as ferramentas de linha de comando do Claude, do Antigravity e do
Codex, sem ele fazer nada além de entrar nas contas.

## Fatos, conferidos em 26/12/2026 nas páginas oficiais

| Programa | Método que a página recomenda no Windows | Onde fica o programa | Administrador |
|---|---|---|---|
| Claude Code | `irm https://claude.ai/install.ps1 \| iex` ([setup](https://code.claude.com/docs/en/setup)) | `%USERPROFILE%\.local\bin` | A página diz que não precisa |
| Antigravity CLI | `irm https://antigravity.google/cli/install.ps1 \| iex` ([instalação](https://antigravity.google/docs/cli/getting-started)) | `%LOCALAPPDATA%\agy\bin` | A página não fala; o script não pede |
| Codex | `irm https://chatgpt.com/codex/install.ps1 \| iex` ([README](https://github.com/openai/codex)) | `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin` | O script não pede |
| Git | `winget install --id Git.Git -e --source winget` ([git-scm](https://git-scm.com/install/windows)) | `%LOCALAPPDATA%\Programs\Git\cmd` ou `%ProgramFiles%\Git\cmd` | Pode pedir |

- Os três scripts conferem a soma do que baixam e não fazem perguntas. O do Codex só dispensa perguntas com
  `CODEX_NON_INTERACTIVE=1`. O do Antigravity e o do Claude trocam de endereço por redirecionamento, sempre em HTTPS.
- Entrar: `claude auth login`, `agy login`, `codex login`. Saber se há sessão: `claude auth status`, `agy login --status`,
  `codex login status`; o código de saída 0 quer dizer que sim
  ([Claude](https://code.claude.com/docs/en/cli-reference), [Antigravity](https://antigravity.google/docs/cli/reference),
  [Codex](https://learn.chatgpt.com/docs/developer-commands.md)).
- PowerShell 5.1: `-NoProfile`, `-NonInteractive` e `-Command`; `exit N` vira o código de saída, e um erro que para o script
  vira 1 ([about_PowerShell_exe](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_powershell_exe?view=powershell-5.1)).
  Com `-Command` a política de execução não se aplica, então não passamos `-ExecutionPolicy`.
- Desde dezembro de 2025 o `Invoke-WebRequest` do PowerShell 5.1 pergunta antes de interpretar uma página, o que travaria um
  script sem janela. A Microsoft recomenda `$PSDefaultParameterValues['Invoke-WebRequest:UseBasicParsing'] = $true`
  ([KB5074596](https://support.microsoft.com/help/5074596)). É o modo mais seguro, e não o contrário.
- Os três endereços, pedidos só com `HEAD` pelo PowerShell 5.1, anunciam o tamanho (`Content-Length`: 3189, 7165 e 71048
  bytes). Recusar uma resposta sem fim conhecido não impede nenhum dos três.
- `claude update` atualiza na hora ([setup](https://code.claude.com/docs/en/setup#update-manually)). Em uma instalação feita
  pelo WinGet ele diz que já está atualizado, sem atualizar: por isso a versão é conferida depois.
- O WinGet vem com o App Installer e pode faltar. Os códigos de erro dele são
  [documentados](https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md).

## Caminhos considerados

1. **Scripts oficiais para os três, WinGet para o Git (escolhido).** É o que cada página recomenda. Os três se atualizam
   sozinhos depois. Contra: um script vem da internet a cada vez, então a tela diz de onde, antes do clique.
2. **WinGet para tudo.** Um mecanismo só, com códigos de erro claros. Contra: pelo WinGet o Claude não se atualiza sozinho, não
   é o método recomendado de nenhum dos três, e em um computador sem WinGet nada seria instalado.
3. **Só abrir as páginas.** O mais simples e sem risco. Contra: não é o que foi pedido. Fica como saída quando a instalação
   não dá certo, e como único caminho no macOS e no Linux, que não foram testados.

## Decisões

- **Nada sem o clique.** O estado só põe um programa na fila por uma ação da pessoa nessa tela. O botão não recebe o foco
  sozinho, e um clique que chega logo depois da troca de passo não conta: era para o passo anterior.
- **Endereços e comandos são constantes.** `OfficialAddress` só pode ser criado dentro do módulo. O caminho de um programa vai ao
  PowerShell por variável de ambiente, nunca montado dentro de um comando.
- **Um programa que existe nunca é reinstalado.** A procura é repetida logo antes de instalar. Um caminho errado nas
  configurações é para corrigir, não para instalar por cima.
- **Achado não é instalado.** Um arquivo que não abre ou não escreve nada é "Não abre". Se a conferência foi cancelada, demorou
  ou faltou memória, é "Demorou a responder". Uma instalação que falhou continua como falha até o programa responder.
- **Versão em um formato desconhecido** é só um aviso ("Não deu para conferir"): o programa abre, "Entrar" aparece, e nada
  oferece apagá-lo.
- **O arquivo pela metade** só é apagado por um botão com o nome dele, e só se uma instalação desta mesma janela o deixou e o
  tamanho e a data continuam iguais. Antes de apagar, ele é conferido de novo. Nos outros casos, a tela mostra o arquivo e
  "Abrir a pasta", e a pessoa decide. Se o caminho veio das configurações, a saída é "Abrir as configurações".
  Recusado: apagar sozinho ao falhar, porque o programa mexeria em arquivos sem pedir.
- **Um script cortado nunca roda.** O tamanho recebido é comparado com o anunciado.
- **Claude antigo:** "Atualizar" roda o `claude update` oficial com os cuidados de uma instalação.
- **Os botões não trocam de lugar.** O que instala tem um lugar só, apagado durante a conferência, e um clique até meio segundo
  depois de os botões mudarem não conta.
- **Demora:** depois de 5 minutos a tela diz que ainda está trabalhando. Nada para sozinho.
- **Uma instalação por vez**, e nunca junto com uma execução dos agentes, nos dois sentidos.
- **Cancelar e fechar** encerram a árvore de processos inteira. Fechar pergunta antes. Limite: o que o Windows abriu como
  administrador fica fora do nosso alcance.
- **O que o instalador escreve** fica só em "Detalhes", limpo, no máximo 16 KiB, sem registro.
- **Depois de instalar**, o programa é procurado também na pasta documentada, porque o `PATH` deste processo é antigo. As
  pastas são constantes; a do projeto continua recusada. O Git novo só entra no `PATH` dos agentes quando o BotBullpen
  abre de novo, e a tela diz isso.
- **Entrar** abre o login da própria ferramenta em uma janela de console visível, fora do nosso grupo de processos: encerrá-la
  fecharia também o navegador que ela abriu. O BotBullpen só espera a janela fechar e pergunta o estado.
- **Primeira vez:** `is_introduction_unfinished` nas configurações, na versão 3 do arquivo. Um arquivo antigo conta como visto.
  Sair da introdução por qualquer caminho conta como visto; fechar o programa no meio dela, não.
- **Codex:** esta parte não mexe nos agentes. `SetupProgram` é um tipo próprio, porque o Git não é um agente. O Codex é instalado
  e entra na conta como os outros, no caminho das configurações se houver um. A tela diz que ele ainda não foi testado com uma
  conta de verdade. Em aberto: a introdução não atualiza um Codex antigo nem prepara a proteção dele no Windows. Quem avisa
  sobre os dois é a conferência, com o endereço da página oficial.
- **Arte:** um escritório de verdade do `office_life`, com fatos inventados só para esta tela, onde a personagem reage a cada
  passo. O escritório do usuário não muda por causa dela. Ele fica na rua, no estilo escolhido, sem ninguém passando.
- Fixo no código: receitas, endereços e pastas (mecanismo e segurança). Dinâmico: só `is_introduction_unfinished`.

## Partes

- `src/agent_installation/` (núcleo): receitas, execução do instalador, sessão, janela de login e páginas oficiais.
- `desktop/src/office_state/introduction.rs`: os passos e as linhas, sem Bevy, disco ou relógio.
- `desktop/src/screen/introduction*.rs`: desenho, trabalhos em outras threads e a cena.
