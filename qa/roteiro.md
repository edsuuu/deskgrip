# Roteiro de QA

Feito em 26/12/2026 por fora: clone limpo, seguindo só o README, contra o desktop simulado (`DESKGRIP_PLATFORM=fake`, com `DESKGRIP_HOME` numa pasta temporária). Nada aqui tocou a tela de uma pessoa. A mesma tarefa na tela de verdade é a do Actions, em [`docs/validacao.md`](../docs/validacao.md).

As chamadas foram feitas por um cliente MCP cru, que escreve o JSON-RPC à mão. Abaixo, cada uma aparece como ferramenta e argumentos, e a saída é a que voltou.

## Começar do zero

| O que foi feito | O que voltou |
|---|---|
| `cargo build --release --locked` | Compilou. As dependências vieram de uma compilação anterior, então o tempo não foi medido |
| `deskgrip --version` | `deskgrip 0.1.0` |
| `deskgrip doctor` | Tudo liberado no simulado; saída 0 |
| O exemplo do README, com `examples/tarefa.json` | `15 ferramentas: status, screen, tree, …`; 15 chamadas, 13 imagens e a `sessao.json` |
| `claude mcp add --scope user deskgrip -- …/deskgrip`, com configuração temporária do Claude Code | Aceito. `claude mcp list` não chegou a conferir a conexão, porque a pasta não era de confiança |

## Tentar quebrar

### HTTP, com `deskgrip serve --http 127.0.0.1:4329 --no-overlay`

| Tentativa | O que voltou |
|---|---|
| `--http 0.0.0.0:4329` | Saída 1: `--http só atende neste computador, como em 127.0.0.1:4320; veio 0.0.0.0:4329` |
| Porta ocupada | Saída 1: `não consegui atender em 127.0.0.1:4331: a porta já está em uso; escolha outra` |
| Sem chave | 401 |
| Chave errada | 401 |
| `Origin: https://evil.example`, com a chave certa | 403 |
| `Host: evil.example`, com a chave certa | 403 |

### Pixel de imagem velha, com dois clientes no mesmo servidor

| Tentativa | O que voltou |
|---|---|
| A: `click {x: 290, y: 66}`, sem `view` | ``invalid_argument: falta `view`, o número da vista de onde saíram os pixels; a atual é a 1`` |
| B pede `screen`; A: `click {x: 290, y: 66, view: 1}` | ``invalid_argument: a vista atual é a 2; peça uma nova `screen` antes de usar pixels`` |
| A: `batch {view: 1, actions: [click]}` | O mesmo erro; nada foi clicado |
| A: lote com `view` dentro do passo | ``1. click: invalid_argument: num lote, `view` vai no lote, não no passo`` |
| A: `click {x: 9999, y: 66, view: 2}` | `invalid_argument: 9999,66 está fora da imagem atual, de 1280x800` |
| A: `click {x: 290, y: 66, view: 2}` | `clique em 290,66 · vista 2 · imagem 1280x800` |
| A: lote com `screen` da janela e um passo que falha (`vista 3` na resposta); B pede `screen` (`vista 4`); A: `click {x: 250, y: 58, view: 3}` | ``invalid_argument: a vista atual é a 4; peça uma nova `screen` antes de usar pixels``. Nada chega à janela (`fake_http`) |

### Argumento errado

| Tentativa | O que voltou |
|---|---|
| Lote de 51 ações, e de nenhuma | ``invalid_argument: `actions` tem 51 itens, fora do limite``; o mesmo com 0 |
| Lote dentro de lote | ``invalid_argument: `actions[0].tool` precisa ser um destes: status, screen, tree, …`` |
| `click {target: "button[name='Duplicado']"}` | ``ambiguous: … serve a 2 elementos: button "Duplicado" @80,204 90x28; button "Duplicado" @180,204 90x28`` |
| `click {target: "button[name='Nada']"}` | ``not_found: nenhum elemento em `button[name='Nada']` `` |
| `element {target: "button[name='Desligado']", action: "press"}` | ``unsupported: `button[name='Desligado']` não aceita esta ação`` |
| `key {combo: "ctrl+banana"}` | ``invalid_argument: a tecla `banana` não existe; use um caractere, enter, escape, …`` |
| `click {x: "dez", y: 1}` | ``invalid_argument: `x` precisa ser number`` |
| `screen {janela: "x"}` | ``invalid_argument: `janela` não existe; há cursor, format, max_edge, monitor, region, view, window`` |
| `wait` com `timeout_ms: 99999999` | ``invalid_argument: `timeout_ms` está fora da faixa`` |
| `wait` de 400 ms por texto que não vem | ``timeout: o prazo de 400 ms acabou e `text` não aconteceu`` |
| Linha que não é JSON na entrada do servidor | Ignorada; a `screen` seguinte respondeu |

### Parar

Com `DESKGRIP_FAKE=slow`, que faz o simulado digitar devagar.

| Tentativa | O que voltou |
|---|---|
| `deskgrip stop` no meio de um `type` de 20 000 caracteres | `stopped: … saíram 1700 de 20000 caracteres`, 15 ms depois de pedida a parada |
| `deskgrip stop` de novo | Continua parado, saída 0 |
| `click` e `screen` com a parada ativa | ``stopped: parada de emergência ativa; só a pessoa retoma, com `deskgrip resume` `` |
| `status` com a parada ativa | Responde, e diz que ela está ativa |
| `deskgrip resume`, duas vezes, e `click` | `retomado` nas duas; o clique funciona |

### O que fica escrito

Um texto marcado foi mandado por `type`, por `element` com `set_value`, por `clipboard`, dentro de um lote, em argumento que não existe e até como nome de ferramenta. Procurado depois em `actions.jsonl`: **não aparece**, e a chave do HTTP também não. O lote ficou assim:

```json
{"args":{"actions":[{"args":{"target":"text_field[name='Nome']","text":{"chars":12}},"tool":"type"},{"args":{"action":"set_value","target":"text_field[name='Nome']","value":{"chars":12}},"tool":"element"},{"args":{"action":"set","text":{"chars":12}},"tool":"clipboard"},{"chars":52}]},"chars":158,"ms":0,"result":"invalid_argument","time":"2026-12-26T07:50:02.595Z","tool":"batch"}
```

`actions.jsonl` e `http.key` ficam com permissão 600.

### Só leitura, com `--read-only`

A lista cai para 7 ferramentas. `screen`, `tree`, `windows` com `list` e `clipboard` com `get` respondem. `click`, `type`, `clipboard` com `set`, `windows` com `close`, `apps` com `open` e `batch` voltam ``read_only: `click` age, e o servidor foi aberto com --read-only``.

### Fim do processo

| Tentativa | O que voltou |
|---|---|
| O cliente fecha a entrada do servidor | Sai com 0 |
| `SIGTERM` | Sai na hora, pelo sinal |
| Pasta de estado impossível de criar | Saída 1: `não consegui criar …: Not a directory` |
| Procurar processo depois de tudo | Nenhum |

## A página

`qa/site.mjs` roda no Actions, em Chromium, Firefox e WebKit, a 320, 375, 768, 1024, 1440 e 1920 px, no claro e no escuro. Para cada combinação cobra: nada de rolagem lateral, texto cortado ou letra abaixo de 14 px fora do desenho do palco; alvos de 44 px; palco inteiro na primeira dobra; console sem erro; e nenhuma falha A ou AA no axe. Em cada navegador, também: a sessão termina igual à última árvore gravada, clicar numa chamada leva o cursor até ela, os botões do palco, foco visível em tudo que o Tab alcança, movimento reduzido e página sem JavaScript.

O que ele e as fotos pegaram, já corrigido: a marca do topo solta no meio da linha, a matriz de sistemas quebrando palavra a 320 px, a imagem devolvida pequena demais para ler, a mesma matriz partindo palavra a 1024 px, um pulso do clique que ainda animava com movimento reduzido e a legenda da imagem devolvida cortada a 375 px.

## O que este roteiro não cobre

Tela, mouse e teclado de uma pessoa, permissão negada pelo macOS, Wayland, Windows a 150% e mais de um monitor. A lista está em [`docs/validacao.md`](../docs/validacao.md).
