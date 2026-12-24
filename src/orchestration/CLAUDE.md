# Módulo `orchestration`

## O que é
A sequência fixa do programa (orquestrar, implementar, revisar) e o que o usuário configura nela.

## O que faz
- `settings.rs`: agente, modelo e instruções de cada papel, e o modo automático ou manual. O padrão é
  Claude orquestra e implementa e Gemini revisa. As instruções padrão vão para os agentes em pt-BR.
- `verdict.rs`: lê o veredito na última linha não vazia da revisão (`APROVADO` ou `REPROVADO`,
  ignorando espaços e `*`) e junta os vereditos de todos os revisores: uma reprovação reprova, e
  aprovar exige todos.
- `secret_files.rs`: a lista de arquivos de segredo e os pathspecs do git que os tiram de um comando
  como `git diff`.

## Por que existe
Quem garante a ordem dos papéis é o programa, não a memória de um agente.

## Regras
- Orquestrador e revisores são sempre só leitura; o modo vale só para os implementadores.
- Precisa de pelo menos um implementador e um revisor.
- Sem veredito do revisor, a revisão não aconteceu: nunca conta como aprovada.
