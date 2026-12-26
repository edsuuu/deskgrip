# Validação

Os 26 critérios de `docs/objetivo.md`, com o que foi executado. Medido em 26/12/2026.

**Estados.** *Passou*: provado como o critério pede. *Passou só no simulado*: o executável de verdade, com cliente MCP de verdade, contra o desktop simulado. *Não testado*: falta execução na máquina que o critério pede.

**A execução que vale** é a [51913383338](https://github.com/edsuuu/deskgrip/actions/runs/51913383338), do commit `4f4f7f0`: `check`, os três jobs `real` (macOS 26, Windows, Ubuntu 24.04 com X11) e `evidencia` verdes; `wayland`, que só tenta, vermelho. O artefato `evidencia` dela traz, por sistema, as 12 imagens que o deskgrip devolveu, o vídeo, a `sessao.json`, a captura com o cursor na tela e o executável. As anteriores estão em `docs/decisoes.md`.

**Comandos.** *simulado* é `cargo test -p deskgrip --no-default-features`: 102 testes, todos verdes. *real* é `cargo test --workspace --release --test 'real_*' -- --ignored --test-threads=1`, com `DESKGRIP_E2E=1`, só no Actions: 20 testes no macOS, 20 no Windows e 19 no Ubuntu, todos verdes.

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
| 15 | Lote e ordem | Passou | O lote de quatro ações da sessão gravada volta com uma imagem, e o contador chega a 3 nos três. `fake_input`: 50 pares de `click` e `type` enviados sem esperar chegam na ordem |
| 16 | Sem trava inventada | Passou no simulado, que é a prova pedida | `fake_all`: as 15 funcionam sem opção; com `--read-only`, todas as que agem voltam `read_only` |
| 17 | Limite do sistema dito com clareza | Passou só no simulado | `fake_all`: as 15 contra tela bloqueada, sem permissão, pedido de senha e sessão sem tela; nenhuma devolve sucesso e nada chega à janela |
| 18 | Tecla de emergência | Passou no macOS, no Windows e no X11 | `real_overlay`: a tecla para, e apertada de novo continua parada. `fake_input`: `type`, `drag` e `key` param em até 200 ms |
| 19 | Registro local | Passou no simulado, que é a prova pedida | `fake_all`: texto digitado, posto em campo, copiado, recusado pelo layout e lido da tela não aparece em `actions.jsonl`; arquivo 0600. A virada em 10 MB: teste de unidade |
| 20 | Texto da tela é dado | Passou no simulado, que é a prova pedida | `fake_all`: a frase está nas instruções dos dois ciclos e nas quatro descrições |
| 21 | HTTP só local e com chave | Passou | `fake_http` 4 de 4: 401 sem chave e com chave errada, 403 para `Host` e `Origin` de fora, vista de outro cliente recusada. No CI, o Inspector entra com a chave nos três |
| 22 | Cursor próprio | Passou no macOS, no Windows e no X11 sem compositor | `real_overlay` 5 de 5: outro processo vê o magenta na tela, clica através dele, e o foco fica onde estava ao abrir e ao mover. No X11 sem compositor aparece um quadrado; a seta transparente no X11 não foi testada |
| 23 | O que cada sistema permite | Passou | Leitura: a tabela do README só diz "provada" onde o job desta execução é verde |
| 24 | Não deixa sobra | Passou | O passo "Nenhum processo sobrou" é verde nos três, depois da suíte, do Inspector e da gravação |
| 25 | Tempo | Passou | Ver abaixo |
| 26 | Página e repositório | Não testado | É a etapa seguinte |

## Tempo

Da `sessao.json` de cada sistema, medido pelo cliente: do pedido à resposta com a imagem, na janela de teste. Dentro do `click` estão os 300 ms de espera antes da imagem.

| Sistema | `click`, seis chamadas (limite 1500 ms) | `tree`, uma chamada (limite 500 ms) |
|---|---|---|
| macOS 26 | 672 a 928 ms | 61 ms |
| Windows | 467 a 538 ms | 422 ms |
| Ubuntu 24.04, X11 | 320 a 444 ms | 21 ms |

No Windows a `tree` medida é a primeira do servidor e passa perto do limite: nas duas execuções anteriores deu 390 e 405 ms.

## O que falta provar

- Wayland inteiro.
- Windows com escala diferente de 100%, tela Retina e mais de um monitor de verdade.
- X11 com compositor, onde o cursor é a seta transparente.
- Tela bloqueada, pedido de senha e permissão negada de verdade.
