# Validação

Os 26 critérios de `docs/objetivo.md`, com o que foi executado. Medido em 26/12/2026.

**Estados.** *Passou*: provado como o critério pede. *Passou só no simulado*: o executável de verdade, com cliente MCP de verdade, contra o desktop simulado. *Não testado*: falta execução verde na máquina que o critério pede; a última coluna diz o que já se sabe.

**Execuções citadas.**

| Nome | Execução | Commit | Resultado |
|---|---|---|---|
| A | [51881827245](https://github.com/edsuuu/deskgrip/actions/runs/51881827245) | `88a49aa` | Verde nos três sistemas: `real_thread`, `real_screen`, `real_input`, `real_a11y` |
| B | [51895422226](https://github.com/edsuuu/deskgrip/actions/runs/51895422226) | `ae2c125` | Vermelho nos três. `real_screen`, `real_input` e `real_a11y` verdes; `real_desktop` e `real_overlay` com falhas, menos `real_overlay` no Windows |
| C | [51906569596](https://github.com/edsuuu/deskgrip/actions/runs/51906569596) | `27b4004` | Não começou: o GitHub recusou os jobs por pagamento ou limite de gasto da conta |

O que mudou depois de A não tem execução verde em máquina real. "Aqui" é o Mac de desenvolvimento, onde só o simulado roda.

**Comandos.** `simulado` é `cargo test -p deskgrip --no-default-features`: 102 testes, todos verdes. `real` é `cargo test --workspace --release --test 'real_*' -- --ignored --test-threads=1`, com `DESKGRIP_E2E=1`, só no Actions.

| # | Critério | Estado | Comando e saída |
|---|---|---|---|
| 1 | Um executável | Passou | `cargo build --workspace --release` aqui; `deskgrip --version` responde `deskgrip 0.1.0`. Windows e Linux compilaram e rodaram em A, sem ser em `release`; a compilação de `release` neles entrou no CI e ainda não rodou |
| 2 | Registro em uma linha | Passou | Clone limpo, seguindo só o README: `15 ferramentas: status, screen, tree, …`. A linha do `claude mcp add` grava o servidor, e o bloco `mcpServers` é o que ela gera. O passo do Inspector no CI não rodou |
| 3 | Qualquer cliente MCP | Passou só no simulado | `fake_thread` (os dois ciclos), `fake_all` e `qa/inspector.sh`: o Inspector 2.20.0 lista 15 e chama `screen` por stdio e por HTTP. O Claude Code 2.1.337 conectou por HTTP. O cliente da `rmcp` também passou em máquina real, em A |
| 4 | `doctor` e `status` | Passou no macOS; não testado no resto | B, `macos-26`: `Acessibilidade: liberada`, `Gravação de Tela: liberada`, saída 0. No Windows e no Linux só `status` rodou; `doctor` entrou no CI e não rodou. Permissão faltando: só no simulado, com saída 1 |
| 5 | Ver a tela | Passou | A: `real_screen` 4 de 4 nos três, com tela inteira, metade, região, janela, JPEG e PNG. Segundo monitor e escalas de 1,5x e 2x: só no simulado |
| 6 | Coordenada é pixel da última imagem | Passou | A: `real_thread` acerta os cinco alvos de 24 × 24 e `real_screen` clica na imagem aproximada. Vista vencida, 150% e origem negativa: `fake_thread` |
| 7 | A ação devolve a tela | Passou | A: `clique em 52,84 · vista 1 · imagem 1024x768`, com o cursor no alvo. `fake_all` cobra a imagem de toda ferramenta que age, e a falta dela com `screen: false` |
| 8 | Mouse | Passou, menos modificadora | A: `real_input`, com esquerdo, direito, meio, duplo, triplo, arrasto e rolagem. Clique com `shift` apertado entrou na suíte agora e não rodou; no simulado, passou |
| 9 | Teclado | Passou no macOS, no Windows e no X11 | A: `olá, mundo ✓ 日本` inteiro, no Ubuntu com layout US; depois `ctrl+a` (`cmd+a` no macOS) e `f5`, sem modificadora presa. A recusa do Wayland: só no simulado |
| 10 | Árvore e clique pelo nome | Passou | A: `real_a11y` 3 de 3 nos três, com `ambiguous` e `not_found` |
| 11 | Janelas | Não testado | B: as sete ações passaram no Windows, num job vermelho por outros testes. No macOS e no X11 o teste parou depois de mover. Corrigido, sem nova execução |
| 12 | Aplicativos | Não testado | B: abriu e encerrou a janela de teste nos três, e o teste falhou por comparar o fim errado da frase. Corrigido, sem nova execução |
| 13 | Área de transferência | Não testado | B: `another_process_reads_the_text_copied_here` passou nos três, em jobs vermelhos por outros testes |
| 14 | Esperar | Passou | A: `real_screen` nos três. O rótulo só aparece depois de 1 s, e `timeout` volta no prazo |
| 15 | Lote e ordem | Passou; a ordem, só no simulado | A: lote de cinco cliques com uma imagem. `fake_all`: o contador chega ao número certo. `fake_input`: 50 pares de `click` e `type` enviados sem esperar chegam na ordem |
| 16 | Sem trava inventada | Passou só no simulado | É a prova que o critério pede. `fake_all`: as 15 funcionam sem opção; com `--read-only`, todas as que agem voltam `read_only` |
| 17 | Limite do sistema dito com clareza | Passou só no simulado | `fake_all`: as 15 ferramentas contra tela bloqueada, sem permissão, pedido de senha e sessão sem tela; nenhuma devolve sucesso e nada chega à janela. `permission_denied` real: não testado |
| 18 | Tecla de emergência | Passou só no simulado | `fake_input`: `type`, `drag` e `key` param em até 200 ms. `fake_all`: tudo menos `status` volta `stopped`, também na segunda parada. A tecla de verdade: em B parou no Windows e no X11, em testes que passaram; no macOS não se sabe |
| 19 | Registro local | Passou só no simulado | É a prova que o critério pede. `fake_all`: texto digitado, posto em campo, copiado, recusado pelo layout e lido da tela não aparece em `actions.jsonl`; arquivo 0600. A virada em 10 MB: teste de unidade |
| 20 | Texto da tela é dado | Passou só no simulado | É a prova que o critério pede. `fake_all`: a frase está nas instruções dos dois ciclos e nas quatro descrições |
| 21 | HTTP só local e com chave | Passou só no simulado | `fake_http` 4 de 4: 401 sem chave e com chave errada, 403 para `Host` e `Origin` de fora, vista de outro cliente recusada. Com `curl`, `sem chave 401` |
| 22 | Cursor próprio | Passou na imagem; não testado na tela | A: o magenta está no alvo nas imagens dos três. A janela: em B, `real_overlay` 4 de 4 no Windows, 2 de 4 no Ubuntu e 1 de 4 no macOS. Corrigido, sem nova execução. Depois disso o Windows perdeu a borda cinza, e isso também não foi visto |
| 23 | O que cada sistema permite | Passou | Leitura: a tabela do README só diz "provada" nas linhas de A |
| 24 | Não deixa sobra | Passou só no simulado | Depois da suíte e dos roteiros, `pgrep -fl 'release/(deskgrip\|fixture)'` não acha nada. O mesmo passo entrou no CI e não rodou |
| 25 | Tempo | `click` passou; `tree` não testado | Ver abaixo |
| 26 | Página e repositório | Não testado | É a etapa seguinte |

## Tempo do `click`

O tempo sai da hora de cada linha do log de `clicks_with_every_button_and_count`: de uma resposta à seguinte, com a janela de teste confirmando o clique no meio. É, portanto, um teto do que a chamada levou. O limite é 1,5 s.

| Sistema | A, sem a janela do cursor | B, com ela |
|---|---|---|
| macOS 26 | 0,63 a 0,81 s | 0,67 a 0,92 s |
| Windows | 0,51 a 0,55 s | 0,59 a 0,67 s |
| Ubuntu 24.04, X11 | 0,48 a 0,50 s | 0,49 a 0,53 s |

A espera de 300 ms antes da imagem está dentro desses números. `tree` não tem medida em máquina real: `qa/gravar.sh` passa a escrever o tempo de cada chamada na `sessao.json`, e a primeira execução do CI a traz.

## Para fechar

1. O dono resolve a cobrança do Actions em Billing & plans.
2. `gh workflow` não tem disparo manual aqui: repetir a última execução com `gh run rerun`, ou enviar um commit que mexa em código.
3. Ler os três jobs `real`, começando pelo passo `deskgrip doctor`, e corrigir. Nenhuma das três rodadas por sistema foi gasta.
4. Para cada sistema verde: trocar "não testado" por "provada" no README, com o endereço, e, se `real_overlay` passou, ligar `click_through()` nele.
