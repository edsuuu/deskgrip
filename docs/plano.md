# Handpilot v1: plano de implementação

> **Para quem executa:** tarefa por tarefa, com teste primeiro (`superpowers:subagent-driven-development` ou `superpowers:executing-plans`). Antes de começar, leia `../programa/pedidos/handpilot.md`, `docs/objetivo.md` e `docs/arquitetura.md`. Os nomes, assinaturas e valores da seção "Contrato" da arquitetura valem como contrato. O pedido do dono vale mais que este plano.

**Objetivo:** um servidor MCP em Rust, um executável por sistema, que deixa qualquer IA ver e operar o computador no macOS, no Windows e no Linux, sem trava inventada, com tela nova em toda ação, lote, cursor próprio, tecla de emergência e registro local.

**Arquitetura:** `rmcp` atende stdio e HTTP local com chave; `mcp.rs` põe cada chamada numa fila única e `dispatch.rs` as executa na ordem de chegada e devolve a tela nova; `tools/` e `domain/` guardam as regras; `platform/` é a única fronteira com o sistema, com um desktop real (sobre a `xa11y`) e um simulado; `overlay.rs` desenha o cursor e escuta a tecla de emergência.

**Stack:** Rust 1.97 (edição 2024). `rmcp` 3.17.0, `tokio` 1.55.0 (`current_thread`), `axum` 0.8.9, `xa11y` 0.17.0, `arboard` 3.7.0, `image` 0.25.10, `unicode-segmentation` 1.14.0, `eframe`/`egui` 0.38.1 (só `wgpu`, com AccessKit), `global-hotkey` 0.11.0, `serde`/`serde_json`; por sistema, `objc2-core-graphics` 0.3.2, `windows` 0.101.0 e `x11rb` 0.14.0 (`xtest`, `randr`). Página em HTML, CSS e JavaScript sem build. CI no GitHub Actions (`macos-26`, `windows-latest`, `ubuntu-24.04`).

## Fluxo

A tarefa 1 entrega o fio inteiro, o contrato e o primeiro `ci.yml`, para a primeira publicação do repositório já trazer resposta dos três sistemas. Com o contrato fechado, as tarefas 2 a 6 rodam em paralelo, cada uma na própria worktree e dona dos próprios arquivos. A 7 integra as cinco, roda o que dependia de mais de uma, completa o CI e escreve o README. A 8 faz a página, a licença e os arquivos de comunidade. A 9 usa o produto como um estranho e, com o repositório publicado, lê o CI, corrige por sistema e grava os prints e o vídeo.

```
1 ──┬── 2 ──┐
    ├── 3 ──┤
    ├── 4 ──┼── 7 ── 8 ── 9
    ├── 5 ──┤
    └── 6 ──┘
```

São nove tarefas, o limite do programa. A correção do CI por sistema, que a revisão pediu como décima tarefa, é a segunda parte da 9 (ver `docs/decisoes.md`).

Resultado esperado: os 26 critérios de `docs/objetivo.md` com evidência em `docs/validacao.md`, cada um marcado como passou, passou só no simulado, ou não testado.

## O que este Mac prova e o que não prova

Medido em 23/12/2026: Acessibilidade liberada, **Gravação de Tela negada**, e a tela pode estar bloqueada. Sem Gravação de Tela não há captura e, no macOS 26 em diante, nem leitura de janelas pela acessibilidade. Não se contorna.

- **Prova local, sempre exigida:** testes de unidade, suíte `fake_*` (o binário de verdade, com cliente MCP de verdade, contra o desktop simulado), `cargo check` para os três alvos, `handpilot doctor` mostrando o que falta.
- **Prova real:** suíte `real_*`, contra a janela de teste. Roda neste Mac só se `handpilot doctor` sair com 0; senão, roda no CI depois que o repositório for publicado. Enquanto não rodar, o relato da tarefa e o `docs/validacao.md` dizem **não testado**. Um teste `real_*` sem permissão falha com o motivo; nunca passa em silêncio.
- **O código de Windows e de Linux nunca roda aqui**, só passa por `cargo check`. A primeira execução dele é no CI, e deve falhar em algum ponto. Por isso o `ci.yml` nasce na tarefa 1 e a tarefa 9 tem rodadas de correção. As apostas estão na seção "Apostas" da arquitetura.

## Regras para todas as tarefas

- Código, nomes, códigos de erro e descrição das ferramentas em inglês. Mensagens de erro, documentação e README em português.
- `unsafe` e chamada ao sistema só em `src/platform/real/` e `src/overlay.rs`. `src/domain/` não depende de `platform/`, disco, rede nem relógio do sistema.
- Dependência nova só as da arquitetura, com versão exata e `Cargo.lock` versionado. A tarefa 1 declara todas; as paralelas não tocam em `Cargo.toml` nem em `Cargo.lock`.
- Teste de unidade no próprio arquivo (`#[cfg(test)]`). Teste de ponta a ponta em `tests/`, um arquivo por tarefa.
- Agir não repete. Erro do sistema nunca vira sucesso. Nenhuma trava que o pedido não tenha.
- Nenhuma chamada ao sistema demora sem conferir a parada: texto em pedaços, arrasto em passos, tecla repetida em voltas, sempre com `Ctx::check_stop` entre eles.
- Texto de argumento, texto lido da tela e mensagem da biblioteca nunca vão para o registro. A função de registro só aceita código e tamanhos.
- Nenhum arquivo, saída gravada, print ou mensagem de commit traz caminho da máquina, usuário do sistema ou nome do dono. Textos de teste são inventados (`Ana`, `olá, mundo`).
- Só afirme que funciona o que foi executado: cole o comando e a saída no relato. O resto vai como não testado.
- Limpeza: todo processo aberto por teste (servidor, janela de teste) é encerrado pelo PID, também quando o teste falha (`Drop` em `tests/common/`). Confira no fim.

### Convivência na máquina

Muitos times dividem este Mac. Nos comandos abaixo, `vez` abrevia `python3 "$PROGRAMA/bin/vez"`, em que `PROGRAMA` é a pasta do programa (irmã deste repositório; o caminho absoluto vem no enunciado de cada tarefa e não entra em arquivo versionado).

- Compilação, `cargo test`, `clippy`: `CARGO_BUILD_JOBS=2 vez pesado 3 <comando>`.
- Tudo que abre janela ou captura (janela de teste, janela do cursor, suíte `real_*`): `vez tela 1 <comando>`. Só a janela do produto ou a de teste; nunca a tela do dono.
- `vez` não serve para servidor. HTTP só em `127.0.0.1`, portas 4320 a 4329, encerrado pelo PID.
- Temporários só em pasta nova de `mktemp -d /private/tmp/handpilot-XXXXXX`. `rm -r` só com o caminho escrito por extenso, de pasta criada na própria tarefa.
- Sem `sudo`, sem instalar programa no sistema, sem mudar ajuste do macOS, sem contornar permissão. O que depender disso vai para "Pendências do dono".
- As suítes `real_*` movem o mouse e digitam. Só rodam com `HANDPILOT_E2E=1`, dentro de `vez tela 1`, e só mexem na janela de teste.

### Git

- O repositório já existe, com `docs/` no primeiro commit.
- Commits locais pequenos, uma linha, `tipo: descrição curta`, sem coautoria, só com os arquivos da tarefa: `git commit -m "<mensagem>" -- <arquivos>`. Sem push, sem publicar, sem reescrever histórico.
- As tarefas 2 a 6 trabalham cada uma em `git worktree add .worktrees/tN -b tN main`. Cada worktree tem o próprio `target/`.
- Congelados depois da tarefa 1: `Cargo.toml`, `Cargo.lock`, `src/main.rs`, `src/lib.rs`, `src/error.rs`, `src/state.rs`, `src/stop.rs`, `src/log.rs`, `src/mcp.rs`, `src/dispatch.rs`, `src/tools/mod.rs`, `src/tools/status.rs`, `src/domain/view.rs`, `src/domain/cursor.rs`, `src/platform/mod.rs`, `src/platform/fake.rs`, `src/platform/real/mod.rs`, `tests/common/`, `fixture/` e `.github/workflows/ci.yml`. Se uma tarefa paralela precisar mexer em um deles, faz um commit separado só com essa mudança e descreve no relato, para a tarefa 7 conferir.
- A tarefa 7 integra na `main`, em sequência: `t2`, `t3`, `t4`, `t5`, `t6`, com `git merge --no-ff` e a prova local depois de cada uma.

### Comandos

| Nome neste plano | Comando |
|---|---|
| estilo | `cargo fmt --all --check` e `cargo clippy -p handpilot --no-default-features --all-targets -- -D warnings` |
| simulado | `cargo test -p handpilot --no-default-features` (unidade e `fake_*`; não abre janela) |
| alvos | `cargo check -p handpilot --no-default-features --tests --target x86_64-pc-windows-msvc` e o mesmo com `x86_64-unknown-linux-gnu` |
| completo | `cargo build --workspace --release` e `cargo clippy --workspace --all-targets -- -D warnings` (com `overlay` e a janela de teste) |
| real | `HANDPILOT_E2E=1 cargo test -p handpilot --test <arquivo> -- --ignored --test-threads=1` |
| real sozinho | o `real`, com `--skip integrado` no fim: só os testes que não dependem de outra tarefa paralela |

Todos com `CARGO_BUILD_JOBS=2 vez pesado 3` na frente; `real` também com `vez tela 1`.

Nas tarefas 2 a 6, teste `real_*` que precisa de ferramenta de outra tarefa paralela leva `integrado` no nome. Ele é escrito pela tarefa dona, mas só é exigido na tarefa 7, depois da integração. Assim, se o dono liberar a Gravação de Tela no meio da rodada, nenhuma tarefa falha por causa da irmã.

## Cenários que a especificação não cobre sozinha

Cada um tem teste na tarefa dona.

1. **Escala.** Pixel para unidade do desktop com 2x, 1,5x, imagem reduzida e monitor à esquerda do principal (origem negativa). Unidade do desktop para ponto do egui a 150% no Windows: o ponteiro em (1500, 900) vira (1000, 600). Tarefa 1.
2. **Arquivo `STOP` de uma sessão anterior.** O servidor nasce parado, e `status` e `doctor` dizem isso com o comando para retomar. Tarefa 1.
3. **`screen` dentro de um lote.** Muda a vista e o número dela para os passos seguintes; a imagem final usa a vista nova. Tarefa 1.
4. **Elemento fora da vista.** `click` com `target` cujo retângulo cai fora da imagem atual responde `not_found` explicando, sem clicar. Tarefa 1.
5. **Dois servidores gravando o registro.** Cada linha sai em uma escrita só, em modo de acréscimo. Tarefa 1.
6. **Saída da janela de teste com acento no Windows.** Os eventos saem em UTF-8, byte a byte. Tarefa 1.
7. **Janela coberta.** `screen` com `window` mostra o retângulo como está na tela e avisa que a janela pode estar coberta; não muda o foco, porque ver não age. Tarefa 2.
8. **Dois monitores com escalas diferentes.** Cada vista usa a escala de captura do monitor dela. Tarefa 2.
9. **Modificadora presa.** Erro no meio de um atalho, ou parada no meio de um arrasto: `release_all` solta tudo. A janela de teste mostra `mods:` vazio depois. Tarefa 3.
10. **Texto difícil.** Emoji fora do plano básico, acento composto e quebra de linha em `type`. O corte em pedaços não parte grafema. Tarefa 3.
11. **Atalho de emergência mandado pelo agente.** `key` recusa com `invalid_argument`. Tarefa 3.
12. **Seletor que casa dois elementos.** `ambiguous` com os candidatos; nada é apertado. Tarefa 4.
13. **Árvore que muda durante a leitura.** Ramo que sumiu fica de fora; a leitura não falha por isso. Tarefa 4.
14. **Aplicativo aberto por `apps open` que imprime.** A saída dele não pode ir para a saída padrão do servidor, que é o protocolo. Tarefa 5.
15. **Porta do HTTP ocupada, ou endereço que não é de loopback.** Erro claro e saída com 1. Tarefa 5.
16. **Sem tela nenhuma** (SSH, executor sem Xvfb). `status` responde; o que precisa de tela responde `unsupported`. Tarefa 5.
17. **A janela do cursor na lista de janelas.** Não aparece em `windows list`. Tarefa 5 filtra pelo PID; tarefa 6 confere.
18. **A janela do cursor debaixo do ponteiro.** Em movimento ela desliza atrás e pode ficar sob o ponteiro. O que protege o clique é o clique passante, provado por sistema; sem a prova, a janela some durante o clique. Tarefa 1 (o `Hide` e o `Show` no `dispatch.rs`) e tarefa 6 (a prova).
19. **Parada no meio de uma entrada longa.** 5.000 caracteres em `type`, um `drag` de 2 s e `key` com `repeat` 100, no simulado com `slow`: a parada chega no meio, a chamada volta `stopped` em até 200 ms e a janela simulada recebeu só uma parte. Tarefa 3.
20. **Tecla apertada duas vezes.** Dois disparos seguidos da parada continuam `stopped`; só `handpilot resume` retoma. Tarefa 1 (pelo comando) e tarefa 6 (pela tecla).
21. **Texto dentro de lote e de erro no registro.** `batch` com `type`, `element set_value` e `clipboard set`, um erro de digitação e um `tree` com campo preenchido: nenhum dos textos aparece em `actions.jsonl`. Tarefa 1 (redação dos argumentos e forma do resultado) e tarefa 7 (de ponta a ponta, com as ferramentas prontas).
22. **Vista vencida.** No stdio, `click` com `view` antigo volta `invalid_argument` e não clica. No HTTP, dois clientes: A pede `screen`, B pede `screen` com `region`, A clica com a vista dele e é recusado; clique sem `view` também. Tarefa 1 (stdio) e tarefa 5 (HTTP).
23. **Ordem.** 100 cliques enviados sem esperar a resposta chegam à janela simulada na ordem (tarefa 1). 50 pares de `click` e `type` também (tarefa 3).
24. **A pessoa mexe o mouse.** Com `drift`, o cursor da imagem aparece onde o ponteiro está, não na última posição enviada. Tarefa 1.
25. **Pedido de senha na frente.** Com `prompt`, toda ferramenta que age volta `blocked_by_system` e nada chega à janela simulada. Tarefa 1 (a ordem no `dispatch.rs`) e tarefa 5 (a detecção real).
26. **Caractere que o layout não tem.** Com `uslayout`, `type` volta `unsupported`, nada é digitado e a mensagem sugere `element` com `set_value` (tarefa 3). No X11 real, com layout US, o texto sai inteiro e o mapa volta ao que era (tarefa 3, provado no CI).

---

## Tarefa 1: fio de ponta a ponta, contrato, janela de teste e CI inicial

**Papel:** dev-back. **Modelo:** opus. **Effort:** xhigh. **Depende de:** nada.

**Resultado:** um cliente MCP de verdade abre `handpilot`, lista as 15 ferramentas, chama `screen`, clica num pixel da imagem e recebe a imagem nova na mesma resposta, com o cursor desenhado. No desktop simulado isso passa aqui; contra a janela de teste, o mesmo teste existe e roda onde houver permissão. Todo o contrato compila; o que é de tarefa posterior devolve `not_implemented`. O `ci.yml` já existe, para a primeira publicação trazer resposta.

**Arquivos (criar):**
- `Cargo.toml` (workspace, todas as dependências, recurso `overlay` padrão), `Cargo.lock`, `rust-toolchain.toml`, `.gitignore` (`target/`, `.worktrees/`, `site/media/tmp/`)
- `src/main.rs`, `lib.rs`, `error.rs`, `state.rs`, `stop.rs`, `log.rs`, `mcp.rs`, `dispatch.rs`
- `src/tools/mod.rs`, `status.rs`, `screen.rs`, `input.rs`, `a11y.rs`, `desktop.rs`
- `src/domain/view.rs`, `cursor.rs`, `frame.rs`, `keys.rs`, `wait.rs`, `outline.rs`
- `src/platform/mod.rs`, `fake.rs`, `real/mod.rs`, `session.rs`, `monitors.rs`, `capture.rs`, `input.rs`, `tree.rs`, `element.rs`, `windows.rs`, `apps.rs`, `clipboard.rs`
- `src/overlay.rs` (só o esqueleto: `run(events)` que espera o fim, `available() -> false` e `click_through() -> false`)
- `src/http.rs` (esqueleto: `serve` devolve `not_implemented`)
- `fixture/Cargo.toml`, `fixture/src/main.rs`
- `tests/common/mod.rs`, `tests/fake_thread.rs`, `tests/real_thread.rs`
- `.github/workflows/ci.yml`

**Produz (o que as outras tarefas usam):**
- Tudo da seção "Contrato" de `docs/arquitetura.md`, com os nomes exatos: tipos, trait `Desktop` (com `button_down` e `button_up`, sem `drag`), `Monitor` com `capture_scale` e `ui_scale`, `Session::blocker`, `View`, as duas funções de conversão do egui, códigos de erro, tabela das 15 ferramentas com esquema JSON e descrição (com `view` nas que levam pixel e a frase de "texto é dado" nas quatro que devolvem conteúdo), linha de comando e ambiente.
- `mcp.rs`: `ServerHandler` da `rmcp` com `list_tools`, `call_tool`, nome `handpilot` e versão do pacote em `with_server_info`, instruções do servidor. `call_tool` põe o pedido na fila na primeira linha, antes de qualquer `await`. Tokio em `current_thread`.
- `dispatch.rs`: `Dispatcher { desktop: Box<dyn Desktop>, view: View, view_id: u64, stop, log, options }`, dono de uma thread do sistema que lê a fila `mpsc`. Sem `Mutex` e sem `spawn_blocking`. Ordem: argumentos (inclusive `view`; obrigatório com `options.require_view`), parada, só leitura, bloqueio, pedido de senha (`Session::blocker`), ferramenta, parada, espera `settle_ms`, captura da vista, cursor na posição de `Desktop::pointer`, codificação, registro. `batch` (até 50 passos, sem aninhar, para no primeiro erro, uma imagem no fim, `view` do lote). `Ctx::check_stop()`. `Ctx::point(args)`: `x`/`y` pela vista, ou `target` por `Desktop::locate` (zero: `not_found`; mais de um: `ambiguous`; sem retângulo: `unsupported`; fora da vista: `not_found`). Com `overlay::click_through()` falso, `Hide` antes do clique e `Show` depois.
- `stop.rs`: `is_set`, `trigger`, `resume`; marca em memória mais arquivo `STOP`. `handpilot stop` e `handpilot resume`. `trigger` com a parada já ativa não muda nada.
- `log.rs`: JSONL com hora em RFC 3339 UTC, 0600, rotação em 10 MB, uma escrita por linha. Uma função `redact(tool, args)` para `type.text`, `element.value` e `clipboard.text`, que o `batch` aplica a cada item de `actions[].args`. O resultado entra por um tipo que só tem código e tamanhos, então não há como gravar texto devolvido nem mensagem de erro.
- `domain/view.rs` e `domain/cursor.rs` completos e testados (o polígono da arquitetura; desenho com contorno branco).
- `domain/frame.rs` com redução e JPEG; `tools/screen.rs` com `screen` do monitor principal e `max_edge`; `tools/input.rs` com `click` por `x`/`y`. O resto desses arquivos fica para as tarefas 2 e 3.
- `RealDesktop`: `session` (sistema, sessão, as duas permissões do macOS com o caminho), `monitors` (só o principal, com as duas escalas), `capture`, `move_pointer` e `click` pela `xa11y`. `pointer` por código próprio em `real/input.rs`, porque a `xa11y` 0.17.0 não lê a posição: posição do `CGEvent` no macOS, `GetCursorPos` no Windows (com o processo em Per-Monitor-V2), `QueryPointer` no X11 (dividido pela escala), e a última posição enviada no Wayland. Tradução do erro da `xa11y` para os códigos em `real/mod.rs`.
- `FakeDesktop` completo: 1280 × 800, a janela simulada com os mesmos elementos e nomes da janela de teste, lista de eventos recebidos com a hora, relógio para o rótulo atrasado, e os cenários de `HANDPILOT_FAKE` da arquitetura (`locked`, `noperm`, `prompt`, `scale2`, `win150`, `two_monitors`, `slow`, `drift`, `uslayout`).
- `handpilot doctor`: mesma informação de `status`, em texto; sai com 0 só com ver e agir liberados.
- `fixture/`: a janela completa da seção "Janela de teste" da arquitetura, só com `wgpu`. Ao abrir e a cada mudança de layout imprime `fixture: rect <nome> X Y L A` na unidade do desktop, pelas funções de `domain/view.rs`.
- `tests/common/`: sobe `handpilot` como processo filho e fala com ele pelo cliente da `rmcp`; sobe a janela de teste e lê os eventos dela; encerra os dois pelo PID no `Drop`; pasta de estado em temporário próprio (`HANDPILOT_HOME`).
- `.github/workflows/ci.yml`: job `check` (estilo e simulado, sem `overlay`). Job `doctor-macos`, que roda `handpilot doctor` no `macos-26` e publica a saída e o código. Matriz `real` em `macos-26`, `windows-latest` e `ubuntu-24.04`, que compila e roda `cargo test -p handpilot --test 'real_*' -- --ignored --test-threads=1`, de modo que cada suíte nova entra sozinha. A célula do macOS só roda se o `doctor-macos` saiu com 0; senão aparece como pulada, nunca verde. No Ubuntu: Xvfb, `dbus-run-session`, barramento AT-SPI, gerenciador de janelas, layout US e `mesa-vulkan-drivers`. Cache do Cargo e cancelamento da execução anterior. Nenhum passo escreve no banco do TCC.

**Conferir de saída, porque são apostas da arquitetura:** `eframe` só com `wgpu` compila para os três alvos (se falhar em algum, registrar a saída em `docs/decisoes.md` e trazer o `glow` de volta só para ele); o recurso `overlay` desligado tira `eframe` e `global-hotkey` da árvore (`cargo tree -p handpilot --no-default-features`); a versão de `unicode-segmentation` no registro.

**Prova:**
```
CARGO_BUILD_JOBS=2 vez pesado 3 cargo test -p handpilot --no-default-features
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check -p handpilot --no-default-features --tests --target x86_64-pc-windows-msvc
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check -p handpilot --no-default-features --tests --target x86_64-unknown-linux-gnu
CARGO_BUILD_JOBS=2 vez pesado 3 cargo build --workspace --release
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check --workspace --target x86_64-pc-windows-msvc
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check --workspace --target x86_64-unknown-linux-gnu
./target/release/handpilot doctor; echo "saída $?"
ruby -ryaml -e 'YAML.load_file(ARGV[0])' .github/workflows/ci.yml
vez tela 1 env HANDPILOT_E2E=1 cargo test -p handpilot --test real_thread -- --ignored --test-threads=1
```
Esperado: os seis primeiros verdes. `fake_thread` cobre os dois ciclos do protocolo, as 15 ferramentas na lista, `screen` com `vista N`, `click` com imagem na resposta, `batch` de cinco cliques com uma imagem, e os cenários 1 a 6 e 20 a 25 na parte que cabe a esta tarefa: vista vencida recusada, 100 cliques em ordem, parada pelo arquivo e dois disparos seguidos, lote com texto sem texto no registro, `prompt` e `drift`. Teste de unidade em `log.rs`: uma mensagem de erro com um texto conhecido não aparece na linha gravada. `doctor` neste Mac sai com 1 e mostra o caminho da Gravação de Tela. `real_thread` passa se houver permissão; sem ela, falha com `permission_denied` e a tarefa relata como não testado. O `ci.yml` é validado como YAML, não executado.

---

## Tarefa 2: ver a tela e esperar

**Papel:** dev-back. **Modelo:** sonnet. **Effort:** high. **Depende de:** 1.

**Resultado:** `screen` completo (monitor escolhido, janela, região, escala, JPEG e PNG, com e sem cursor) e `wait` nos seis modos. Critérios 5, 14 e a parte de imagem do 6 e do 22.

**Arquivos:** `src/tools/screen.rs`, `src/domain/frame.rs`, `src/domain/wait.rs`, `src/platform/real/capture.rs`, `src/platform/real/monitors.rs`, `tests/fake_screen.rs`, `tests/real_screen.rs`.

**Entrega:**
- `monitors.rs` por sistema: CoreGraphics, `EnumDisplayMonitors`, RandR; no Wayland, um monitor só. Área na unidade do desktop daquele sistema, `capture_scale` e `ui_scale` conforme a tabela "Unidade do desktop" da arquitetura. No X11, o que o RandR devolve é dividido pela escala da `xa11y`.
- `screen`: `monitor`, `window` (retângulo vindo de `Desktop::windows`), `region` em pixels da última imagem (aproximar), `view`, `max_edge`, `format`, `cursor`. A resposta traz `vista N · imagem LxA = desktop X,Y LxA` e define a vista. Cenários 7 e 8.
- `frame.rs`: PNG, e diferença entre duas imagens reduzidas, com limiar (o botão de ajuste fica em constante nomeada).
- `wait`: `change`, `stable` (duas leituras iguais seguidas), `text` e `element` (por `locate`/`tree`), `gone`, `ms`; prazo, passo de 100 ms, parada de emergência conferida a cada volta; relógio injetado para o teste.

**Prova:** `simulado` e `alvos`. `real sozinho` com `real_screen`: monitor, região e escala usando o retângulo que a janela de teste imprime, e `wait` por `change` depois de um clique por pixel em `Mostrar depois`. Os testes com `window` e com `wait` por `text` ou `element` (o rótulo `Cheguei`) dependem das tarefas 4 e 5: levam `integrado` no nome e rodam na tarefa 7. Sem permissão: não testado.

---

## Tarefa 3: mouse e teclado

**Papel:** dev-back. **Modelo:** opus. **Effort:** high. **Depende de:** 1.

**Resultado:** `click` completo, `move`, `drag`, `scroll`, `type` e `key`, por pixel ou por `target`, com a parada chegando no meio de qualquer um deles e com texto fora do layout no X11. Critérios 6, 8, 9 e a parte de entrada do 15 e do 18.

**Arquivos:** `src/tools/input.rs`, `src/domain/keys.rs`, `src/platform/real/input.rs`, `tests/fake_input.rs`, `tests/real_input.rs`.

**Entrega:**
- `keys.rs`: `ctrl+shift+t`, `cmd`/`super`/`win`, `alt`/`option`, teclas nomeadas e `f1` a `f24`; erro claro para tecla que não existe; recusa do atalho de emergência (cenário 11). E o corte do texto em pedaços de até `TYPE_CHUNK` (20) caracteres sem partir grafema, com `unicode-segmentation`.
- Movimento do ponteiro em passos até o alvo em `cursor_ms`, avisando o cursor por `CursorEvent::MoveTo` e conferindo a parada a cada passo.
- `drag`: `move_pointer` até a origem, `button_down`, `move_pointer` em passos ao longo de `duration_ms` com `Ctx::check_stop` a cada passo, `button_up`. Na parada ou no erro, `release_all`.
- `type`: `Ctx::check_stop` e `Desktop::type_text` uma vez por pedaço, sem área de transferência; a resposta diz quantos caracteres saíram, também quando para no meio. `key` com `repeat`: uma volta por vez, com a conferência antes de cada uma. `scroll` em linhas.
- `platform/real/input.rs` no X11: o que o layout ativo tem sai pela `xa11y`; o que falta sai por código próprio, que remapeia um keycode livre com `ChangeKeyboardMapping`, manda por XTest e devolve o mapa no fim, também no erro (guarda com `Drop`). Depois de um texto remapeado, um atalho pela `xa11y` ainda tem de funcionar. No Wayland: `unsupported` com a posição do caractere e a sugestão de `element` com `set_value`.
- Botões direito e do meio, contagem até 3, modificadoras em `held`.

**Prova:** `simulado` e `alvos`. `fake_input` cobre os cenários 9, 10, 11, 19, 23 e 26: com `slow`, a parada no meio de `type` com 5.000 caracteres, de um `drag` de 2 s e de `key` com `repeat` 100 volta `stopped` em até 200 ms e a janela simulada recebeu só parte; 50 pares de `click` e `type` enviados sem esperar chegam na ordem; com `uslayout`, `type` volta `unsupported`. `real sozinho` com `real_input`, só por pixel, com os retângulos que a janela de teste imprime: os cinco alvos, arrasto do `Volume`, rolagem da lista, `olá, mundo ✓ 日本` no campo `Nome`, um atalho depois do texto, `mods:` vazio no fim. Os testes com `target` dependem da tarefa 4: levam `integrado` no nome e rodam na tarefa 7. Sem permissão: não testado. O remapeamento do X11 só compila aqui; a primeira execução dele é no job do Ubuntu, e o relato diz isso.

---

## Tarefa 4: árvore de acessibilidade e clique pelo nome

**Papel:** dev-back. **Modelo:** sonnet. **Effort:** high. **Depende de:** 1.

**Resultado:** `tree` e `element`, e `target` funcionando de verdade em toda ferramenta que aceita. Critério 10.

**Arquivos:** `src/tools/a11y.rs`, `src/domain/outline.rs`, `src/platform/real/tree.rs`, `src/platform/real/element.rs`, `tests/fake_a11y.rs`, `tests/real_a11y.rs`.

**Entrega:**
- `tree.rs`: foto da árvore pela `xa11y`, no escopo pedido (aplicativo, janela, ou a janela em foco), com limite de profundidade e de nós. Cenário 13. Os limites e os nomes dos argumentos tomam como referência o servidor MCP da própria `xa11y` (`src/mcp/tools.rs` da 0.17.0, MIT); o que for copiado de lá entra no `NOTICE`.
- `outline.rs`: `vista N` na primeira linha; `papel "nome" = valor [estados] @x,y LxA`, retângulo convertido para pixels da vista, `fora da vista` quando for o caso, aviso de corte com a contagem.
- `element.rs`: `locate` e `perform` com as nove ações; erro da `xa11y` traduzido (`not_found`, `ambiguous` com candidatos, `unsupported`). Cenário 12.
- Conferir de saída a aposta da arquitetura: a árvore do AccessKit da janela de teste aparece para a `xa11y`. Se não aparecer num sistema, registrar em `docs/decisoes.md` e propor a saída.

**Prova:** `simulado` e `alvos`; `real sozinho` com `real_a11y` (`tree` traz `Contagem: 0`; `element` aperta `Somar`; `click` com `target`; `Duplicado` devolve `ambiguous`; `Desligado` aparece como `disabled`). Sem permissão: não testado.

---

## Tarefa 5: janelas, aplicativos, área de transferência, sessão e HTTP

**Papel:** dev-back. **Modelo:** sonnet. **Effort:** high. **Depende de:** 1.

**Resultado:** `windows`, `apps` e `clipboard`; `status` com a tabela do que cada sessão permite, a detecção de tela bloqueada e de pedido de senha na frente; HTTP local com chave e com o número da vista obrigatório. Critérios 4, 11, 12, 13, 17, 21 e 23.

**Arquivos:** `src/tools/desktop.rs`, `src/platform/real/session.rs`, `windows.rs`, `apps.rs`, `clipboard.rs`, `src/http.rs`, `tests/fake_desktop.rs`, `tests/fake_http.rs`, `tests/real_desktop.rs`.

**Entrega:**
- `windows.rs`: listar (sem a janela do cursor, pelo PID) e as sete ações, por id ou trecho do título; título com dois resultados devolve `ambiguous`.
- `apps.rs`: listar; abrir por nome ou caminho com a saída do filho descartada (cenário 14); encerrar.
- `clipboard.rs`: texto, pela `arboard`.
- `session.rs`: tipo de sessão; permissões com o caminho exato de cada sistema (os nomes dos painéis do macOS 27 são "Controle do Dispositivo e Acesso a Dados" e "Gravação do Áudio do Sistema e da Tela"; conferir); tela bloqueada nos três sistemas; `uinput` e portal no Wayland; a tabela de `Capability` igual à seção "Plataformas" da arquitetura, inclusive `type` parcial e ponteiro não lido no Wayland; sem tela (cenário 16).
- `Session::blocker`: no macOS, o dono da janela mais à frente (`SecurityAgent`, `loginwindow`), por `CGWindowListCopyWindowInfo`; no X11, a classe da janela ativa contra os agentes do polkit que têm janela própria. Chamada barata, porque roda antes de cada ação. Onde não dá para ver, `status` e a tabela dizem. Não há teste real disso; o simulado cobre a ordem (cenário 25).
- `http.rs`: `--http`, só loopback, chave em `http.key` (0600) ou `HANDPILOT_KEY`, `handpilot key`, comparação em tempo constante, `Host` e `Origin` validados, resposta JSON sem sessão, e `options.require_view` ligado. Cenário 15.

**Prova:** `simulado` e `alvos`, mais:
```
HANDPILOT_PLATFORM=fake HANDPILOT_HOME=<temporário> ./target/debug/handpilot serve --http 127.0.0.1:4321 &
curl ... sem chave -> 401; chave errada -> 401; com chave -> 200; Host de fora -> 403; Origin de fora -> 403
./target/debug/handpilot serve --http 0.0.0.0:4321; echo "saída $?"   # esperado: erro e 1
```
`fake_http` cobre o cenário 22 com dois clientes: A pede `screen`, B pede `screen` com `region`, o clique de A com a vista dele volta `invalid_argument`, o clique sem `view` também, e a janela simulada não recebe evento nenhum. O servidor é encerrado pelo PID. `real sozinho` com `real_desktop` (mover, redimensionar, minimizar e fechar a janela de teste; abrir e encerrar por `apps`; ida e volta da área de transferência). Sem permissão: não testado.

---

## Tarefa 6: cursor próprio e tecla de emergência

**Papel:** dev-front. **Modelo:** opus. **Effort:** high. **Depende de:** 1.

**Resultado:** a pessoa vê o cursor magenta andando na tela e para tudo com `Ctrl+Alt+Shift+Esc`. Critérios 18 e 22.

**Arquivos:** `src/overlay.rs`, `tests/real_overlay.rs`, `docs/evidencias/design/cursor-*.png`.

**Entrega:**
- Laço do `eframe` na thread principal, com o servidor no Tokio. Janela de 32 × 32 pontos, sem borda, transparente, sempre no topo, que não recebe foco e deixa o clique passar (`MousePassthrough`), fora da barra de tarefas e do Dock. A posição sai da unidade do desktop pelas funções de `domain/view.rs`; nenhuma conta de escala própria.
- O canto da janela fica 1 ponto abaixo e à direita do ponteiro, mas isso não é garantia (cenário 18). `click_through()` é uma constante por sistema que nasce `false` nos três: com ela falsa, o `dispatch.rs` esconde a janela durante o clique e o arrasto. `HANDPILOT_OVERLAY_TRUST=1` força `true` para o `real_overlay` provar que o clique atravessa com a janela sob o ponteiro. A constante só vira `true` num sistema depois dessa prova (aqui, se houver permissão; no CI, pela tarefa 9).
- Desenha o polígono de `domain/cursor.rs`. Deslize entre posições em `cursor_ms`, sem redesenhar quando parado. `Hide`/`Show` para `cursor: false` e para o clique.
- Onde a transparência não existir (X11 sem compositor, ou falha medida no Windows): marcador quadrado magenta de 12 pontos com borda branca, escolhido sozinho. Registrar em `docs/decisoes.md` o que foi visto em cada sistema.
- `global-hotkey` registrado na thread principal. A tecla chama só `stop::trigger`: apertar de novo continua parado, e nada no `overlay.rs` chama `stop::resume`. `--stop-key` muda o atalho; atalho ocupado vira aviso em `status`.
- Sem tela, no Wayland ou com `--no-overlay`: `available()` devolve `false` com o motivo, o servidor segue e o cursor vai na imagem.
- `HANDPILOT_OVERLAY_SHOT=<arquivo>`: grava o primeiro quadro da própria janela (captura do `eframe`, que não depende de Gravação de Tela) e sai. Serve ao teste e à evidência.

**Prova:**
```
CARGO_BUILD_JOBS=2 vez pesado 3 cargo test -p handpilot overlay
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check -p handpilot --target x86_64-pc-windows-msvc
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check -p handpilot --target x86_64-unknown-linux-gnu
vez tela 1 env HANDPILOT_PLATFORM=fake HANDPILOT_OVERLAY_SHOT=docs/evidencias/design/cursor-mac.png ./target/debug/handpilot serve
vez tela 1 env HANDPILOT_E2E=1 cargo test -p handpilot --test real_overlay -- --ignored --test-threads=1
```
Esperado: unidade verde (interpolação do deslize, posição da janela a 100%, 150% e 2x, leitura do atalho, dois disparos da tecla continuam parados). O quadro gravado mostra a seta magenta com contorno branco sobre fundo transparente; olhar a imagem. `real_overlay` (pixels magenta na captura do monitor, clique que atravessa com a janela sob o ponteiro, foco que não muda, tecla que para e não retoma) depende de permissão: sem ela, não testado. Com a tela bloqueada, o quadro também fica como não testado.

---

## Tarefa 7: integração, README, validação local e CI completo

**Papel:** staff. **Modelo:** opus. **Effort:** high. **Depende de:** 2, 3, 4, 5, 6.

**Resultado:** a `main` com as cinco tarefas integradas, sem `not_implemented`, os testes que dependiam de mais de uma tarefa rodando, um exemplo que qualquer pessoa roda, o README, a primeira versão de `docs/validacao.md` e o CI completo.

**Arquivos:** `examples/run.rs`, `examples/tarefa.json`, `tests/fake_all.rs`, `README.md`, `README.en.md`, `docs/validacao.md`, `docs/decisoes.md`, `.github/workflows/ci.yml`.

**Entrega:**
- Integração em sequência (`t2` a `t6`), com `simulado` depois de cada uma; conferência dos commits em arquivo congelado.
- `tests/fake_all.rs`: chama as 15 ferramentas e falha se alguma responder `not_implemented`; confere os critérios 3, 7, 15, 16, 17, 18, 19 e 20 de ponta a ponta no simulado. O cenário 21 inteiro: `batch` com `type`, `element set_value` e `clipboard set`, um erro de digitação com `uslayout` e um `tree` com o campo `Nome` preenchido, e nenhum dos textos aparece em `actions.jsonl`.
- A suíte `real` inteira, agora sem `--skip integrado`, se `doctor` sair com 0.
- `examples/run.rs`: cliente pequeno com a `rmcp`. Abre `handpilot`, executa as chamadas de `examples/tarefa.json` e grava numa pasta as imagens numeradas e `sessao.json` (chamada, argumentos, texto da resposta, duração). É o que o README manda rodar, o que alimenta a página e o que a tarefa 9 usa para gravar.
- `README.md`: o que é, o aviso de que o agente recebe o computador, instalar, registrar (Claude Code e bloco `mcpServers`), experimentar sem permissão (`HANDPILOT_PLATFORM=fake`), permissões por sistema, as 15 ferramentas, tecla de emergência e registro, HTTP, a tabela "Plataformas" e limites conhecidos. `README.en.md` curto. O README diz, sem esconder: que a `xa11y` já traz um servidor MCP (`xa11y mcp`) e o que este projeto tem a mais; que um agente com terminal consegue rodar `handpilot resume`; que no Wayland `type` só escreve o que o layout tem e que o portal grava a captura na pasta de imagens antes de ela ser apagada; que a escala diferente de 100% no Windows não foi testada. Na tabela, nenhuma linha diz "provada" antes de um job verde: até lá, "não testado".
- `docs/validacao.md`: os 26 critérios, cada um com comando, saída resumida e estado (passou, passou só no simulado, não testado).
- `ci.yml` completo, sobre o da tarefa 1: na matriz `real`, o MCP Inspector (`npx @modelcontextprotocol/inspector@2.20.0 --cli`, com Node 24) listando e chamando ferramentas por stdio e por HTTP; job `evidencia`, que roda `examples/run` na janela de teste, monta o vídeo com `ffmpeg` e guarda imagens, vídeo, `sessao.json` e o executável de cada sistema como artefato; job `wayland` (Sway sem tela, só `tree` e `element`) com `continue-on-error`.

**Prova:**
```
CARGO_BUILD_JOBS=2 vez pesado 3 cargo test -p handpilot --no-default-features
CARGO_BUILD_JOBS=2 vez pesado 3 cargo build --workspace --release
CARGO_BUILD_JOBS=2 vez pesado 3 cargo clippy --workspace --all-targets -- -D warnings
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check --workspace --target x86_64-pc-windows-msvc
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check --workspace --target x86_64-unknown-linux-gnu
HANDPILOT_PLATFORM=fake cargo run --release --example run -- examples/tarefa.json <temporário>
ruby -ryaml -e 'YAML.load_file(ARGV[0])' .github/workflows/ci.yml
grep -rn "not_implemented" src/ | grep -v error.rs    # esperado: nada
git grep -n -E "/Users/|/home/[a-z]" -- . ':!docs/plano.md'    # esperado: nada
```
A suíte `real` inteira roda se `doctor` sair com 0; senão, fica não testada e o README diz isso no topo. O CI não roda aqui: o relato diz que o workflow foi lido e validado como YAML, não executado.

---

## Tarefa 8: página, licença e comunidade

**Papel:** dev-front. **Modelo:** opus. **Effort:** high. **Depende de:** 7.

**Resultado:** `site/` na direção visual da arquitetura e o repositório pronto para ser publicado. Critério 26.

**Arquivos:** `site/index.html`, `site/style.css`, `site/palco.js`, `site/fonts/` (WOFF2 e licenças), `site/data/sessao.json`, `site/media/`, `LICENSE` (Apache-2.0), `NOTICE`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `.github/ISSUE_TEMPLATE/`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/workflows/pages.yml`, `docs/primeiras-tarefas.md`, `docs/evidencias/design/`.

**Entrega:**
- Página conforme "Direção visual": o palco com o cursor e as chamadas em sincronia, a partir de `site/data/sessao.json` (gerado pelo `examples/run` da tarefa 7, contra o simulado; a tarefa 9 troca pela sessão real). Skill `front-end-design-system`. Tokens, Unbounded e Geist Mono dos pacotes `@fontsource-variable` com versão presa. AA, teclado, `prefers-reduced-motion`, legível sem JavaScript. Onde a mídia real ainda não existe, a seção 6 fica fora da página; nada de imagem montada. A matriz de plataformas da página só marca como provado o que o README marca.
- `pages.yml` com `upload-pages-artifact` e `deploy-pages` em jobs separados (`needs`), como manda o programa.
- `SECURITY.md` diz o que o projeto é (controle total do desktop por um agente), o que conta como falha (escapar de `--read-only`, passar pela parada sem `handpilot resume`, HTTP alcançado de fora, clique aceito com vista vencida no HTTP, chave ou texto digitado no registro) e o que não conta (um agente com terminal rodar `handpilot resume`).
- `NOTICE` cita a `xa11y` (MIT) e o que foi tomado do servidor MCP dela como referência.
- `docs/primeiras-tarefas.md` com tarefas pequenas e reais (por exemplo: imagem na área de transferência, portal no Wayland, conferir o Windows a 150%, pacote Homebrew).

**Prova:**
```
python3 -m http.server 4322 --bind 127.0.0.1 -d site &   # encerrar pelo PID
# abrir em navegador sem janela em 375, 768 e 1440 px, claro e escuro; guardar em docs/evidencias/design/ e olhar cada imagem
ruby -ryaml -e 'YAML.load_file(ARGV[0])' .github/workflows/pages.yml
git grep -n -E "/Users/|/home/[a-z]" -- site .github *.md    # esperado: nada
```
Conferir a página pelos sete itens do padrão de design do programa: produto na primeira dobra, ideia que só serve a este projeto, sem rolagem horizontal, sem texto cortado, contraste AA, foco visível.

---

## Tarefa 9: QA local, rodadas de CI e mídia real

**Papel:** qa. **Modelo:** opus. **Effort:** high. **Depende de:** 8.

**Resultado:** o produto usado por alguém de fora, cada critério conferido e, com o repositório publicado, o CI lido e corrigido por sistema até cada linha da tabela de plataformas dizer a verdade: "provada" com job verde, ou "não testado" com o motivo. A página ganha print e vídeo do produto rodando de verdade na janela de teste.

**Arquivos:** `qa/roteiro.md`, `qa/gravar.sh`, `docs/validacao.md`, `docs/decisoes.md`, `README.md`, `site/media/*.png`, `site/media/demo.mp4`, `site/data/sessao.json`, `docs/evidencias/`; na parte B, os arquivos de `src/platform/real/`, `src/overlay.rs`, `tests/real_*.rs` e `.github/workflows/ci.yml` que a correção pedir.

**Parte A, sempre: QA local.** Feita antes de qualquer correção, e anotada em `docs/validacao.md`.
1. Numa pasta temporária fora do repositório, seguir só o README: compilar, rodar `handpilot doctor`, registrar num cliente MCP e listar as ferramentas. Anotar onde o README falha.
2. Rodar a suíte simulada e os comandos de HTTP, parada e registro; conferir os critérios que não dependem de janela. Tentar quebrar o que a revisão do plano apontou: texto de lote no registro, vista vencida no HTTP, tecla duas vezes, parada no meio de texto longo.

**Parte B, só com o repositório publicado: rodadas de CI.** O time não faz push: cada rodada depende de o dono publicar de novo, e esta tarefa só lê o resultado.
3. Ler a última execução de cada sistema (`gh run view --log-failed`). O primeiro passo a olhar no macOS é a saída do `doctor-macos`.
4. Corrigir por sistema, em commits pequenos, um assunto por commit. Provar aqui o que der (`simulado`, `alvos`) e listar no relato o que espera a próxima publicação.
5. Repetir, no máximo **3 rodadas por sistema**. Com a suíte real verde num sistema: marcar "provada" na tabela do README e em `docs/validacao.md`, com o endereço da execução; se o `real_overlay` passou ali, ligar `click_through()` para aquele sistema. O que não fechar em 3 rodadas fica "não testado" no README, com o motivo e a última saída em `docs/decisoes.md`.
6. Correção que mude o contrato (trait, ferramentas, códigos de erro) não é improvisada aqui: volta como bloqueio, com a evidência.

**Parte C: mídia real.**
7. Se `doctor` sair com 0 neste Mac e a tela estiver livre: `vez tela 1 sh qa/gravar.sh`. O script abre a janela de teste, roda `examples/run` com `examples/tarefa.json` pedindo `screen` só da janela de teste, monta o vídeo com `ffmpeg` a partir das imagens devolvidas pelo próprio produto e fecha tudo pelo PID. Nunca `screencapture` nem gravação da tela inteira.
8. Se não: buscar o artefato `evidencia` do CI (`gh run download`), se o repositório já existir. É gravação real, feita pelo produto no executor.
9. Olhar quadro a quadro antes de copiar para `site/media/`: só a janela de teste, nenhum dado pessoal. Trocar `site/data/sessao.json` pela sessão real e ligar a seção 6 da página.
10. Fechar `docs/validacao.md`: os 26 critérios com evidência e estado; lista do que ficou não testado e por quê.

**Prova:**
```
sh qa/gravar.sh <temporário>             # ou: gh run download --name evidencia-<sistema>
ffprobe -v error -show_entries stream=codec_name,width,height,nb_frames site/media/demo.mp4
gh run list --limit 5                    # parte B: o estado de cada sistema, colado no relato
git grep -n -E "/Users/|/home/[a-z]" -- docs site qa ':!docs/plano.md'    # esperado: nada
```
Se não houver permissão neste Mac nem repositório publicado, a tarefa entrega a parte A, para aí e relata o bloqueio. Não usa imagem montada, a página fica sem a seção de mídia e a tabela de plataformas inteira continua "não testado".

---

## Pendências do dono

1. **Liberar Gravação de Tela** para o programa que roda os agentes e deixar a tela desbloqueada enquanto as suítes `real_*` e a gravação rodam. Sem isso, nada com janela é provado neste Mac. Se o `doctor` também falhar no executor do GitHub, é a única prova possível no macOS.
2. **Publicar o repositório** (`programa/bin/publicar`), e publicar de novo depois de cada rodada de correção da tarefa 9 (até três por sistema). O CI é a única prova no Windows e no Linux, e a fonte do print e do vídeo se o item 1 não acontecer.
3. **Assinatura** dos executáveis (macOS e Windows) e distribuição em registro: fora da v1, dependem de conta e certificado.
