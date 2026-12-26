# Validação

Os 26 critérios de `docs/objetivo.md`, com o que foi executado. Medido em 26/12/2026.

**Estados.** *Passou*: provado como o critério pede. *Passou só no simulado*: o executável de verdade, com cliente MCP de verdade, contra o desktop simulado. *Não testado*: falta execução na máquina que o critério pede.

**A execução que vale** é a [51917566418](https://github.com/edsuuu/deskgrip/actions/runs/51917566418), do commit `5d2d1a5`: `check`, os três jobs `real` (macOS 26, Windows, Ubuntu 24.04 com X11) e `evidencia` verdes; `wayland`, que só tenta, vermelho. Os commits seguintes mexeram só na página e em documento. O artefato `evidencia` traz, por sistema, as imagens que o deskgrip devolveu (13 no macOS e no Windows, 9 no Ubuntu), o vídeo, a `sessao.json`, o registro local, a captura com o cursor na tela e o executável. As execuções anteriores estão em `docs/decisoes.md`.

Depois dela, a revisão mudou o número da vista em `src/dispatch.rs`. A execução [51923429516](https://github.com/edsuuu/deskgrip/actions/runs/51923429516), do commit `b997f81`, repete a suíte simulada, a real nos três sistemas, o Inspector e a gravação, todos verdes; `wayland` segue vermelho. Os tempos e as imagens deste documento são da primeira.

**Comandos.** *simulado* é `cargo test -p deskgrip --no-default-features`: 105 testes, todos verdes. *real* é `cargo test --workspace --release --test 'real_*' -- --ignored --test-threads=1`, com `DESKGRIP_E2E=1`, só no Actions: 20 testes no macOS, 20 no Windows e 19 no Ubuntu, todos verdes.

| # | Critério | Estado | Comando e saída |
|---|---|---|---|
| 1 | Um executável | Passou | `cargo build --workspace --release` nos três; `deskgrip --version` responde `deskgrip 0.1.0` |
| 2 | Registro em uma linha | Passou | Clone limpo, seguindo só o README, no simulado: `15 ferramentas: status, screen, tree, …`. A linha do `claude mcp add` foi aceita pelo Claude Code 2.1.337. No CI, o Inspector lista as 15 nos três |
| 3 | Qualquer cliente MCP | Passou | `qa/inspector.sh`: o Inspector 2.20.0 lista 15 e chama `screen` por stdio e por HTTP nos três. Também o cliente da `rmcp` e, por HTTP, o Claude Code. Os dois ciclos do protocolo: `fake_thread` |
| 4 | `doctor` e `status` | Passou | `deskgrip doctor` sai com 0 nos três. Permissão faltando, com saída 1: só no simulado |
| 5 | Ver a tela | Passou | `real_screen` 4 de 4 nos três: tela inteira, metade, região, janela, JPEG e PNG. Segundo monitor e escalas de 1,5x e 2x: só no simulado |
| 6 | Coordenada é pixel da última imagem | Passou | `real_thread` acerta os cinco alvos de 24 × 24, e `real_screen` clica na imagem aproximada. Vista vencida, 150% e origem negativa: `fake_thread` |
| 7 | A ação devolve a tela | Passou | `clique em 52,84 · vista 1 · imagem 1024x768`, com o cursor no alvo. `fake_all` cobra a imagem de toda ferramenta que age, e a falta dela com `screen: false` |
| 8 | Mouse | Passou | `real_input`: esquerdo, direito, meio, duplo, triplo, clique com `shift`, arrasto e rolagem |
| 9 | Teclado | Passou no macOS, no Windows e no X11 | `olá, mundo ✓ 日本` inteiro, no Ubuntu com layout US; depois `ctrl+a` (`cmd+a` no macOS) e `f5`, sem modificadora presa. A recusa do Wayland: só no simulado |
| 10 | Árvore e clique pelo nome | Passou | `real_a11y` 3 de 3 nos três, com `ambiguous` e `not_found` |
| 11 | Janelas | Passou no macOS, no Windows e no X11 | `the_seven_actions_change_the_window`: mover, redimensionar, minimizar, maximizar, restaurar, focar e fechar, conferidas na lista |
| 12 | Aplicativos | Passou no macOS, no Windows e no X11 | `real_desktop` abre a janela de teste pelo caminho, lista e encerra. Pelo nome: TextEdit e Bloco de Notas |
| 13 | Área de transferência | Passou no macOS, no Windows e no X11 | Outro processo lê `olá, mundo ✓ 日本 😀` |
| 14 | Esperar | Passou | `real_screen`: o rótulo só aparece depois de 1 s, e `timeout` volta no prazo |
| 15 | Lote e ordem | Passou | O lote da sessão gravada volta com uma imagem, e o contador chega a 3 nos três. `fake_input`: 50 pares de `click` e `type` enviados sem esperar chegam na ordem |
| 16 | Sem trava inventada | Passou no simulado, que é a prova pedida | `fake_all`: as 15 funcionam sem opção; com `--read-only`, todas as que agem voltam `read_only` |
| 17 | Limite do sistema dito com clareza | Passou só no simulado | `fake_all`: as 15 contra tela bloqueada, sem permissão, pedido de senha e sessão sem tela; nenhuma devolve sucesso e nada chega à janela |
| 18 | Tecla de emergência | Passou no macOS, no Windows e no X11 | `real_overlay`: a tecla para, e apertada de novo continua parada. `fake_input`: `type`, `drag` e `key` param em até 200 ms |
| 19 | Registro local | Passou no simulado, que é a prova pedida | `fake_all`: texto digitado, posto em campo, copiado, recusado pelo layout e lido da tela não aparece em `actions.jsonl`; arquivo 0600. A virada em 10 MB: teste de unidade |
| 20 | Texto da tela é dado | Passou no simulado, que é a prova pedida | `fake_all`: a frase está nas instruções dos dois ciclos e nas quatro descrições |
| 21 | HTTP só local e com chave | Passou | `fake_http` 5 de 5: 401 sem chave e com chave errada, 403 para `Host` e `Origin` de fora, vista de outro cliente recusada, inclusive depois de um lote que falhou. No CI, o Inspector entra com a chave nos três |
| 22 | Cursor próprio | Passou no macOS, no Windows e no X11 sem compositor | `real_overlay` 5 de 5: outro processo vê o magenta na tela, clica através dele, e o foco fica onde estava ao abrir e ao mover. No X11 sem compositor aparece um quadrado; a seta transparente no X11 não foi testada |
| 23 | O que cada sistema permite | Passou | Leitura: a tabela do README só diz "provada" onde o job desta execução é verde |
| 24 | Não deixa sobra | Passou | O passo "Nenhum processo sobrou" é verde nos três, depois da suíte, do Inspector e da gravação |
| 25 | Tempo | Passou | Ver abaixo |
| 26 | Página e repositório | Passou | `node qa/site.mjs` na execução [51921067323](https://github.com/edsuuu/deskgrip/actions/runs/51921067323): verde em Chromium, Firefox e WebKit, nas seis larguras, claro e escuro, sem JavaScript e com movimento reduzido. Fotos em `docs/evidencias/design/`. Licença, `NOTICE`, guia de contribuição, conduta, segurança e modelos de issue e de PR estão no repositório. `pages.yml` publicou a página na execução [51925668641](https://github.com/edsuuu/deskgrip/actions/runs/51925668641); <https://edsuuu.github.io/deskgrip/> responde 200 com o mesmo HTML da `main` |

## Tempo

Da `sessao.json` de cada sistema, medido pelo cliente: do pedido à resposta com a imagem, na janela de teste. Dentro do `click` estão os 300 ms de espera antes da imagem.

| Sistema | `click` (limite 1500 ms) | `tree`, duas chamadas (limite 500 ms) |
|---|---|---|
| macOS 26 | 623 a 1002 ms, quatro chamadas | 25 e 40 ms |
| Windows | 460 a 661 ms, quatro chamadas | 40 e 312 ms |
| Ubuntu 24.04, X11 | 358 a 443 ms, três chamadas | 21 e 23 ms |

Fora da tabela, o clique que abre a segunda janela, que pede 1000 ms de espera em vez de 300: 2132 ms no macOS e 1268 ms no Windows. No Windows a primeira `tree` do servidor é a mais lenta: em execuções anteriores deu de 390 a 422 ms.

## O que falta provar

- Wayland, fora ler a árvore, apertar um botão pelo nome e dizer onde cada controle está na tela, no Sway, que passaram na execução [51997534278](https://github.com/edsuuu/deskgrip/actions/runs/51997534278). O lugar foi conferido com a janela de teste em dois lugares, como programa do Wayland e do XWayland: todo controle dentro da janela que o Sway informa, e um alvo laranja pintado no ponto exato que a `tree` disse. O clique de mouse não rodou: ele escreve em `/dev/uinput`, que no executor é só do administrador, e a permissão não se concede por script.
- No Sway, `click` com `target` em programa sem retângulo (GTK 4 e janela que desenha a própria moldura) recusa com `unsupported`. Escala de tela diferente de 100% e mais de uma tela no Sway não foram testadas.
- Windows com escala diferente de 100%, tela Retina e mais de um monitor de verdade.
- X11 com compositor, onde o cursor é a seta transparente.
- Tela bloqueada, pedido de senha e permissão negada de verdade.
- Recuperação de um servidor encerrado à força no meio de um arrasto: o botão pode ficar preso.
- `claude mcp add` seguido de uma conversa de verdade no Claude Code: o registro foi aceito, a conexão não foi conferida por ele.
- A página aberta num navegador pelo endereço público: os testes abrem os arquivos do repositório.

## O que depende do dono

- Liberar Gravação de Tela e Acessibilidade para o deskgrip num Mac de uso, para provar fora do executor do Actions.
- Assinar os executáveis. Sem isso, o Gatekeeper e o SmartScreen avisam.
- Conferir num Windows a 150% de escala que o clique cai no lugar.

