# Módulo `presentation`

## O que é
O que todas as telas têm em comum: os textos em pt-BR do que o núcleo conta e a limpeza do texto que vem de
fora do programa.

## O que faz
- `pt_br.rs`: traduz cada variante do núcleo (erros, avisos, motivos, o que ninguém revisou) para uma
  `Message`, e dá o nome de cada papel e agente.
- `visible_text.rs`: mostra como código (`\u{202e}`) o que não se vê ou engana. `strict_text` serve para o que
  o usuário aprova ou executa, uma linha por vez; `readable_text`, para mensagens, plano, revisões e diff, em
  qualquer idioma. `readable_details` só quebra em linhas o JSON de um pedido de permissão, sem limpar.

## Por que existe
O núcleo devolve variantes, nunca textos. O exemplo de console e a janela precisam das mesmas traduções e da
mesma limpeza, e duas cópias ficariam diferentes com o tempo.

## Regras
- Depende do resto do núcleo, e nada do núcleo depende dele. Não conhece nenhuma tela: marcas de linha, cores,
  perguntas e textos de uma tela só ficam nela.
- Em `Message`, `text` só tem palavras do programa. Tudo o que vem de fora (agente, nome de arquivo, Git) vai
  em `quote`, que fica por último e não está limpo: a tela o separa do texto do programa e o passa por
  `strict_text` ou `readable_text`. Assim, o texto de um agente nunca se passa pelo do programa.
- Nenhum `match` de tradução tem `_`: quem cria uma variante é obrigado a escrever o texto dela. Variante com
  texto de fora também entra no teste `words_from_outside_are_only_in_the_quote`.
- Em `readable_text`, `\r\n` vira só uma quebra de linha, e um `\r` sozinho aparece como código, porque poderia
  escrever por cima da linha. Também viram código, embora não estejam na lista do Unicode citada abaixo:
  U+2028 e U+2029 (separadores de linha e de parágrafo), U+2800 (braille sem pontos) e U+FFF9 a U+FFFB (marcas de
  anotação). Nenhum deles aparece na tela.
- As duas funções leem o texto inteiro: a tela chama uma vez por texto e guarda o resultado, nunca a cada quadro.
- A lista de caracteres invisíveis vem dos arquivos oficiais do Unicode, na versão citada no código. Ao trocar
  de versão, copie as faixas do arquivo e o total que ele informa, que um teste confere.

## Limites conhecidos
- Nas duas funções, um código digitado no texto (as letras `\u{202e}`) fica igual ao código que o programa põe no
  lugar do caractere real. A tela precisa dizer, em uma linha dela, que alguns caracteres aparecem como código.
- Em `readable_text`:
  - U+200D, que junta emojis, vira código, e um emoji composto (uma família, por exemplo) aparece em pedaços. É
    feio, mas não engana ninguém.
  - O seletor de emoji (U+FE0F) depois de uma letra que não é ASCII, como `ã`, fica no texto e não se vê.
  - U+00A0 e U+3000 parecem espaços comuns.
