# deskgrip

Servidor MCP que deixa qualquer IA ver e operar o computador inteiro, no macOS, no Windows e no Linux: vê a tela, clica, digita, arrasta, lê a árvore de acessibilidade, mexe em janelas e aplicativos. Um executável em Rust, para qualquer cliente MCP. [English](README.en.md)

> **Quem liga um agente ao deskgrip entrega o computador a ele.** O padrão é acesso total: não há lista de aplicativos proibidos nem pedido de confirmação. O agente pode apagar arquivo, mandar mensagem e comprar. O texto que ele lê na tela pode tentar enganá-lo: o deskgrip avisa o modelo de que aquilo é dado, e não ordem, mas aviso não é barreira. Use numa conta ou máquina em que você aceite esse risco, ou abra com `--read-only`.

O que ele faz de próprio:

- **a ação devolve a tela nova** na mesma resposta, sem pedir outra captura;
- **coordenada é pixel da última imagem**: o modelo clica no que viu, e um pixel de imagem velha é recusado;
- **lote**: até 50 ações numa chamada, com uma imagem só no fim;
- **cursor magenta** na tela e na imagem, para a pessoa e o modelo verem onde o agente está;
- **tecla de emergência**, que para tudo, e **registro local** do que foi feito.

## Estado

Versão 0.1.0, sem executável publicado: por enquanto se compila. O que já rodou de verdade em cada sistema está em [O que está provado](#o-que-está-provado), e o que falta também.

## Experimentar sem dar permissão

Pede Rust (o `rustup` baixa a versão certa sozinho). No Linux, instale antes a `libxkbcommon-dev`.

```sh
git clone https://github.com/edsuuu/deskgrip
cd deskgrip
cargo build --release --locked --bins --examples
DESKGRIP_PLATFORM=fake cargo run --release --locked --example run -- examples/tarefa.json saida
```

No PowerShell, defina a variável antes, com `$env:DESKGRIP_PLATFORM = "fake"`.

`DESKGRIP_PLATFORM=fake` troca o computador por um desktop simulado: nada é movido, digitado nem capturado. O exemplo é um cliente MCP pequeno. Ele lista as ferramentas, faz as chamadas de [`examples/tarefa.json`](examples/tarefa.json) e deixa em `saida/` as imagens que o modelo receberia e a `sessao.json`, com cada chamada, a resposta e o tempo. Rode de novo sem a variável só com a janela de teste aberta (`cargo run --release -p fixture`): aí ele move o ponteiro de verdade.

## Registrar no cliente MCP

O executável fica em `target/release/deskgrip` (`deskgrip.exe` no Windows). Copie-o para uma pasta sua e use o caminho completo.

Claude Code:

```sh
claude mcp add --scope user deskgrip -- /caminho/deskgrip
```

Claude Desktop, Cursor e outros que leem `mcpServers`:

```json
{
  "mcpServers": {
    "deskgrip": {
      "command": "/caminho/deskgrip",
      "args": []
    }
  }
}
```

**Para registrar o simulado, a variável vai na configuração do cliente**, com `-e DESKGRIP_PLATFORM=fake` depois do nome no Claude Code ou `"env": {"DESKGRIP_PLATFORM": "fake"}` no bloco acima. Vários clientes não repassam o ambiente do terminal ao servidor: definida só no terminal, a variável se perde e o deskgrip abre o computador de verdade. A ferramenta `status` mostra `Desktop simulado` quando é ele.

No Linux, um cliente que não repassa o ambiente também esconde a tela do servidor, e as ferramentas respondem `unsupported: esta sessão não tem tela`. Ponha na mesma configuração `DISPLAY` e `DBUS_SESSION_BUS_ADDRESS`, com os valores que `echo` mostra no terminal; no Wayland, também `WAYLAND_DISPLAY` e `XDG_RUNTIME_DIR`.

## Permissões

`deskgrip doctor` mostra o que falta e onde liberar, e sai com 0 quando ver e agir estão liberados. Dentro do cliente, a ferramenta `status` diz o mesmo.

| Sistema | O que liberar |
|---|---|
| macOS | Em Ajustes do Sistema > Privacidade e Segurança: **Controle do Dispositivo e Acesso a Dados** (até o macOS 26, **Acessibilidade**) e **Gravação do Áudio do Sistema e da Tela**. A permissão vai para o programa que abre o deskgrip, o terminal ou o cliente MCP: ao trocar de programa, libere de novo. Reabra o programa depois |
| Windows | Nada. Janela aberta como administrador e o UAC recusam a entrada, e o deskgrip responde `blocked_by_system` ou `locked` |
| Linux, X11 | Nada, com o barramento de acessibilidade (AT-SPI) ligado na sessão |
| Linux, Wayland | Escrita em `/dev/uinput`, por regra do udev ou pelo grupo `input`, e o `xdg-desktop-portal` do seu compositor para a captura |

O deskgrip nunca contorna trava do sistema: tela bloqueada, pedido de senha e janela com mais privilégio voltam como erro, com o motivo.

## As 15 ferramentas

| Ferramenta | O que faz |
|---|---|
| `status` | Sessão, permissões, parada, monitores, vista atual e o que cada ferramenta pode aqui |
| `screen` | Imagem de um monitor, de uma janela ou de uma região da última imagem |
| `tree` | Árvore de acessibilidade em texto: papel, nome, valor, estado e retângulo |
| `wait` | Espera a tela mudar ou parar, um texto ou elemento aparecer ou sumir, ou um tempo |
| `click` | Clique num pixel ou num elemento pelo nome, com botão, contagem e modificadoras |
| `move` | Leva o ponteiro |
| `drag` | Arrasta de um lugar a outro |
| `scroll` | Rola em linhas |
| `type` | Digita no campo em foco ou em `target`. Quebra de linha vira Enter |
| `key` | Tecla ou atalho, como `enter`, `ctrl+shift+t` e `cmd+a`, com repetição |
| `element` | Age num elemento pela acessibilidade, sem mexer o ponteiro |
| `windows` | Lista, foca, move, redimensiona, minimiza, maximiza, restaura e fecha janelas |
| `apps` | Lista, abre e encerra aplicativos |
| `clipboard` | Lê e escreve texto na área de transferência |
| `batch` | Até 50 ações em ordem, com uma imagem só no fim |

No lugar de `x` e `y`, `target` recebe um seletor, como `button[name='Salvar']` ou `text_field[name^='Busca']`. Quem age devolve a imagem nova, menos com `"screen": false`. Os argumentos de cada uma vêm no `tools/list`.

## Parar e saber o que foi feito

- **`Ctrl+Alt+Shift+Esc`** para tudo; a tecla se troca com `--stop-key`. **`deskgrip stop`** no terminal faz o mesmo, em todos os servidores abertos.
- A tecla só para. Quem retoma é a pessoa, com **`deskgrip resume`**. Não há ferramenta que retome, **mas um agente que também tem terminal consegue rodar esse comando**: a parada é um freio seu, não uma cerca contra ele.
- Cada chamada vira uma linha em `actions.jsonl`: hora, ferramenta, argumentos, resultado e duração. Texto digitado, valor posto em campo e área de transferência entram só como quantidade de caracteres, e o que foi lido da tela não entra. O resto dos argumentos fica escrito: seletor, título de janela, texto procurado por `wait` e argumentos de programa aberto por `apps`.
- O arquivo fica em `~/Library/Application Support/deskgrip` no macOS, `%LOCALAPPDATA%\deskgrip` no Windows e `~/.local/state/deskgrip` no Linux.

Opções de `deskgrip serve`, que vão em `args`:

| Opção | Para quê |
|---|---|
| `--read-only` | Só ver. O que age some da lista e é recusado |
| `--no-overlay` | Sem o cursor na tela e sem a tecla de emergência |
| `--stop-key COMBO` | Outra tecla de emergência |
| `--max-edge N` | Maior lado da imagem, em pixels (1568) |
| `--settle-ms N` | Espera entre a ação e a imagem (300) |
| `--cursor-ms N` | Tempo do cursor até o alvo (120) |
| `--log-text` | Grava também os textos no registro |

## Por HTTP

```sh
deskgrip serve --http 127.0.0.1:4320
deskgrip key
```

O endereço é `http://127.0.0.1:4320/mcp`, com o cabeçalho `Authorization: Bearer CHAVE`, a de `deskgrip key`. Só atende neste computador. Vários clientes dividem a tela, então toda chamada com pixel precisa dizer em `view` de qual imagem ele saiu.

```sh
claude mcp add --transport http deskgrip http://127.0.0.1:4320/mcp --header "Authorization: Bearer $(deskgrip key)"
```

## Plataformas

| | macOS | Windows | Linux X11 | Linux Wayland |
|---|---|---|---|---|
| Captura | ScreenCaptureKit | GDI | `GetImage` | Portal: tela inteira, um monitor, pode perguntar antes |
| Árvore e elemento | AX | UI Automation | AT-SPI2 | AT-SPI2; retângulo na tela só no Sway, e não em todo programa |
| Mouse e teclado | CGEvent | SendInput | XTest | `uinput` |
| Caractere fora do layout | Escreve | Escreve | Escreve, com uma tecla emprestada e devolvida | Não escreve: `unsupported`. Use `element` com `set_value` |
| Janelas | Sim | Sim | Sim | Só no Sway |
| Área de transferência | Sim | Sim | Sim | Onde o compositor tem `data-control` |
| Cursor na tela | Sim | Sim | Sim; sem compositor, um quadrado | Não: só na imagem |
| Tecla de emergência | Sim | Sim | Sim | Não: ponha `deskgrip stop` num atalho do compositor |
| Pedido de senha na frente | Detectado | O UAC conta como tela bloqueada | Detectado se o agente do polkit tem janela própria; o do GNOME Shell, não | Não detectado |

### O que está provado

A tabela de cima diz o que o código faz. Esta diz o que rodou de verdade, contra a [janela de teste](fixture/src/main.rs), nas máquinas do GitHub Actions. "Provada" quer dizer que a suíte passou inteira na execução ligada; o resto é "não testado".

| O quê | macOS 26 | Windows, a 100% | Ubuntu 24.04, X11 | Wayland |
|---|---|---|---|---|
| Ver a tela e esperar | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | não testado |
| Mouse e teclado | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | não testado |
| Árvore e elemento pelo nome | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [ler, apertar e o lugar dos controles, no Sway](https://github.com/edsuuu/deskgrip/actions/runs/51997534278) |
| Janelas, aplicativos e área de transferência | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | não testado |
| Cursor na tela e tecla de emergência | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | [provada](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | não há |

Os três primeiros sistemas na mesma execução, do commit `4f4f7f0`, com o executável de `release`. O X11 foi o do Xvfb com o Openbox, sem compositor. No Wayland, numa sessão do Sway sem tela, rodaram só dois testes, sem captura, mouse nem teclado; o motivo está em [docs/decisoes.md](docs/decisoes.md).

## Limites conhecidos

- **Windows com escala diferente de 100% não foi testado em tela.** A conta tem teste, mas o executor roda a 100%. O mesmo vale para tela Retina e para mais de um monitor: só no simulado.
- **No Wayland, `type` só escreve o que o layout ativo tem**, e a captura passa pelo disco: o portal grava um PNG da tela inteira na sua pasta de imagens, que é lido e apagado em seguida. Se a remoção falhar, a imagem fica lá.
- **No Sway, nem todo programa diz onde estão os seus controles.** Programa em GTK 4, janela que desenha a própria moldura (GTK 3 com barra de título própria, Chrome fora da tela cheia) e, pela conta, janela em escala diferente de 100% vêm sem retângulo: `click` com `target` recusa em vez de clicar no lugar errado. Use `element` com `press`, ou o clique por pixel. Em outro compositor, o retângulo sai como o programa o conta, quase sempre a partir da janela.
- **No macOS, dois servidores abertos** podem travar a captura um do outro. A chamada volta `timeout` depois de 10 s.
- **`clipboard` só trata texto.**
- **No Linux, só aparece em `windows` a janela que se publica na acessibilidade.** Programa sem AT-SPI não é listado, e `window` não o acha. A imagem do monitor, o clique por pixel e o teclado continuam valendo.
- **Uma linha de `scroll` não rola igual em todo lugar.** Na janela de teste, 6 linhas andaram 2 ou 3 itens no macOS, 10 no Windows e 20 no X11: quem decide é o sistema e o programa. Confira na imagem que volta.
- **O executável não é assinado**: o Gatekeeper e o SmartScreen avisam.
- Lista completa do que falta provar, critério por critério, em [docs/validacao.md](docs/validacao.md).

## Já existe algo parecido?

Sim. O deskgrip é feito sobre a [`xa11y`](https://crates.io/crates/xa11y), que já traz um servidor MCP, o `xa11y mcp`, com árvore, clique, texto, janelas e captura. Se isso basta, use o dela. O que este tem a mais: a tela nova em toda ação, o pixel da imagem como coordenada, o lote, o cursor visível, a tecla de emergência, o registro local e o HTTP com chave.

## Desenvolver

```sh
cargo test -p deskgrip --no-default-features      # suíte simulada, sem janela e sem permissão
cargo clippy --workspace --all-targets -- -D warnings
```

As suítes `real_*` movem o ponteiro e digitam. Só rodam com `DESKGRIP_E2E=1`, e o lugar delas é uma máquina de teste. O desenho do projeto está em [docs/arquitetura.md](docs/arquitetura.md), e as escolhas em [docs/decisoes.md](docs/decisoes.md).

Licença Apache-2.0.
