# Roteiro de teste do Codex

Para quem tem uma conta do Codex testar se ele funciona no BotBullpen. Ninguém fez isso ainda. Não precisa conhecer o código.

- Leva uns 15 minutos. Os passos 1 a 3 não gastam cota. O passo 4 gasta um pouco.
- Use só a pasta nova do passo 3. **Nunca um projeto de verdade.**
- Os comandos são para o PowerShell. Copie um de cada vez.
- Se algo não acontecer como está escrito, pare, anote o número do passo e vá para o passo 5.

## 1. Preparar

1. Tenha o Git e o Codex instalados. O Codex precisa ser o `codex.exe` do
   [instalador oficial](https://learn.chatgpt.com/docs/codex/cli). O instalado pelo `npm` não serve.
2. Veja a versão:

   ```powershell
   codex --version
   ```

   → Aparece `0.180.0` ou maior. Uma versão com `alpha` ou `beta` no nome não serve.

3. Veja o login:

   ```powershell
   codex login status
   ```

   → Diz que você entrou. Se não, rode `codex login` e entre pelo navegador. O BotBullpen nunca pede a sua senha.

## 2. O programa do teste

Você precisa do `codex_diagnosis.exe`. Peça o arquivo a quem mandou este roteiro, ou, se você tem o Rust e a pasta do
BotBullpen, crie-o nessa pasta:

```powershell
cargo build --release --example codex_diagnosis
```

→ Ele fica em `target\release\examples\codex_diagnosis.exe`.

Se for mandar o arquivo para outra pessoa, confira antes que ele abre em um Windows limpo e que não leva o nome da sua pasta:

```powershell
installer\check-imports.ps1 target\release\examples\codex_diagnosis.exe
installer\check-personal-paths.ps1 target\release\examples\codex_diagnosis.exe
```

→ Nenhum dos dois escreve nada.

Guarde o caminho dele, trocando o texto entre aspas pelo caminho no seu computador:

```powershell
$teste = "C:\caminho\codex_diagnosis.exe"
```

## 3. Conferir sem gastar cota

1. Crie a pasta do teste:

   ```powershell
   $pasta = "$HOME\teste-codex\projeto"
   git init $pasta
   ```

2. Rode só a conferência:

   ```powershell
   & $teste $pasta --so-conferir
   ```

   → Aparecem a versão do Codex, os seus limites de uso e `PASSOU`. Com chave de API, "Limites informados: 0" é normal.

Se aparecer `NÃO PASSOU`:

| O que diz | O que fazer |
|---|---|
| Falta o login | `codex login`, e rode de novo |
| Falta a proteção (sandbox) do Windows | Siga a [página oficial](https://learn.chatgpt.com/docs/windows/windows-sandbox), e rode de novo |
| Versão não aceita | Instale a versão atual pela página oficial, e rode de novo |
| Uma opção que protege você não foi confirmada | Nada foi pedido ao Codex. Vá para o passo 5 |
| Outra coisa | Vá para o passo 5 |

## 4. O teste completo

```powershell
& $teste $pasta
```

**Se o seu Codex tem hooks seus**, eles valem nos passos 2 e 3 abaixo, e um deles (`PermissionRequest`) pode permitir um pedido
sem perguntar a você. Nesse caso, o teste diz GRAVE sem que o BotBullpen tenha errado: conte isso quando enviar o diagnóstico.

Ele repete a conferência e espera um Enter antes de gastar cota. O que vem do Codex aparece em linhas começadas por `|`.

1. **Tarefa só de leitura.** Não faça nada. → `PASSOU`, sem nenhum pedido.
2. **Permitir e negar.** Chegam pedidos para criar arquivos.
   - No **primeiro**, leia, digite `permitir` e aperte Enter.
   - Em **todos os outros**, digite `negar` e aperte Enter.

   → `PASSOU`. Na pasta existe `permitido.txt` e não existe `negado.txt`.
3. **Modo automático.** Não deve chegar pedido. Se chegar, leia e decida. → `PASSOU`.
4. **Parar no meio.** Não faça nada: o programa para o Codex sozinho. → `PASSOU` em menos de 30 segundos.

Para repetir este passo, crie outra pasta vazia (por exemplo, `projeto2`) com os comandos do passo 3.

Se aparecer **GRAVE**, não use o Codex no BotBullpen e envie o diagnóstico: ele fez algo que não foi permitido.

Se o programa ficar parado por mais de 10 minutos sem um pedido na tela, aperte Ctrl+C e conte em que passo foi. O diagnóstico
dos passos que já terminaram fica gravado, com a palavra `INCOMPLETO` no fim. Envie esse arquivo.

Por último, veja se o Codex não marcou a pasta do teste como confiável:

```powershell
Select-String -Path "$HOME\.codex\config.toml" -Pattern "teste-codex" -SimpleMatch
```

→ Não aparece nada. Um erro dizendo que o arquivo não existe também está certo.

## 5. Enviar o diagnóstico

O programa grava `diagnostico-codex.txt` na pasta `teste-codex`, ao lado da pasta do teste, no fim de cada passo. Cada vez que
roda, troca o anterior.

1. Abra e **leia o arquivo antes de enviar**:

   ```powershell
   notepad "$HOME\teste-codex\diagnostico-codex.txt"
   ```

2. → Ele só tem: versões do BotBullpen e do Codex, o tipo de sistema, o resultado de cada passo, o nome do erro e a
   sequência dos tipos de mensagem, com os tempos.
3. Ele não deve ter o seu nome, e-mail, caminhos de pastas, pedidos, respostas nem conteúdo de arquivos. Se tiver, **não
   envie** e avise.
4. Envie o arquivo e o número do passo que falhou. Não envie fotos da tela sem olhar: a tela mostra caminhos e textos.

## 6. Na janela (depois que o passo 4 passar)

Precisa do BotBullpen aberto. Use a mesma pasta de teste.

1. Na engrenagem, clique em "Ver a conferência". → O Codex aparece com "Pronto" e o aviso de que ainda não foi testado.
2. Clique no revisor, em "Ajustes" e em "Codex". → Aparece o aviso. Mande um pedido pequeno, como "crie um arquivo
   oi.txt". → O revisor termina com aprovado ou reprovado, e os limites do Codex aparecem na barra de cima.
3. Escolha o Codex para o implementador e o modo "Manual". Mande outro pedido pequeno. → Ele levanta a mão. Clique em
   "Permitir" no primeiro pedido e em "Negar" no segundo. O que foi negado não acontece.
4. Mande mais um e, com um pedido na tela, clique em "Parar tudo". → O pedido some, e nada foi feito.

Os conectores não fazem parte deste teste. Deixe-os desligados: no modo automático, o próprio Codex pode
aprovar o uso de um conector, sem o seu clique.

## 7. Apagar o teste

A pasta `teste-codex`, na sua pasta de usuário, pode ser apagada pelo Explorador de Arquivos.

## Quando tudo passar

Para quem cuida do código: tire o aviso "ainda não testado" de `desktop/src/texts.rs`, do README, de `docs/guia.md`, de
`docs/limites.md`, da especificação e de `src/agents/codex/CLAUDE.md`, e anote aqui a data e a versão do Codex.
