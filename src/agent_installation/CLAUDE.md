# Módulo `agent_installation`

## O que é
Prepara os programas de que uma execução precisa: Claude Code, Antigravity, Codex e Git. Diz o que falta, roda o instalador
oficial de cada um e abre o login da própria ferramenta. Sem Bevy nem tela.

## O que faz
- `recipes.rs`: de onde vem cada programa, os termos e quem faz. Tudo constante, com o endereço da página de onde foi lido.
- `installer.rs`: roda um instalador sem janela, explica como terminou e guarda o fim do que ele escreveu. Também roda
  `claude update` e troca o arquivo que uma instalação deixou pela metade.
- `powershell.rs`: o Windows PowerShell da pasta do sistema, sem perfil e sem perguntas.
- `sign_in.rs`: abre o login em uma janela de console visível, pergunta se há sessão e abre uma página oficial.
- `mod.rs`: `check_setup`, que olha um programa sem mudar nada.

## Por que existe
Para o usuário não precisar de terminal. O desenho, com os endereços e os caminhos recusados, está em
`docs/superpowers/specs/2026-12-26-botbullpen-introducao-design.md`.

## Regras
- Nada aqui começa sozinho. Quem chama só chama depois do clique do usuário naquele programa, um de cada vez, e nunca na
  thread da janela.
- `OfficialAddress` só nasce em `recipes.rs`. Nunca crie um a partir de configuração, projeto, resposta da rede ou texto.
- Um script é constante. O caminho de um programa vai por variável de ambiente, nunca dentro do script.
- Não passe `-ExecutionPolicy`, não desligue antivírus e não pule a conferência de um instalador.
- Um programa que existe nunca é reinstalado, atualizado nem removido por conta própria. Caminho errado nas configurações se
  corrige lá.
- `replace_what_was_left` é a única função que apaga algo: um arquivo só, na pasta do script do fabricante, que ainda não
  responde, e que veio de `InstallationEnd::left` com o mesmo tamanho e a mesma data (`ProgramFile`). Quem chama já mostrou o
  nome do arquivo à pessoa.
- Achar o arquivo não basta: sem abrir, ou sem escrever nada, é `DoesNotAnswer`. Cancelar, demorar ou faltar memória é
  `NoAnswerYet`, porque não diz nada sobre o programa. Nenhum dos dois conta como instalado.
- Um programa que abre e escreve a versão em um formato novo é `UnknownVersion`: só um aviso, e nunca é apagado.
- Um script que chegou pela metade nunca roda. Por isso o tamanho recebido é comparado com o anunciado, e uma resposta sem
  tamanho e sem blocos é recusada: ninguém saberia onde ela acaba.
- O instalador roda em um `ProcessTree`: cancelar encerra tudo o que ele abriu. Fica fora o que o Windows abriu como
  administrador.
- O login fica fora do `ProcessTree` de propósito: encerrar a árvore fecharia o navegador que ele abriu. Cancelar só para de
  esperar.
- Da sessão só se usa o código de saída do comando oficial. O que ele escreve pode ter dados da conta, e ninguém lê.
- O que um instalador escreve é texto de fora: `InstallationEnd` não tem `Debug`, e a tela limpa antes de mostrar.
- `PSModulePath` sai do ambiente: o do PowerShell 7 esconderia os módulos do 5.1.
- Testes: `tests/agent_installation.rs` monta um computador de mentira, onde o PowerShell, o WinGet e os programas são cópias
  do `fake_agent`. Os testes do script usam o PowerShell de verdade, com um endereço em `127.0.0.1`. Nenhum teste baixa ou
  instala nada, e assim deve continuar.
- No macOS e no Linux nada roda (`CAN_INSTALL`): a tela só mostra o endereço, porque ninguém testou lá.

## O que não foi testado
Os instaladores e os logins de verdade: só o usuário os roda.
