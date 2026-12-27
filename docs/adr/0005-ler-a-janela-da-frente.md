# ADR 0005: `windows`, para saber se algo em tela cheia cobre a janela

Data: 27/12/2026. Situação: **aprovado pelo usuário** em 27/12/2026, em duas vezes: primeiro a biblioteca e o `unsafe`, só para
ler a posição das janelas; depois, também o tamanho do monitor, só para ler e no mesmo arquivo.

## O que se queria
O escritório continua se mexendo quando a janela perde o foco: o usuário o deixa no segundo monitor. Ele só para quando
ninguém o vê, e um caso disso é um jogo ou um filme em tela cheia no mesmo monitor. O Bevy e o winit não contam nada sobre as
janelas dos outros programas.

## O que foi escolhido
`windows` 0.62.2, com `default-features = false` e duas features, `Win32_UI_WindowsAndMessaging` e `Win32_Graphics_Gdi`.

- **Onde:** só em `desktop/src/screen/window_in_front.rs`, com cinco funções que só leem: `GetForegroundWindow`, `GetWindowInfo`,
  `GetWindowThreadProcessId`, `GetShellWindow` e `GetMonitorInfoW`. Os testes do arquivo usam mais duas, também só para ler.
- **Custo:** nenhum pacote a mais. O `Cargo.lock` ganhou uma linha: o nome dela na lista do nosso pacote.
- **Por que a 0.62.2, e não a 0.101.0, que também está no `Cargo.lock`:** a 0.62.2 é a do `wgpu`, que já compila essas
  mesmas features. Na 0.101.0, a do `process-wrap`, elas seriam código a mais para compilar.
- **`unsafe`:** o pacote `desktop/` troca `forbid` por `deny`, porque `forbid` não aceita exceção. A única exceção é aquele módulo,
  e um teste confere que não há outra. O núcleo continua com `forbid`. O Cargo não deixa um pacote mudar um lint do workspace:
  por isso a lista está copiada em `desktop/Cargo.toml`.

| | `windows` 0.62.2 |
|---|---|
| Licença | MIT ou Apache-2.0, já aceitas no `deny.toml` |
| Quem mantém | Microsoft (`windows-rs`) |
| Lançamento | 06/10/2025. Há versões mais novas |
| Último push no GitHub | 27/12/2026 |
| Issues e PRs abertos | 38 |
| MSRV | 1.82 |
| `build.rs` | não tem |
| Pacote no crates.io | 8,9 MiB, que o `wgpu` já baixa |

## O lugar do monitor
O winit diz em qual monitor a janela está (`current_monitor`), sem `unsafe` nosso e sem poder cair. O **tamanho** não pode vir dele:
no winit 0.30.13, `MonitorHandle::size()` faz `unwrap` da resposta do Windows. Se alguém tira o monitor da tomada entre as duas
perguntas, o identificador deixa de valer e o programa cai. O erro é conhecido e segue aberto
([winit 3102](https://github.com/rust-windowing/winit/issues/3102)), sem versão estável com a correção. Nós perguntamos até uma vez
por segundo, então a chance não é desprezível.

Por isso o identificador do winit (`hmonitor()`, que só devolve o que já tem guardado) vai para `GetMonitorInfoW`. Se o Windows não
responde, a resposta é `None`: nada está coberto e as animações seguem. Vale `rcMonitor`, o monitor inteiro, e não `rcWork`, que
deixa a barra de tarefas de fora. As coordenadas são pixels de verdade, como as da janela, porque o winit diz ao Windows que o
programa conhece a escala de cada monitor.

O Bevy e o próprio winit ainda chamam `size()`, mas em momentos raros, como quando aparece um monitor novo ou quando a janela
entra em tela cheia. Isso só se resolve em uma versão nova deles.

## O que é "coberto"
A janela da frente é de outro programa, está visível e ocupa o monitor inteiro, e não só a área acima da barra de tarefas. Não
contam: uma janela maximizada com título, a área de trabalho e as outras janelas do Explorer, uma janela que pode ser
transparente (`WS_EX_LAYERED`, como o painel da placa de vídeo) e as do próprio programa. Na dúvida, o escritório se mexe.

## Alternativas deixadas de fora
| | Por que não |
|---|---|
| `SHQueryUserNotificationState` | Diz que há uma tela cheia, mas não em qual monitor. Com um jogo no outro monitor, o escritório pararia na frente do usuário |
| Esperar um aviso do Windows | Não existe: a documentação diz que nada é enviado quando uma tela cheia começa ou termina |
| Olhar todas as janelas, e não só a da frente | Acharia também um filme que ficou em um monitor enquanto o usuário trabalha no outro. Pede uma função do Windows que chama uma nossa (`EnumWindows`), com mais `unsafe`. É o próximo passo, se esse caso incomodar |
| Parar sempre que a janela perde o foco | É o contrário do pedido. Virou uma opção, desligada no começo |

Fontes, lidas em 27/12/2026: [SHQueryUserNotificationState](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shqueryusernotificationstate),
[os estados dela](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state),
[GetForegroundWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getforegroundwindow),
[GetWindowInfo](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowinfo),
[GetMonitorInfoW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getmonitorinfow),
[MONITORINFO](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-monitorinfo),
[quando um HMONITOR deixa de valer](https://learn.microsoft.com/en-us/windows/win32/gdi/hmonitor-and-the-device-context),
[coordenadas e escala](https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows),
[estilos](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-styles) e
[janelas transparentes](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#layered-windows).
