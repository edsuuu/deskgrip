# Handpilot v1: plano de implementação

> **Para quem executa:** tarefa por tarefa, com teste primeiro (`superpowers:subagent-driven-development` ou `superpowers:executing-plans`). Antes de começar, leia `../programa/pedidos/handpilot.md`, `docs/objetivo.md` e `docs/arquitetura.md`. Os nomes, assinaturas e valores da seção "Contrato" da arquitetura valem como contrato. O pedido do dono vale mais que este plano.

**Objetivo:** um servidor MCP em Rust, um executável por sistema, que deixa qualquer IA ver e operar o computador no macOS, no Windows e no Linux, sem trava inventada, com tela nova em toda ação, lote, cursor próprio, tecla de emergência e registro local.

**Arquitetura:** `rmcp` atende stdio e HTTP local com chave; `dispatch.rs` serializa as chamadas e devolve a tela nova; `tools/` e `domain/` guardam as regras; `platform/` é a única fronteira com o sistema, com um desktop real (sobre a `xa11y`) e um simulado; `overlay.rs` desenha o cursor e escuta a tecla de emergência.

**Stack:** Rust 1.97 (edição 2024). `rmcp` 3.17.0, `tokio` 1.55.0, `axum` 0.8.9, `xa11y` 0.17.0, `arboard` 3.7.0, `image` 0.25.10, `eframe`/`egui` 0.38.1 (`glow` e `wgpu`, com AccessKit), `global-hotkey` 0.11.0, `serde`/`serde_json`; por sistema, `objc2-core-graphics` 0.3.2, `windows` 0.101.0 e `x11rb` 0.14.0. Página em HTML, CSS e JavaScript sem build. CI no GitHub Actions (`macos-26`, `windows-latest`, `ubuntu-24.04`).

## Fluxo

A tarefa 1 entrega o fio inteiro e o contrato. Com o contrato fechado, as tarefas 2 a 6 rodam em paralelo, cada uma na própria worktree e dona dos próprios arquivos. A 7 integra as cinco, prova que não sobrou nada por fazer e escreve o README. A 8 faz a página, a licença, os arquivos de comunidade e o CI. A 9 usa o produto como um estranho e grava os prints e o vídeo.

```
1 ──┬── 2 ──┐
    ├── 3 ──┤
    ├── 4 ──┼── 7 ── 8 ── 9
    ├── 5 ──┤
    └── 6 ──┘
```

Resultado esperado: os 26 critérios de `docs/objetivo.md` com evidência em `docs/validacao.md`, cada um marcado como passou, passou só no simulado, ou não testado.

## O que este Mac prova e o que não prova

Medido em 23/12/2026: Acessibilidade liberada, **Gravação de Tela negada**, e a tela pode estar bloqueada. Sem Gravação de Tela não há captura e, no macOS 26 em diante, nem leitura de janelas pela acessibilidade. Não se contorna.

- **Prova local, sempre exigida:** testes de unidade, suíte `fake_*` (o binário de verdade, com cliente MCP de verdade, contra o desktop simulado), `cargo check` para os três alvos, `handpilot doctor` mostrando o que falta.
- **Prova real:** suíte `real_*`, contra a janela de teste. Roda neste Mac só se `handpilot doctor` sair com 0; senão, roda no CI depois que o repositório for publicado. Enquanto não rodar, o relato da tarefa e o `docs/validacao.md` dizem **não testado**. Um teste `real_*` sem permissão falha com o motivo; nunca passa em silêncio.

## Regras para todas as tarefas

- Código, nomes, códigos de erro e descrição das ferramentas em inglês. Mensagens de erro, documentação e README em português.
- `unsafe` e chamada ao sistema só em `src/platform/real/` e `src/overlay.rs`. `src/domain/` não depende de `platform/`, disco, rede nem relógio do sistema.
- Dependência nova só as da arquitetura, com versão exata e `Cargo.lock` versionado. A tarefa 1 declara todas; as paralelas não tocam em `Cargo.toml` nem em `Cargo.lock`.
- Teste de unidade no próprio arquivo (`#[cfg(test)]`). Teste de ponta a ponta em `tests/`, um arquivo por tarefa.
- Agir não repete. Erro do sistema nunca vira sucesso. Nenhuma trava que o pedido não tenha.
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
- Congelados depois da tarefa 1: `Cargo.toml`, `Cargo.lock`, `src/main.rs`, `src/lib.rs`, `src/error.rs`, `src/state.rs`, `src/stop.rs`, `src/log.rs`, `src/mcp.rs`, `src/dispatch.rs`, `src/tools/mod.rs`, `src/tools/status.rs`, `src/domain/view.rs`, `src/domain/cursor.rs`, `src/platform/mod.rs`, `src/platform/fake.rs`, `src/platform/real/mod.rs`, `tests/common/` e `fixture/`. Se uma tarefa paralela precisar mexer em um deles, faz um commit separado só com essa mudança e descreve no relato, para a tarefa 7 conferir.
- A tarefa 7 integra na `main`, em sequência: `t2`, `t3`, `t4`, `t5`, `t6`, com `git merge --no-ff` e a prova local depois de cada uma.

### Comandos

| Nome neste plano | Comando |
|---|---|
| estilo | `cargo fmt --all --check` e `cargo clippy -p handpilot --no-default-features --all-targets -- -D warnings` |
| simulado | `cargo test -p handpilot --no-default-features` (unidade e `fake_*`; não abre janela) |
| alvos | `cargo check -p handpilot --no-default-features --tests --target x86_64-pc-windows-msvc` e o mesmo com `x86_64-unknown-linux-gnu` |
| completo | `cargo build --workspace --release` e `cargo clippy --workspace --all-targets -- -D warnings` (com `overlay` e a janela de teste) |
| real | `HANDPILOT_E2E=1 cargo test -p handpilot --test <arquivo> -- --ignored --test-threads=1` |

Todos com `CARGO_BUILD_JOBS=2 vez pesado 3` na frente; `real` também com `vez tela 1`.

## Cenários que a especificação não cobre sozinha

Cada um tem teste na tarefa dona.

1. **Escala.** Pixel para ponto com 2x, 1,5x, imagem reduzida e monitor à esquerda do principal (origem negativa). Tarefa 1.
2. **Arquivo `STOP` de uma sessão anterior.** O servidor nasce parado, e `status` e `doctor` dizem isso com o comando para retomar. Tarefa 1.
3. **`screen` dentro de um lote.** Muda a vista para os passos seguintes; a imagem final usa a vista nova. Tarefa 1.
4. **Elemento fora da vista.** `click` com `target` cujo retângulo cai fora da imagem atual responde `not_found` explicando, sem clicar. Tarefa 1.
5. **Dois servidores gravando o registro.** Cada linha sai em uma escrita só, em modo de acréscimo. Tarefa 1.
6. **Saída da janela de teste com acento no Windows.** Os eventos saem em UTF-8, byte a byte. Tarefa 1.
7. **Janela coberta.** `screen` com `window` mostra o retângulo como está na tela e avisa que a janela pode estar coberta; não muda o foco, porque ver não age. Tarefa 2.
8. **Dois monitores com escalas diferentes.** Cada vista usa a escala do monitor dela. Tarefa 2.
9. **Modificadora presa.** Erro no meio de um atalho, ou parada no meio de um arrasto: `release_all` solta tudo. A janela de teste mostra `mods:` vazio depois. Tarefa 3.
10. **Texto difícil.** Emoji fora do plano básico, acento composto e quebra de linha em `type`. Tarefa 3.
11. **Atalho de emergência mandado pelo agente.** `key` recusa com `invalid_argument`. Tarefa 3.
12. **Seletor que casa dois elementos.** `ambiguous` com os candidatos; nada é apertado. Tarefa 4.
13. **Árvore que muda durante a leitura.** Ramo que sumiu fica de fora; a leitura não falha por isso. Tarefa 4.
14. **Aplicativo aberto por `apps open` que imprime.** A saída dele não pode ir para a saída padrão do servidor, que é o protocolo. Tarefa 5.
15. **Porta do HTTP ocupada, ou endereço que não é de loopback.** Erro claro e saída com 1. Tarefa 5.
16. **Sem tela nenhuma** (SSH, executor sem Xvfb). `status` responde; o que precisa de tela responde `unsupported`. Tarefa 5.
17. **A janela do cursor na lista de janelas.** Não aparece em `windows list`. Tarefa 5 filtra pelo PID; tarefa 6 confere.
18. **A janela do cursor debaixo do ponteiro.** O canto dela fica 1 ponto abaixo e à direita: um clique nunca cai nela. Tarefa 6.

---

## Tarefa 1: fio de ponta a ponta, contrato e janela de teste

**Papel:** dev-back. **Modelo:** opus. **Effort:** high. **Depende de:** nada.

**Resultado:** um cliente MCP de verdade abre `handpilot`, lista as 15 ferramentas, chama `screen`, clica num pixel da imagem e recebe a imagem nova na mesma resposta, com o cursor desenhado. No desktop simulado isso passa aqui; contra a janela de teste, o mesmo teste existe e roda onde houver permissão. Todo o contrato compila; o que é de tarefa posterior devolve `not_implemented`.

**Arquivos (criar):**
- `Cargo.toml` (workspace, todas as dependências, recurso `overlay` padrão), `Cargo.lock`, `rust-toolchain.toml`, `.gitignore` (`target/`, `.worktrees/`, `site/media/tmp/`)
- `src/main.rs`, `lib.rs`, `error.rs`, `state.rs`, `stop.rs`, `log.rs`, `mcp.rs`, `dispatch.rs`
- `src/tools/mod.rs`, `status.rs`, `screen.rs`, `input.rs`, `a11y.rs`, `desktop.rs`
- `src/domain/view.rs`, `cursor.rs`, `frame.rs`, `keys.rs`, `wait.rs`, `outline.rs`
- `src/platform/mod.rs`, `fake.rs`, `real/mod.rs`, `session.rs`, `monitors.rs`, `capture.rs`, `input.rs`, `tree.rs`, `element.rs`, `windows.rs`, `apps.rs`, `clipboard.rs`
- `src/overlay.rs` (só o esqueleto: `run(events)` que espera o fim, e `available() -> false`)
- `src/http.rs` (esqueleto: `serve` devolve `not_implemented`)
- `fixture/Cargo.toml`, `fixture/src/main.rs`
- `tests/common/mod.rs`, `tests/fake_thread.rs`, `tests/real_thread.rs`

**Produz (o que as outras tarefas usam):**
- Tudo da seção "Contrato" de `docs/arquitetura.md`, com os nomes exatos: tipos, trait `Desktop`, `View`, códigos de erro, tabela das 15 ferramentas com esquema JSON e descrição (com a frase de "texto é dado" nas quatro que devolvem conteúdo), linha de comando e ambiente.
- `mcp.rs`: `ServerHandler` da `rmcp` com `list_tools`, `call_tool`, nome `handpilot` e versão do pacote em `with_server_info`, instruções do servidor.
- `dispatch.rs`: `Dispatcher { desktop: Box<dyn Desktop>, view: View, stop, log, options }` atrás de um `Mutex`, chamado em `spawn_blocking`. Ordem: argumentos, parada, só leitura, bloqueio, ferramenta, parada, espera `settle_ms`, captura da vista, cursor, codificação, registro. `batch` (até 50 passos, sem aninhar, para no primeiro erro, uma imagem no fim). `Ctx::point(args)`: `x`/`y` pela vista, ou `target` por `Desktop::locate` (zero: `not_found`; mais de um: `ambiguous`; sem retângulo: `unsupported`; fora da vista: `not_found`).
- `stop.rs`: `is_set`, `trigger`, `resume`; marca em memória mais arquivo `STOP`. `handpilot stop` e `handpilot resume`.
- `log.rs`: JSONL com hora em RFC 3339 UTC, redação de `type.text`, `element.value` e `clipboard.text`, 0600, rotação em 10 MB, uma escrita por linha.
- `domain/view.rs` e `domain/cursor.rs` completos e testados (o polígono da arquitetura; desenho com contorno branco).
- `domain/frame.rs` com redução e JPEG; `tools/screen.rs` com `screen` do monitor principal e `max_edge`; `tools/input.rs` com `click` por `x`/`y`. O resto desses arquivos fica para as tarefas 2 e 3.
- `RealDesktop`: `session` (sistema, sessão, as duas permissões do macOS com o caminho), `monitors` (só o principal), `capture`, `pointer`, `move_pointer`, `click`, pela `xa11y`. Tradução do erro da `xa11y` para os códigos em `real/mod.rs`.
- `FakeDesktop` completo: 1280 × 800, a janela simulada com os mesmos elementos e nomes da janela de teste, lista de eventos recebidos, relógio para o rótulo atrasado, e `HANDPILOT_FAKE=locked,noperm,scale2,two_monitors`.
- `handpilot doctor`: mesma informação de `status`, em texto; sai com 0 só com ver e agir liberados.
- `fixture/`: a janela completa da seção "Janela de teste" da arquitetura, com `--renderer glow|wgpu`. Ao abrir e a cada mudança de layout imprime `fixture: rect <nome> X Y L A` em pontos do desktop, para o teste achar os alvos sem depender da árvore.
- `tests/common/`: sobe `handpilot` como processo filho e fala com ele pelo cliente da `rmcp`; sobe a janela de teste e lê os eventos dela; encerra os dois pelo PID no `Drop`; pasta de estado em temporário próprio (`HANDPILOT_HOME`).

**Conferir de saída, porque são apostas da arquitetura:** `eframe` com `wgpu` compila para os três alvos; o recurso `overlay` desligado tira `eframe` e `global-hotkey` da árvore (`cargo tree -p handpilot --no-default-features`).

**Prova:**
```
CARGO_BUILD_JOBS=2 vez pesado 3 cargo test -p handpilot --no-default-features
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check -p handpilot --no-default-features --tests --target x86_64-pc-windows-msvc
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check -p handpilot --no-default-features --tests --target x86_64-unknown-linux-gnu
CARGO_BUILD_JOBS=2 vez pesado 3 cargo build --workspace --release
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check --workspace --target x86_64-pc-windows-msvc
./target/release/handpilot doctor; echo "saída $?"
vez tela 1 env HANDPILOT_E2E=1 cargo test -p handpilot --test real_thread -- --ignored --test-threads=1
```
Esperado: os cinco primeiros verdes. `fake_thread` cobre os dois ciclos do protocolo, as 15 ferramentas na lista, `screen`, `click` com imagem na resposta, `batch` de cinco cliques com uma imagem, parada pelo arquivo, registro sem texto digitado, e os cenários 1 a 6. `doctor` neste Mac sai com 1 e mostra o caminho da Gravação de Tela. `real_thread` passa se houver permissão; sem ela, falha com `permission_denied` e a tarefa relata como não testado.

---

## Tarefa 2: ver a tela e esperar

**Papel:** dev-back. **Modelo:** sonnet. **Effort:** high. **Depende de:** 1.

**Resultado:** `screen` completo (monitor escolhido, janela, região, escala, JPEG e PNG, com e sem cursor) e `wait` nos seis modos. Critérios 5, 14 e a parte de imagem do 6 e do 22.

**Arquivos:** `src/tools/screen.rs`, `src/domain/frame.rs`, `src/domain/wait.rs`, `src/platform/real/capture.rs`, `src/platform/real/monitors.rs`, `tests/fake_screen.rs`, `tests/real_screen.rs`.

**Entrega:**
- `monitors.rs` por sistema: CoreGraphics, `EnumDisplayMonitors`, RandR; no Wayland, um monitor só. Área em pontos do desktop e escala.
- `screen`: `monitor`, `window` (retângulo vindo de `Desktop::windows`), `region` em pixels da última imagem (aproximar), `max_edge`, `format`, `cursor`. A resposta traz `imagem LxA = desktop X,Y LxA` e define a vista. Cenários 7 e 8.
- `frame.rs`: PNG, e diferença entre duas imagens reduzidas, com limiar (o botão de ajuste fica em constante nomeada).
- `wait`: `change`, `stable` (duas leituras iguais seguidas), `text` e `element` (por `locate`/`tree`), `gone`, `ms`; prazo, passo de 100 ms, parada de emergência conferida a cada volta; relógio injetado para o teste.

**Prova:** `simulado` e `alvos`; `real` com `real_screen` (monitor, janela e região da janela de teste; `wait` pelo rótulo `Cheguei`). Sem permissão: não testado.

---

## Tarefa 3: mouse e teclado

**Papel:** dev-back. **Modelo:** sonnet. **Effort:** medium. **Depende de:** 1.

**Resultado:** `click` completo, `move`, `drag`, `scroll`, `type` e `key`, por pixel ou por `target`. Critérios 6, 8 e 9.

**Arquivos:** `src/tools/input.rs`, `src/domain/keys.rs`, `src/platform/real/input.rs`, `tests/fake_input.rs`, `tests/real_input.rs`.

**Entrega:**
- `keys.rs`: `ctrl+shift+t`, `cmd`/`super`/`win`, `alt`/`option`, teclas nomeadas e `f1` a `f24`; erro claro para tecla que não existe; recusa do atalho de emergência (cenário 11).
- Movimento do ponteiro em passos até o alvo em `cursor_ms`, avisando o cursor por `CursorEvent::MoveTo` e conferindo a parada a cada passo.
- `drag` com duração; `scroll` em linhas; `type` em Unicode sem área de transferência; `release_all` no erro e na parada (cenários 9 e 10).
- Botões direito e do meio, contagem até 3, modificadoras em `held`.

**Prova:** `simulado` e `alvos`; `real` com `real_input` (os cinco alvos, arrasto do `Volume`, rolagem da lista, texto com acento e emoji, `mods:` vazio no fim). Sem permissão: não testado.

---

## Tarefa 4: árvore de acessibilidade e clique pelo nome

**Papel:** dev-back. **Modelo:** sonnet. **Effort:** high. **Depende de:** 1.

**Resultado:** `tree` e `element`, e `target` funcionando de verdade em toda ferramenta que aceita. Critério 10.

**Arquivos:** `src/tools/a11y.rs`, `src/domain/outline.rs`, `src/platform/real/tree.rs`, `src/platform/real/element.rs`, `tests/fake_a11y.rs`, `tests/real_a11y.rs`.

**Entrega:**
- `tree.rs`: foto da árvore pela `xa11y`, no escopo pedido (aplicativo, janela, ou a janela em foco), com limite de profundidade e de nós. Cenário 13.
- `outline.rs`: `papel "nome" = valor [estados] @x,y LxA`, retângulo convertido para pixels da vista, `fora da vista` quando for o caso, aviso de corte com a contagem.
- `element.rs`: `locate` e `perform` com as nove ações; erro da `xa11y` traduzido (`not_found`, `ambiguous` com candidatos, `unsupported`). Cenário 12.
- Conferir de saída a aposta da arquitetura: a árvore do AccessKit da janela de teste aparece para a `xa11y`. Se não aparecer num sistema, registrar em `docs/decisoes.md` e propor a saída.

**Prova:** `simulado` e `alvos`; `real` com `real_a11y` (`tree` traz `Contagem: 0`; `element` aperta `Somar`; `click` com `target`; `Duplicado` devolve `ambiguous`; `Desligado` aparece como `disabled`). Sem permissão: não testado.

---

## Tarefa 5: janelas, aplicativos, área de transferência, sessão e HTTP

**Papel:** dev-back. **Modelo:** sonnet. **Effort:** high. **Depende de:** 1.

**Resultado:** `windows`, `apps` e `clipboard`; `status` com a tabela do que cada sessão permite e a detecção de tela bloqueada; HTTP local com chave. Critérios 4, 11, 12, 13, 17, 21 e 23.

**Arquivos:** `src/tools/desktop.rs`, `src/platform/real/session.rs`, `windows.rs`, `apps.rs`, `clipboard.rs`, `src/http.rs`, `tests/fake_desktop.rs`, `tests/fake_http.rs`, `tests/real_desktop.rs`.

**Entrega:**
- `windows.rs`: listar (sem a janela do cursor, pelo PID) e as sete ações, por id ou trecho do título; título com dois resultados devolve `ambiguous`.
- `apps.rs`: listar; abrir por nome ou caminho com a saída do filho descartada (cenário 14); encerrar.
- `clipboard.rs`: texto, pela `arboard`.
- `session.rs`: tipo de sessão; permissões com o caminho exato de cada sistema (os nomes dos painéis do macOS 27 são "Controle do Dispositivo e Acesso a Dados" e "Gravação do Áudio do Sistema e da Tela"; conferir); tela bloqueada nos três sistemas; `uinput` e portal no Wayland; a tabela de `Capability` igual à seção "Plataformas" da arquitetura; sem tela (cenário 16).
- `http.rs`: `--http`, só loopback, chave em `http.key` (0600) ou `HANDPILOT_KEY`, `handpilot key`, comparação em tempo constante, `Host` e `Origin` validados, resposta JSON sem sessão. Cenário 15.

**Prova:** `simulado` e `alvos`, mais:
```
HANDPILOT_PLATFORM=fake HANDPILOT_HOME=<temporário> ./target/debug/handpilot serve --http 127.0.0.1:4321 &
curl ... sem chave -> 401; chave errada -> 401; com chave -> 200; Host de fora -> 403; Origin de fora -> 403
./target/debug/handpilot serve --http 0.0.0.0:4321; echo "saída $?"   # esperado: erro e 1
```
O servidor é encerrado pelo PID. `real` com `real_desktop` (mover, redimensionar, minimizar e fechar a janela de teste; abrir e encerrar por `apps`; ida e volta da área de transferência). Sem permissão: não testado.

---

## Tarefa 6: cursor próprio e tecla de emergência

**Papel:** dev-front. **Modelo:** opus. **Effort:** high. **Depende de:** 1.

**Resultado:** a pessoa vê o cursor magenta andando na tela e para tudo com `Ctrl+Alt+Shift+Esc`. Critérios 18 e 22.

**Arquivos:** `src/overlay.rs`, `tests/real_overlay.rs`, `docs/evidencias/design/cursor-*.png`.

**Entrega:**
- Laço do `eframe` na thread principal, com o servidor no Tokio. Janela de 32 × 32 pontos, sem borda, transparente, sempre no topo, que não recebe clique nem foco, fora da barra de tarefas e do Dock. O canto dela fica 1 ponto abaixo e à direita do ponteiro (cenário 18).
- Desenha o polígono de `domain/cursor.rs`. Deslize entre posições em `cursor_ms`, sem redesenhar quando parado. `Hide`/`Show` para `cursor: false`.
- Onde a transparência não existir (X11 sem compositor, ou falha medida no Windows): marcador quadrado magenta de 12 pontos com borda branca, escolhido sozinho ou por `--renderer`. Registrar em `docs/decisoes.md` o que foi visto em cada sistema.
- `global-hotkey` registrado na thread principal; a tecla alterna `stop::trigger` e `stop::resume`; `--stop-key` muda o atalho; atalho ocupado vira aviso em `status`.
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
Esperado: unidade verde (interpolação do deslize, posição da janela, leitura do atalho). O quadro gravado mostra a seta magenta com contorno branco sobre fundo transparente; olhar a imagem. `real_overlay` (pixels magenta na captura do monitor, clique que atravessa, foco que não muda, tecla que para) depende de permissão: sem ela, não testado. Com a tela bloqueada, o quadro também fica como não testado.

---

## Tarefa 7: integração, README e validação local

**Papel:** staff. **Modelo:** sonnet. **Effort:** high. **Depende de:** 2, 3, 4, 5, 6.

**Resultado:** a `main` com as cinco tarefas integradas, sem `not_implemented`, um exemplo que qualquer pessoa roda, o README e a primeira versão de `docs/validacao.md`.

**Arquivos:** `examples/run.rs`, `examples/tarefa.json`, `tests/fake_all.rs`, `README.md`, `README.en.md`, `docs/validacao.md`, `docs/decisoes.md`.

**Entrega:**
- Integração em sequência (`t2` a `t6`), com `simulado` depois de cada uma; conferência dos commits em arquivo congelado.
- `tests/fake_all.rs`: chama as 15 ferramentas e falha se alguma responder `not_implemented`; confere os critérios 3, 7, 15, 16, 17, 18, 19 e 20 de ponta a ponta no simulado.
- `examples/run.rs`: cliente pequeno com a `rmcp`. Abre `handpilot`, executa as chamadas de `examples/tarefa.json` e grava numa pasta as imagens numeradas e `sessao.json` (chamada, argumentos, texto da resposta, duração). É o que o README manda rodar, o que alimenta a página e o que a tarefa 9 usa para gravar.
- `README.md`: o que é, o aviso de que o agente recebe o computador, instalar, registrar (Claude Code e bloco `mcpServers`), experimentar sem permissão (`HANDPILOT_PLATFORM=fake`), permissões por sistema, as 15 ferramentas, tecla de emergência e registro, HTTP, a tabela "Plataformas" com o que foi provado, limites conhecidos. `README.en.md` curto.
- `docs/validacao.md`: os 26 critérios, cada um com comando, saída resumida e estado (passou, passou só no simulado, não testado).

**Prova:**
```
CARGO_BUILD_JOBS=2 vez pesado 3 cargo test -p handpilot --no-default-features
CARGO_BUILD_JOBS=2 vez pesado 3 cargo build --workspace --release
CARGO_BUILD_JOBS=2 vez pesado 3 cargo clippy --workspace --all-targets -- -D warnings
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check --workspace --target x86_64-pc-windows-msvc
CARGO_BUILD_JOBS=2 vez pesado 3 cargo check -p handpilot --target x86_64-unknown-linux-gnu
HANDPILOT_PLATFORM=fake cargo run --release --example run -- examples/tarefa.json <temporário>
grep -rn "not_implemented" src/ | grep -v error.rs    # esperado: nada
git grep -n -E "/Users/|/home/[a-z]" -- . ':!docs/plano.md'    # esperado: nada
```
A suíte `real` inteira roda se `doctor` sair com 0; senão, fica não testada e o README diz isso no topo.

---

## Tarefa 8: página, licença, comunidade e CI

**Papel:** dev-front. **Modelo:** opus. **Effort:** high. **Depende de:** 7.

**Resultado:** `site/` na direção visual da arquitetura, o repositório pronto para ser publicado e o CI que prova os três sistemas quando o repositório existir. Critérios 23 e 26.

**Arquivos:** `site/index.html`, `site/style.css`, `site/palco.js`, `site/fonts/` (WOFF2 e licenças), `site/data/sessao.json`, `site/media/`, `LICENSE` (Apache-2.0), `NOTICE`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `.github/ISSUE_TEMPLATE/`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/workflows/ci.yml`, `.github/workflows/pages.yml`, `docs/primeiras-tarefas.md`, `docs/evidencias/design/`.

**Entrega:**
- Página conforme "Direção visual": o palco com o cursor e as chamadas em sincronia, a partir de `site/data/sessao.json` (gerado pelo `examples/run` da tarefa 7, contra o simulado; a tarefa 9 troca pela sessão real). Skill `front-end-design-system`. Tokens, Unbounded e Geist Mono dos pacotes `@fontsource-variable` com versão presa. AA, teclado, `prefers-reduced-motion`, legível sem JavaScript. Onde a mídia real ainda não existe, a seção 6 fica fora da página; nada de imagem montada.
- `ci.yml`: job `check` (estilo, simulado, sem `overlay`); matriz `real` em `macos-26`, `windows-latest` e `ubuntu-24.04` (Xvfb, `dbus-run-session`, barramento AT-SPI, gerenciador de janelas, `--renderer wgpu` no Windows), rodando as suítes `real_*` e, com Node 24 atual, `npx @modelcontextprotocol/inspector@2.20.0 --cli` listando e chamando ferramentas por stdio e por HTTP; job `evidencia`, que roda `examples/run` na janela de teste, monta o vídeo com `ffmpeg` e guarda imagens, vídeo, `sessao.json` e o executável de cada sistema como artefato; job `wayland` (Sway sem tela, só `tree` e `element`) com `continue-on-error`. Cache do Cargo e cancelamento da execução anterior.
- `pages.yml` com `upload-pages-artifact` e `deploy-pages` em jobs separados (`needs`), como manda o programa.
- `SECURITY.md` diz o que o projeto é (controle total do desktop por um agente), o que conta como falha (escapar de `--read-only`, passar pela parada, HTTP alcançado de fora, chave ou texto digitado no registro) e o que não conta.
- `docs/primeiras-tarefas.md` com tarefas pequenas e reais (por exemplo: imagem na área de transferência, portal no Wayland, pacote Homebrew).

**Prova:**
```
python3 -m http.server 4322 --bind 127.0.0.1 -d site &   # encerrar pelo PID
# abrir em navegador sem janela em 375, 768 e 1440 px, claro e escuro; guardar em docs/evidencias/design/ e olhar cada imagem
ruby -ryaml -e 'ARGV.each { |f| YAML.load_file(f) }' .github/workflows/ci.yml .github/workflows/pages.yml
git grep -n -E "/Users/|/home/[a-z]" -- site .github *.md    # esperado: nada
```
Conferir a página pelos sete itens do padrão de design do programa: produto na primeira dobra, ideia que só serve a este projeto, sem rolagem horizontal, sem texto cortado, contraste AA, foco visível. O CI não roda aqui: o relato diz que os workflows foram lidos e validados como YAML, não executados.

---

## Tarefa 9: QA com prints e vídeo reais

**Papel:** qa. **Modelo:** sonnet. **Effort:** high. **Depende de:** 8.

**Resultado:** o produto usado por alguém de fora, cada critério conferido, e a página com print e vídeo do produto rodando de verdade na janela de teste.

**Arquivos:** `qa/roteiro.md`, `qa/gravar.sh`, `docs/validacao.md`, `site/media/*.png`, `site/media/demo.mp4`, `site/data/sessao.json`, `docs/evidencias/`.

**Passos:**
1. Numa pasta temporária fora do repositório, seguir só o README: compilar, rodar `handpilot doctor`, registrar num cliente MCP e listar as ferramentas. Anotar onde o README falha.
2. Rodar a suíte simulada e os comandos de HTTP, parada e registro; conferir os critérios que não dependem de janela.
3. Se `doctor` sair com 0 e a tela estiver livre: `vez tela 1 sh qa/gravar.sh`. O script abre a janela de teste, roda `examples/run` com `examples/tarefa.json` pedindo `screen` só da janela de teste, monta o vídeo com `ffmpeg` a partir das imagens devolvidas pelo próprio produto e fecha tudo pelo PID. Nunca `screencapture` nem gravação da tela inteira.
4. Se não: buscar o artefato `evidencia` do CI (`gh run download`), se o repositório já existir. É gravação real, feita pelo produto no executor.
5. Olhar quadro a quadro antes de copiar para `site/media/`: só a janela de teste, nenhum dado pessoal. Trocar `site/data/sessao.json` pela sessão real e ligar a seção 6 da página.
6. Fechar `docs/validacao.md`: os 26 critérios com evidência e estado; lista do que ficou não testado e por quê.

**Prova:**
```
sh qa/gravar.sh <temporário>             # ou: gh run download --name evidencia-<sistema>
ffprobe -v error -show_entries stream=codec_name,width,height,nb_frames site/media/demo.mp4
git grep -n -E "/Users/|/home/[a-z]" -- docs site qa ':!docs/plano.md'    # esperado: nada
```
Se não houver permissão neste Mac nem CI publicado, a tarefa entrega os passos 1 e 2, para aí e relata o bloqueio. Não usa imagem montada, e a página fica sem a seção de mídia.

---

## Pendências do dono

1. **Liberar Gravação de Tela** para o programa que roda os agentes e deixar a tela desbloqueada enquanto as suítes `real_*` e a gravação rodam. Sem isso, nada com janela é provado neste Mac.
2. **Publicar o repositório** (`programa/bin/publicar`). O CI é a única prova no Windows e no Linux, e a fonte do print e do vídeo se o item 1 não acontecer.
3. **Assinatura** dos executáveis (macOS e Windows) e distribuição em registro: fora da v1, dependem de conta e certificado.
