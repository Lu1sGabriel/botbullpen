# Módulo `demo_agents`

## O que é
Um projeto temporário e agentes que seguem um roteiro, para experimentar a janela à mão.

## O que faz
- `mod.rs`: `DemoProject`, um repositório Git novo na pasta temporária do sistema, apagado no fim, com as
  configurações e os agentes da demonstração.
- `abandoned_folders.rs`: apaga as pastas das demonstrações encerradas à força, que não puderam apagar as próprias. A demonstração o
  chama ao abrir, em outra thread.
- `conversation.rs`: como um agente fala, pede permissão e espera. O cancelamento interrompe qualquer espera.
- `script.rs`: o que cada papel diz e faz, com frases curtas, que cabem nos balões. Um pedido novo é reprovado, e a correção dele é aprovada.

## Por que existe
Para ver mensagens, pedidos, limite esgotado, reprovação e correção sem gastar a cota dos agentes de verdade.

## Regras
- Nenhum programa além do `git`, e nada de rede. O `git` da demonstração nunca lê nem muda a configuração, a
  lista de ignorados nem os atributos do usuário. O do núcleo, durante a execução, lê a lista de ignorados, como em
  qualquer projeto.
- Os agentes recusam qualquer pasta que não seja a da demonstração. Uma permissão só muda arquivos dentro dela.
- As configurações da demonstração nunca vão para o `settings.json` do usuário.
- `abandoned_folders.rs` só apaga o que é certo: pasta de verdade (nunca atalho), direto na temporária do sistema, com o nome exato que
  `DemoProject` dá, e cujo processo não existe mais. Mudou o nome? Mude o que o lê: o teste usa `folder_name`. Os testes o chamam só em
  uma pasta deles.
- A pasta não tem `main.rs`, ou o Cargo a tomaria por um exemplo. O teste `desktop/tests/run_bridge.rs` a inclui e
  roda o roteiro inteiro, sem esperas.
- O pedido de 1 MB não muda arquivo: um diff desse tamanho não iria para nenhum revisor.
