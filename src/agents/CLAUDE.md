# Módulo `agents`

## O que é
A camada que conversa com os agentes de IA (Claude Code e Antigravity/Gemini).

## O que faz
Hoje só define os tipos comuns (`types.rs`): quem é o agente, o modo (automático ou manual), o
acesso (só leitura ou pode editar), o pedido de permissão, os eventos, os limites de uso e os erros.
Cada protocolo terá um adaptador que traduz as próprias mensagens para esses eventos.

## Por que existe
Para que a orquestração e a tela não saibam qual agente está por trás: um agente novo entra como
mais um adaptador, sem refazer a sequência.

## Regras
- Nunca passar opção que pule todas as verificações de permissão.
- Permissão só é concedida por decisão explícita do usuário; erro, tempo esgotado, cancelamento ou
  canal fechado significam negar.
- Os erros levam variantes, não textos de tela (a tradução fica na interface).
