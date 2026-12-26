# Pasta `installer`

## O que é
O instalador do BotBullpen para Windows, feito com o Inno Setup.

## O que faz
- `build.ps1`: compila o programa, chama o exemplo `package_files` e compila o instalador. É o único comando. Sem o Inno Setup, para
  no começo e diz onde baixar.
- `botbullpen.iss`: o instalador: textos, cores, arquivos, atalhos e o que pergunta.

## Por que existe
Para entregar o programa a quem não tem o Rust. As alternativas estão no ADR 0004.

## Regras
- O `AppId` nunca muda: é por ele que o Windows sabe que a versão nova é o mesmo programa.
- A versão vem só do `desktop/Cargo.toml`.
- Com o programa aberto, o instalador e o desinstalador pedem para fechar. Nunca fecham: há agentes trabalhando.
- As configurações só são apagadas com um "Sim" de quem desinstala. A desinstalação silenciosa nunca apaga.
- Os dois arquivos têm BOM: sem ele, o PowerShell 5 lê errado os acentos.
- Para testar, compile com `/DTestSettingsFolder=<pasta>`: não cria atalho e não toca nas configurações de verdade. Instale em
  uma pasta temporária (`/DIR=`), e não abra o programa.
- O texto de costume do Inno Setup em português usa "pra" e "Aonde". `[Messages]` troca os que aparecem no nosso instalador. Página nova?
  Confira se o texto dela também precisa.
- Mudou uma página ou um aviso? Olhe no claro e no escuro.
