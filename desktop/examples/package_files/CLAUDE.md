# Exemplo `package_files`

## O que é
Faz os arquivos que vão em volta do programa quando ele é entregue a alguém.

## O que faz
- `-- --icon` desenha de novo `desktop/icon/botbullpen.ico`, que fica no repositório porque o programa não compila sem ele.
- `-- <pasta>` grava as imagens do instalador em `imagens/` e os avisos de licença em `licencas/`. Quem chama é
  `installer/build.ps1`.
- `icon_file.rs`: o formato `.ico`. `installer_pictures.rs`: as imagens, uma para cada escala da tela. `license_notices.rs`: os
  textos de licença de cada pacote e das fontes, as do egui e as de `desktop/fonts/`.

## Por que existe
Para o instalador mostrar sempre a arte de hoje e as bibliotecas de hoje, sem ninguém copiar nada à mão.

## Regras
- Nada daqui entra no programa. As imagens vão para uma pasta que o git ignora.
- Cada imagem tem o tamanho exato que o Inno Setup pede, ampliada só por número inteiro.
- Um pacote sem o texto da licença aparece pelo nome no arquivo, nunca some. Uma pasta de `desktop/fonts/` sem o `OFL.txt` para
  tudo, com erro.
- Sem internet: o `cargo metadata` roda com `--offline`.
