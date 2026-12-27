# Pasta `installer`

## O que é
O instalador do BotBullpen para Windows, feito com o Inno Setup.

## O que faz
- `build.ps1`: compila o programa, chama o exemplo `package_files` e compila o instalador. É o único comando. Sem o Inno Setup, para
  no começo e diz onde baixar.
- `check-imports.ps1`: para tudo se o programa pede uma biblioteca que um Windows limpo não tem. Serve para qualquer `.exe` nosso:
  `installer\check-imports.ps1 <programa>`.
- `check-personal-paths.ps1`: para tudo se o programa ainda tem a pasta de quem o compilou, que leva o nome da pessoa. Também serve
  para qualquer `.exe` nosso.
- `botbullpen.iss`: o instalador: textos, cores, arquivos, atalhos e o que pergunta.

## Por que existe
Para entregar o programa a quem não tem o Rust. As alternativas estão no ADR 0004.

## Regras
- O `AppId` nunca muda: é por ele que o Windows sabe que a versão nova é o mesmo programa.
- A versão vem só do `desktop/Cargo.toml`.
- Com o programa aberto, o instalador e o desinstalador pedem para fechar. Nunca fecham: há agentes trabalhando.
- As configurações só são apagadas com um "Sim" de quem desinstala. A desinstalação silenciosa nunca apaga.
- O programa leva dentro dele o que a Microsoft chama de Visual C++ Runtime (`.cargo/config.toml`, ADR 0004). `RUSTFLAGS` anula isso,
  e por isso `build.ps1` não roda com ela.
- Um programa que vai para outra pessoa é compilado com `--release`: só nesse perfil o `trim-paths` do `Cargo.toml` tira a pasta de
  quem compilou (ADR 0004). Antes de entregar um `.exe` sem o instalador, rode as duas conferências nele.
- Biblioteca nova na lista de `check-imports.ps1` só com uma fonte que diga que o Windows 10 já a traz. Estar neste computador não prova nada.
- Os três `.ps1` e o `botbullpen.iss` têm BOM: sem ele, o PowerShell 5 lê errado os acentos.
- Para testar, compile com `/DTestSettingsFolder=<pasta>`: não cria atalho e não toca nas configurações de verdade. Instale em
  uma pasta temporária (`/DIR=`), e não abra o programa.
- O texto de costume do Inno Setup em português usa "pra" e "Aonde". `[Messages]` troca os que aparecem no nosso instalador. Página nova?
  Confira se o texto dela também precisa.
- Mudou uma página ou um aviso? Olhe no claro e no escuro.
