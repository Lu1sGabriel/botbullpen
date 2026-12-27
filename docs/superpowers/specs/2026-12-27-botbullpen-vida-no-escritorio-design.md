# Vida no escritório: desenho

Continua `2026-12-26-botbullpen-pixel-office-design.md`. O que vale lá vale aqui: a cena só mostra o que é verdade, a arte é
original e feita no código, e nada da cena muda um pedido, um agente ou uma permissão.

## Por quê
O usuário quer ver os agentes trabalhando e sentir que são vivos. Hoje a mesa grande do orquestrador fica vazia, todos estão no
escritório mesmo sem trabalho, a sala nova aparece do nada, e ninguém usa a área comum.

## O quê
1. **O chefe na mesa grande.** O orquestrador trabalha, lê, espera, ouve e descansa na poltrona dourada, atrás da mesa grande, de
   frente para quem olha. O computador é um portátil visto por trás, baixo, que nunca cobre o rosto. A mesa da parede dá lugar a
   um armário baixo. Os dois desenhos foram comparados na tela: com duas mesas, quem trabalha fica de costas e a mesa grande
   continua vazia; com uma, o rosto e as mãos aparecem e a poltrona dourada é usada. Ficou uma.
2. **Uma sala livre de cada lado.** Além de uma sala por papel, há sempre uma livre em cada lado, com móveis, tela apagada, luz baixa
   e o botão "+ Mais um" no lugar da placa. Quando alguém a ocupa, outra é montada ao lado; quando um papel sai, a sobra é
   desmontada. Não há máximo: um dia o próprio orquestrador pode decidir quantos trabalham.
3. **Chegar e ir embora.** O orquestrador está sempre lá. Os outros entram pela porta quando o trabalho deles começa, vão até a própria
   sala e se sentam. Vários ao mesmo tempo entram um atrás do outro, no mesmo passo e com distância, e saem do mesmo jeito.
   - Ficam enquanto esperam algo: uma permissão, outro agente, a revisão, a renovação do limite ou uma correção. Por isso o
     implementador fica até o fim da revisão. O revisor também, porque o programa só conhece os vereditos no fim da execução.
   - Depois do fim, e de o usuário ter podido ver a entrega, despedem-se e saem. Em um trabalho reprovado ficam os
     implementadores e quem reprovou, até a correção ou outro pedido. Se a correção falha ou é parada, todos ficam.
   - Com a janela minimizada, o tempo da despedida não conta.
   - Uma parada que acaba (tela cheia sobre a janela, ou "Parar as animações" com outro programa na frente) não faz ninguém ir
     embora: quem estava saindo volta para o lugar, e a despedida recomeça depois. Com "Menos movimento", a equipe some sem despedida.
4. **A verdade vem antes do passo.** A placa, o painel e o resultado nunca esperam uma caminhada. Quem pede permissão, falha, para ou fica
   sem uso aparece na própria sala no mesmo quadro. Só quem começa a trabalhar vem andando, e apressado se já estava lá dentro.
5. **Quem está fora ainda responde.** A placa e a sala de um ausente abrem o painel, com o mouse e com o teclado.
6. **Passeios.** Quem espera vai às vezes tomar um café, sentar-se no sofá, em um pufe ou à mesa de reunião, olhar o quadro ou a
   árvore, ou jogar, e volta. Cada pessoa decide por si, então duas podem se encontrar. Cada lugar é de uma pessoa por vez, o
   caminho é procurado no piso livre, e a pessoa recebe o clique onde é vista. Quem é chamado volta na hora. O orquestrador só
   passeia durante uma execução, depois de entregar o plano: parado, ele espera o pedido do usuário.
7. **Tecnologias do projeto.** Espera a decoração, na branch `frente/tecnologias`. Só o reconhecimento, pelos nomes dos arquivos da raiz e do primeiro nível de pastas. Não abre arquivo, não
   segue atalho, não entra em pasta de dependências, oculta ou com nome de segredo, e para em um limite de nomes.

Com "menos movimento" ninguém anda nem passeia: cada um só está ou não está na própria sala.

## O que é fixo e o que é dinâmico
Tudo aqui é fixo no código (ritmos, lugares, tempo da despedida), porque é gosto e mecanismo. O número de salas segue a equipe.

## Limites
Até 5 MB a mais de memória com 10 pessoas; até 5% de um núcleo em repouso e 15% em execução; nada acorda a janela minimizada.
Cada sala a mais custa pouco: medido também com 20 pessoas.

## Fora, por enquanto
- A decoração por linguagem e por front-end e back-end, os objetos animados e os arranjos novos da área comum: a resolução da arte pode
  subir, e o que for desenhado agora seria desenhado duas vezes.
- Entregar o plano na mesa de reunião: quem recebe já está trabalhando, e a cena o mostraria longe da mesa.
- Balões com o que cada um diz ou pensa: é de outra frente.
- A rua e vários projetos.
