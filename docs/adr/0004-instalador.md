# ADR 0004: ícone e instalador

Data: 26/12/2026. Situação: **o Inno Setup foi pedido no plano e instalado com a aprovação do usuário em 26/12/2026.**
O instalador não põe nada no programa. O ícone da janela usa o `winit`, que o Bevy já trazia (ADR 0003).

## O que se queria
Entregar o programa a um amigo que não tem Rust: um arquivo só, em português, sem pedir senha de administrador, com atalho,
com o visual do programa, que atualiza por cima e sai limpo.

## Caminhos comparados
Lido nas páginas oficiais em 26/12/2026.

| | Inno Setup | NSIS | WiX (MSI) | Instalador próprio |
|---|---|---|---|---|
| Versão olhada | 6.7.3 (instalada) | 3.13, de 27/09/2026 | 7 | não se aplica |
| Licença | Própria, livre para qualquer uso, também comercial | zlib/libpng; o módulo LZMA é CPL 1.0 | MS-RL no código; os programas prontos têm a taxa ao lado | nossa |
| Custo | Nenhum obrigatório. O site **pede** uma licença a quem usa com fins comerciais e fatura mais de US$ 5.000 por ano | Nenhum | Taxa de manutenção para quem gera receita com ele e fatura a partir de US$ 10.000 por ano: de US$ 120 a US$ 720 por ano | tempo nosso, sempre |
| Por usuário, sem administrador | Uma linha | Uma linha | Não conferido | À mão |
| Claro, escuro e cores próprias | Vem junto (6.6 e 6.7) | Não achei na documentação | Não conferido | À mão |
| Imagem para cada escala da tela | Vem junto | Não achei na documentação | Não conferido | À mão |
| Desinstalar e entrada em "Aplicativos instalados" | Vem junto | À mão, no script | Não conferido | À mão, e é onde se erra |

**Escolhido: Inno Setup.** É o que resolve tudo o que se queria com menos texto nosso para manter. O NSIS serve e é livre, mas o
que falta nele viraria código. O WiX tem uma taxa quando dá receita, e o MSI resolve problemas de empresas com muitos computadores, que não temos. Um instalador próprio seria um
segundo programa para manter, com atalhos, registro e desinstalação feitos à mão, e isso exigiria `unsafe` ou mais bibliotecas.

O que ele custa:
- Uma ferramenta a mais **só para quem gera o instalador**. Quem compila ou usa o programa não precisa dela.
- O `.iss` pede 6.7 ou mais novo, por causa das cores (`WizardBackColor`). A versão 7 existe e é a recomendada pelo site hoje;
  aqui só a 6.7.3 foi testada.
- Se o BotBullpen passar a dar dinheiro acima do limite do site, compre a licença pedida.

## Decisões do instalador
| Decisão | Por quê |
|---|---|
| Por usuário (`PrivilegesRequired=lowest`), em `%LOCALAPPDATA%\Programs\BotBullpen` | Não pede senha de administrador |
| Com o programa aberto, pede para fechar. Nunca fecha sozinho (`CloseApplications=no`) | Fechar mataria o trabalho dos agentes. Na instalação silenciosa ele desiste |
| Sabe que está aberto porque o Windows não deixa escrever no arquivo de um programa em uso | O jeito comum (`AppMutex`) pede que o programa crie um mutex: `unsafe` nosso ou biblioteca nova |
| Desinstalar pergunta pelas configurações, com "Não" já escolhido. A silenciosa nunca apaga | Elas não têm cópia |
| As imagens são desenhadas na hora pelo exemplo `package_files`, e não ficam no repositório | Mostram sempre a arte de hoje. Só o ícone fica, porque o programa não compila sem ele |
| Só instala no Windows 10 ou mais novo (`MinVersion=10.0`) | É o mais antigo que o Rust 1.101 aceita. Sem essa linha, o Inno Setup aceitaria o Windows 7, e o programa não abriria |
| Sem assinatura digital | Um certificado custa dinheiro (na Microsoft, a partir de US$ 9,99 por mês). Sem ela o SmartScreen avisa: `docs/guia.md` diz o que a pessoa vê |

## Abrir em um Windows limpo
Do jeito de costume, o Rust faz um `.exe` que pede a `VCRUNTIME140.dll`, do Visual C++ da Microsoft. O Windows não a traz: em um
computador sem ela, o programa nem abriria.

**Escolhido:** levar essa parte dentro do programa, com a opção oficial `target-feature=+crt-static`, em `.cargo/config.toml`. Vale
para todos os programas do projeto, inclusive os exemplos.

| Alternativa | Por que não |
|---|---|
| O instalador traz e instala o Visual C++ | Pede senha de administrador, e não resolve o `.exe` que vai sem instalador |
| Pôr a `VCRUNTIME140.dll` ao lado do `.exe` | Um arquivo a mais para achar, entregar e atualizar, e também não resolve o `.exe` sozinho |

O que custa:
- **A Microsoft recomenda não fazer assim**, porque uma correção nessa parte só chega com uma versão nova do programa. Aceitamos: abrir
  em qualquer computador vale mais aqui, e o instalador novo passa por cima do antigo.
- O `.exe` foi de 48.719.360 para 48.978.944 bytes (0,5 %). O de antes também não tinha o ícone da janela e o registro de falhas.
- O Cargo ignora a opção se existir a variável `RUSTFLAGS` ou `CARGO_ENCODED_RUSTFLAGS`. Por isso `build.ps1` não roda com elas.

`installer/check-imports.ps1` lê no `.exe` pronto as bibliotecas que ele pede, e o instalador não é feito se houver uma fora da
lista das que o Windows 10 traz. A lista diz o que pode, e não o que não pode: assim, uma biblioteca desconhecida também para tudo.
Ele não vê as que o programa procura sozinho depois de aberto, como as da placa de vídeo.

Fontes: [Microsoft, as três formas](https://learn.microsoft.com/cpp/windows/deployment-in-visual-cpp),
[Rust, linkage](https://doc.rust-lang.org/1.101.0/reference/linkage.html),
[Cargo, configuração](https://doc.rust-lang.org/1.101.0/cargo/reference/config.html) e
[Rust, Windows aceitos](https://doc.rust-lang.org/1.101.0/rustc/platform-support/windows-msvc.html).

## O nome de quem compila
O compilador guarda no programa o caminho de cada arquivo de código, para as mensagens de falha. Sem cuidado, `C:\Users\<nome>` ia mais
de 1.200 vezes no `.exe`, para todo mundo, e podia chegar ao registro de falhas de quem usa.

**Escolhido:** `trim-paths = "object"` no `[profile.release]` do `Cargo.toml`, estável desde o Rust 1.101, que é o do projeto. Uma
linha, igual em qualquer computador. A mensagem continua com o arquivo e a linha: `desktop\src\main.rs`,
`/cargo/registry/<código>/<pacote>/src/...`, `/rustc/<versão>/library/...`.

| Alternativa | Por que não |
|---|---|
| `--remap-path-prefix` no script | Os caminhos mudam em cada computador, e o jeito comum de passá-lo (`RUSTFLAGS`) anula o `crt-static` |
| `-Zlocation-detail=none` | Só na versão instável do Rust, e a mensagem perderia o arquivo e a linha |

Só vale no perfil `release`: o de desenvolvimento continua com os caminhos completos, para o depurador. Por isso o
`codex_diagnosis.exe`, que vai para outra pessoa sem instalador, também é compilado com `--release`.

`installer/check-personal-paths.ps1` procura a pasta do usuário no `.exe` pronto, em UTF-8 e em UTF-16, e o instalador não é feito se
ela estiver lá. Ele existe porque o `trim-paths` só conhece os caminhos que o compilador escreve: uma biblioteca ou um `build.rs` pode
gravar um por outro caminho.

Fontes: [Cargo, `trim-paths`](https://doc.rust-lang.org/1.101.0/cargo/reference/profiles.html#trim-paths) e
[rustc, `--remap-path-prefix`](https://doc.rust-lang.org/1.101.0/rustc/remap-source-paths.html).

## Ícone do programa
O `build.rs` do pacote `desktop/` escreve um arquivo de recursos do Windows (`.res`) com o ícone, o nome e a versão, e o entrega
ao ligador do Visual Studio, que já o entende. São cerca de 280 linhas nossas, só com a biblioteca padrão.

| Alternativa | Por que não |
|---|---|
| Biblioteca (`winresource`, `embed-resource`) | Dependência nova para pouco trabalho |
| `rc.exe`, do SDK do Windows | Nem todo computador tem, e achá-lo daria mais código do que escrever o arquivo |

Fora do Windows, ou com outro ligador, o `build.rs` não faz nada e o programa compila sem ícone.

O Windows usa esse ícone no arquivo e nos atalhos. O da janela aberta é entregue pelo programa, com o `winit` (ADR 0003), em
dois tamanhos que seguem a escala da tela. Visto na janela da demonstração, com a tela em 100 %:

| Lugar | O que aparece |
|---|---|
| Barra de título | O desenho de 16 pixels, exato |
| Barra de tarefas | O desenho de 24 pixels, exato. Só com o da barra de título, o Windows o ampliaria, borrado |
| Alt+Tab | O mesmo de 24, reduzido para 16 pelo Windows: um pouco menos nítido |

A barra de tarefas e o Alt+Tab usam o mesmo ícone da janela, em tamanhos diferentes. Só um pode ser exato, e a barra de tarefas
está sempre à vista. Entregar o ícone que está dentro do `.exe`, que tem todos os tamanhos, deu o mesmo resultado.

## Avisos de licença
O ADR 0003 dizia que faltava este arquivo. O exemplo `package_files` lê `cargo metadata` e junta os textos que cada pacote
traz, mais os das fontes do `epaint_default_fonts` e os das duas de `desktop/fonts/`. O da biblioteca padrão do Rust é o que vem com o compilador.

- São 330 pacotes. **20 não trazem o texto da licença**, e o arquivo diz quais são, com a licença
  declarada e o endereço. O texto da Apache-2.0, que dezesseis deles aceitam, está em outros pacotes. Os outros são dois MIT-0 e um BSL-1.0, que não
  pedem aviso no programa compilado, e o `mutants` (MIT), que é uma macro.
- As macros, que só existem durante a compilação, também estão na lista. Sobrar é melhor que faltar.
- O programa abre a pasta deles em Configurações, "Abrir a pasta das licenças".

Fontes: <https://jrsoftware.org/files/is/license.txt>, <https://jrsoftware.org/isorder.php>, <https://nsis.sourceforge.io/License>,
<https://nsis.sourceforge.io/Download>, <https://docs.firegiant.com/wix/osmf/faq/>,
<https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation>.
