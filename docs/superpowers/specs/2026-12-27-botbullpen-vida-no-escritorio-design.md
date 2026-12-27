# Vida no escritório: desenho

Continua `2026-12-26-botbullpen-pixel-office-design.md`. O que vale lá vale aqui: a cena só mostra o que é verdade, a arte é
original e feita no código, e nada da cena muda um pedido, um agente ou uma permissão.

## Por quê
O usuário quer ver os agentes trabalhando e sentir que são vivos. Hoje a mesa grande do orquestrador fica vazia, ninguém usa
a área comum, as áreas se repetem em uma equipe grande, e o escritório é igual para qualquer projeto.

## O quê
1. **O chefe na mesa grande.** O orquestrador lê, espera, ouve, descansa e digita na poltrona dourada, atrás da mesa grande, de
   frente para quem olha. O computador é um portátil visto por trás, baixo, que nunca cobre o rosto. A mesa da parede dá lugar a
   um armário baixo. Os dois desenhos (duas mesas e uma mesa) são comparados na tela antes da escolha.
2. **Passeios.** Quem espera ou já terminou vai às vezes tomar um café, ao sofá, à mesa de reunião, ao jogo ou ao jardim, e volta.
   - Cada lugar é de uma pessoa por vez. O caminho é procurado no piso livre, pelas portas.
   - Quem muda de situação está na própria mesa no mesmo quadro, como já é hoje. Para isso quase nunca ser um salto, quem é o
     próximo da execução volta antes, andando, assim que o anterior começa.
   - O orquestrador só sai da sala durante uma execução, depois de entregar o plano. Parado, ele espera o pedido do usuário.
   - Quem pede permissão fica sempre na própria sala, em pé, com a mão levantada.
   - A pessoa recebe o clique onde é vista, e a dica diz o nome e a situação de verdade.
   - Com "menos movimento" ninguém passeia.
3. **Menos repetição.** Cada tipo de área tem dois arranjos, com móveis diferentes, e o segundo aparece na repetição. As cadeiras do
   Corporativo ganham as cores do estilo.
4. **Decoração pela tecnologia do projeto** (não pelo agente, que trabalha no projeto inteiro). Só pelos nomes dos arquivos da raiz
   e do primeiro nível de pastas. Uma área do projeto mostra servidores para o back-end, uma bancada de desenho para o front-end,
   e um objeto por linguagem: cafeteira italiana e saco de grãos (Java), piano (C#), cobra de pelúcia (Python), robô de sucata
   enferrujada (Rust), luminária de lava (JavaScript e TypeScript), tabuleiro de go (Go). Nenhum é logotipo nem mascote.
   - A janela diz em texto o que reconheceu. Nas configurações dá para escolher outra ou desligar, por projeto.
   - A leitura acontece uma vez, na thread da conferência da pasta. Não abre arquivo, não segue atalho, não entra em pasta de
     dependências, oculta ou com nome de segredo, e para em um limite de nomes.
5. **Objetos vivos.** Servidores que piscam, vapor do café, peixes, relógio com a hora certa, fliperama que se exibe quando ninguém
   joga. Cada um tem o próprio ritmo, e a janela só acorda quando algum muda.

## O que é fixo e o que é dinâmico
Fixos no código: ritmos, lugares e a lista de arquivos reconhecidos, porque são gosto e mecanismo. Dinâmico: a decoração do
projeto, porque o reconhecimento pode errar.

## Limites
Até 5 MB a mais de memória com 10 pessoas; até 5% de um núcleo em repouso e 15% em execução; nada acorda a janela minimizada.

## Fora
- Ler o conteúdo de um arquivo para saber mais (por exemplo, qual framework está no `package.json`).
- Entregar o plano na mesa de reunião: quem recebe já está trabalhando, e a cena o mostraria longe da mesa.
- Balões com o que cada um diz ou pensa: é de outra frente.
- Ventilador: girar pede muitos quadros por segundo em um escritório parado.
- Vários projetos e a rua.
