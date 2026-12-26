# Decisões

> **Nota de 26/12/2026.** Cada entrada vale para a data dela. O que elas dizem não ter rodado por falta de publicação já rodou: a suíte real em macOS, Windows e Ubuntu com X11 ([51925668679](https://github.com/edsuuu/deskgrip/actions/runs/51925668679)) e a publicação da página ([51925668641](https://github.com/edsuuu/deskgrip/actions/runs/51925668641)). Do Wayland, só a árvore e o elemento, no Sway, nas últimas entradas. O estado atual está em [validacao.md](validacao.md).

Registro curto do que foi decidido sem parar para pedir aprovação. O motivo completo de cada decisão técnica está em `docs/arquitetura.md`, seção "Decisões".

## 23/12/2026, planejamento

Não havia rascunho em `docs/`: a pasta do projeto não existia. O planejamento criou a pasta, o repositório Git local e os três documentos.

1. **Reescrita, não porte.** Do Piloto (Python e Swift, só macOS, privado, lido sem alterar) ficam três ideias: a ação devolve a tela nova na mesma resposta, lote de ações e cursor próprio visível. Mais duas lições do código dele: coordenada é pixel da imagem, e modificadora presa depois de atalho é defeito que acontece. Saem ilha, voz, microfone, conversa, desenho na tela e cartão de confirmação.
2. **SDK oficial do MCP (`rmcp` 3.17.0)** em vez de JSON-RPC próprio. A especificação de 2026-07-28 tem um ciclo novo ao lado do antigo; o protótipo respondeu aos dois.
3. **`xa11y` 0.17.0 como motor** de árvore, ação em elemento, entrada, captura e janelas, presa na versão exata e conhecida só por `src/platform/real/`. Alternativas descartadas: três bordas próprias; `enigo` com `xcap`.
4. **Sem `xcap`.** Com ela o alvo Linux não confere a partir do Mac e o executável ganha PipeWire. Monitores saem de código curto por sistema.
5. **Coordenada do modelo é pixel da última imagem**, e a vista só muda em `screen`.
6. **Quinze ferramentas**, com `batch` e com tela nova por padrão em toda ação.
7. **Sem trava inventada.** Nenhuma lista de aplicativos, nenhuma confirmação. `--read-only` é de quem instala e nasce desligado. Limite do sistema vira erro com código, nunca tentativa de contornar.
8. **Parada de emergência por arquivo e por tecla**; só a pessoa retoma. *Revisto abaixo: a tecla só para, e um agente com terminal consegue retomar.*
9. **Registro com redação**: texto digitado e área de transferência entram como contagem de caracteres. *Revisto abaixo: vale também dentro de `batch`, e o resultado só leva código e tamanhos.*
10. **Cursor em janela pequena**, deslocada 1 ponto do ponteiro, e desenhado na imagem quando a janela não existe. Aparece nas capturas de propósito. *Revisto abaixo: o deslocamento não garante nada; o que vale é o clique passante provado.*
11. **`eframe` 0.38.1** para a janela do cursor e para a janela de teste, com `glow` e `wgpu`. Recurso `overlay` do Cargo, ligado por padrão. *Revisto abaixo: só `wgpu`.*
12. **Janela de teste única em `eframe` com AccessKit**, que escreve os próprios eventos e retângulos na saída: é a verdade independente dos testes.
13. **Desktop simulado dentro do produto** (`DESKGRIP_PLATFORM=fake`): é a prova local possível neste Mac e o modo de experimentar sem dar permissão.
14. **Wayland declarado, não provado.** Caminho da `xa11y` (`uinput`, portal). Um job com Sway tenta a árvore; se não fechar, o README diz não testado.
15. **Identidade visual**: preto, branco e magenta só onde o agente age; títulos em Unbounded e chamadas em Geist Mono, que nenhum projeto irmão usa.
16. **Licença Apache-2.0** e instalação pela fonte ou pelo artefato do CI.
17. **Tarefas paralelas em worktrees**, compilando sem o recurso `overlay` para caber na máquina dividida.

### O que foi executado no planejamento

Protótipo descartável em pasta temporária, apagada ao final. Resultados na seção "Protótipo" de `docs/arquitetura.md`. Versões conferidas no crates.io e no registro do npm em 23/12/2026. O protótipo não capturou a tela, não moveu o mouse e não abriu janela.

### Pendências que só o dono resolve

- Liberar Gravação de Tela para o programa que roda os agentes e manter a tela desbloqueada durante as suítes com janela.
- Publicar o repositório, para o CI provar Windows, Linux e macOS e gerar o print e o vídeo. E publicar de novo depois de cada rodada de correção da tarefa 9 (até três por sistema).
- Assinar os executáveis.

## 23/12/2026, revisão do plano

O plano foi reprovado com 15 pontos, 7 deles marcados como "bloqueia". Cada um foi conferido antes de mexer nos documentos: os que citam código foram lidos na versão presa, no cache do Cargo (`xa11y` 0.17.0 e as partes de Linux, Windows e núcleo dela, `rmcp` 3.17.0, `egui-winit` 0.38.1); o que cita o CI do repositório da `xa11y` foi lido no `ci.yml` público dela. Os 15 procedem. Doze foram corrigidos como pedido e três com outra forma, explicada mais abaixo.

### Corrigidos como pedido

| # | Ponto | O que mudou |
|---|---|---|
| 1 | `type` falha no X11 com caractere fora do layout (confirmado em `plan_keystrokes`: volta `Unsupported` e nada é digitado) | Tarefa 3 escreve o que falta por keycode livre remapeado, com o mapa devolvido também no erro. Wayland declara a limitação em `status`, na tabela e no critério 9, com a sugestão de `element set_value`. Entrou na lista de apostas, com saída |
| 3 | A mesma tecla parava e retomava | A tecla só para. Retomar é só por `deskgrip resume`. Critério 18, tabela de decisões, tarefa 6 e teste de dois disparos. O README diz que um agente com terminal consegue rodar `resume` |
| 4 | Redação do registro não cobria `batch` nem o resultado (confirmado: a mensagem de erro da `xa11y` traz o caractere e a posição) | Uma função de redação, aplicada a cada item do lote. O resultado entra por um tipo que só tem código e tamanhos. Teste na tarefa 1 e, de ponta a ponta, na tarefa 7 |
| 6 | "Pontos do desktop" sem unidade (confirmado: pixel físico no Windows, ponto lógico no macOS, e o egui multiplica `OuterPosition` por `pixels_per_point`) | Tabela de unidade no contrato, `Monitor` com `capture_scale` e `ui_scale`, conversão do egui em `domain/view.rs`, RandR dividido pela escala, teste a 150% e com origem negativa. Windows fora de 100% fica "não testado" no README |
| 8 | Faltava citar o `xa11y mcp` (confirmado: 21 ferramentas, stdio, os dois ciclos) | Citado em `objetivo.md`, na tabela de decisões e no README. O diferencial foi reescrito sem "servidor MCP único". O código dele é referência de esquema e de limites da árvore |
| 9 | `Mutex` não dá ordem (confirmado: a `rmcp` cria uma tarefa por pedido) | Tokio em `current_thread` e fila `mpsc` para uma thread do desktop, com o pedido enfileirado na primeira linha de `call_tool`. Teste de ordem nas tarefas 1 e 3 |
| 10 | "O clique nunca cai na janela do cursor" era falso em movimento | O clique passante é requisito provado por sistema no `real_overlay`. Sem a prova, a janela some durante o clique. Texto corrigido na decisão, no cenário 18 e na tarefa 6 |
| 11 | A `xa11y` não lê a posição do ponteiro (confirmado no `InputProvider`) | `pointer` por sistema em `real/input.rs`, na tarefa 1. No Wayland, a última enviada, dito em `status` |
| 12 | Captura toca o disco no Wayland (confirmado: o portal grava o PNG e a remoção ignora erro) | Exceção escrita na seção Segurança e na linha do Wayland |
| 13 | Prova real das tarefas 2 e 3 dependia das irmãs | Teste que depende de outra tarefa paralela leva `integrado` no nome e só é exigido na tarefa 7 |
| 14 | Pedido de senha sem detecção | `Session::blocker`, conferido antes de agir: dono da janela da frente no macOS, classe da janela ativa no X11. O que não é detectado está na tabela |
| 15 | `glow` e `wgpu` juntos | Só `wgpu`, sem `--renderer`. A tarefa 1 mede a compilação nos três alvos; `glow` só volta com a falha registrada aqui |

### Corrigidos com outra forma, e por quê

- **Ponto 2, parada no meio de `type` e de `drag`.** Aceito. Das duas saídas oferecidas, ficou trocar `drag` por `button_down` e `button_up` na trait, e não passar o sinal de parada para dentro dela. Motivo: a trait continua sem conhecer a parada, o desktop simulado e o real ficam iguais, e quem confere é um lugar só (`tools/input.rs`, com `Ctx::check_stop`). Para não partir grafema entrou `unicode-segmentation`, que já vinha na árvore pelo `egui`; escrever a regra à mão erraria emoji composto.
- **Ponto 5, uma vista para vários clientes no HTTP.** Aceito com o número da vista. A alternativa menor, impor um cliente por processo, foi rejeitada: o HTTP é sem sessão, então não há como saber quem é o segundo cliente para recusá-lo.
- **Ponto 7, CI por último e sem tarefa de correção.** Aceito no conteúdo, com duas diferenças.
  - *"Criar a tarefa 10": rejeitado na forma.* O programa limita o plano a nove tarefas. A correção por sistema, com limite de três rodadas, virou a parte B da tarefa 9, depois do QA local, que roda antes de qualquer correção para não ser juiz do próprio conserto. O `ci.yml` foi antecipado para a tarefa 1 e completado na 7; a tarefa 8 ficou só com página, licença e comunidade.
  - *Conceder a permissão ao binário no executor do macOS: rejeitado.* Das duas saídas oferecidas, ficou a outra: `deskgrip doctor` é o primeiro passo do job e, se não sair com 0, o macOS fica "não testado" no CI. Motivo: a regra do produto é nunca escrever no banco do TCC, e um script público que faz isso, mesmo só no executor, contradiz o `SECURITY.md` e o pedido do dono ("guiar a pessoa a dar, nunca burlar"). Custo assumido: se o executor não herdar a permissão, o macOS só é provado quando o dono liberar a Gravação de Tela neste Mac.
- **Rodadas de CI dependem do dono.** O time não faz push. Cada rodada da tarefa 9 precisa de uma nova publicação; a tarefa lê o resultado, corrige e deixa commits locais.

## 25/12/2026, etapa 1: fio de ponta a ponta

### O que mudou no plano nesta rodada

Vale o que está aqui quando o plano disser outra coisa.

1. **O time envia a branch `work/build`.** O plano dizia que o push era do dono. A `main` continua intocada, sem PR e sem publicação de versão. Um push por etapa, com as mudanças juntas, porque os minutos do repositório privado são limitados.
2. **Nada real neste Mac.** Nem `doctor`, nem janela de teste, nem captura, nem pedido de permissão: aqui só com `DESKGRIP_PLATFORM=fake`. O que o plano mandava provar em tela neste Mac é provado no GitHub Actions ou fica pendente.
3. **Etapas em sequência, em `work/build`, sem worktrees.** As tarefas que o plano rodava em paralelo entram uma depois da outra.
4. **`vez pesado 1`, com `-j 4`.** Substitui `vez pesado 3` com `CARGO_BUILD_JOBS=2`. `vez tela` não é usado: suíte com janela só no Actions.

### As três apostas de abertura

| Aposta | Resultado em 25/12/2026 |
|---|---|
| `eframe` 0.38.1 só com `wgpu` compila nos três alvos | Confirmada. `cargo check --workspace --all-targets` passa em `aarch64-apple-darwin`, `x86_64-pc-windows-msvc` e `x86_64-unknown-linux-gnu`. O `glow` não volta. Isto é verificação de tipos, não janela aberta: quem mede a janela é o CI |
| Sem o recurso `overlay`, `eframe` e `global-hotkey` saem da árvore | Confirmada. `cargo tree -p deskgrip --no-default-features` não lista nenhum dos dois, em nenhum dos três alvos |
| `unicode-segmentation` 1.14.0 existe no registro | Confirmada. É a versão presa no `Cargo.lock` |

### Escolhas desta etapa

| Decisão | Por quê |
|---|---|
| No CI, o macOS real é o job `real-macos`, fora da matriz `real` | O `if` de um job não enxerga a matriz, e pular passo a passo deixaria a célula verde. À parte, ele aparece como pulado |
| `egui` sem o recurso `accesskit` | O recurso não existe no `egui` 0.38.1; quem o liga é o `eframe` |
| `x11rb` com `resource_manager`, `tokio` com `sync` | Ler o `Xft.dpi`, de onde sai a escala no X11; devolver a resposta da fila para a tarefa do protocolo |
| `opt-level = 1` no perfil de desenvolvimento | Reduzir a imagem e gerar JPEG sem otimização deixaria a suíte lenta |
| A posição dos controles da janela de teste mora em `platform/fake.rs` e a `fixture` a importa | Uma tabela só: as duas suítes não têm como discordar |
| Se a ação saiu e a imagem falhou, o erro diz que a ação já foi feita | Quem lê só o código repetiria um clique que já aconteceu |
| Num lote, `view` vai no lote; no passo é recusado | O número muda no meio do lote e quem monta a chamada não tem como saber o próximo |
| `status` e `doctor` dizem quais ferramentas ainda não existem | O desktop simulado já sabe fazer tudo; sem isso a tabela prometeria o que responde `not_implemented` |
| Compilar no Linux pede `libxkbcommon-dev` | A `xa11y` liga com a `libxkbcommon`. O `cargo check` de outro sistema não acusa, porque não chega a ligar |

### Primeira execução do CI (51871185897, commit `0d2e579`)

| Job | Resultado |
|---|---|
| `check` | Verde |
| `doctor-macos` | Saiu com 0: Acessibilidade e Gravação de Tela já liberadas no executor. A aposta da herança de permissão se confirmou, e nada escreveu no banco do TCC |
| `real (macos-26)` | Verde: clique na janela de teste e imagem nova com o cursor, a 1024 × 768 e escala 1 |
| `real (windows-latest)` | Verde, a 100% de escala. Levou 26 minutos, quase tudo compilação sem cache |
| `real (ubuntu-24.04)` | Vermelho: `a janela de teste não disse fixture: click Somar left 1` |

A falha do Ubuntu é do teste, não do clique. O gerenciador de janelas pôs a moldura depois do primeiro quadro, a janela andou 1 × 20 pixels e o teste clicou pela posição antiga. Agora ele espera a janela parar de falar e usa a última posição. A mesma saída mostrou dois retângulos errados da janela de teste, `Itens` e `Desligado`, também corrigidos. A correção vai no push da etapa 2: até lá, o Linux fica "não testado".

## 25/12/2026, etapa 2: ver, esperar, mouse, teclado e árvore

### Mudanças em arquivo congelado

| Arquivo | O que mudou | Por quê |
|---|---|---|
| `platform/mod.rs` | `tree` recebe o seletor e devolve uma lista; `Node` ganhou `cut`; `find_window` e `MAX_CANDIDATES` moram aqui | O argumento `selector` de `tree` não tinha como chegar ao sistema, e o aviso de corte precisa saber o que ficou de fora. Simulado e real escolhem a janela pela mesma regra |
| `platform/fake.rs` | O monitor da esquerda fica sempre em 1x; `tree` com seletor e corte | Sem isso não havia como provar dois monitores com escalas diferentes |
| `dispatch.rs` | A imagem leva o formato; `Ctx` guarda a última imagem enviada, reduzida; `only` e `move_pointer` | `screen` com PNG, `wait` com `change`, e `ambiguous` com candidatos numa função só para todas as ferramentas |
| `mcp.rs`, `tools/mod.rs` | Tipo da imagem na resposta; ligação das ferramentas; recusa de argumentos que não combinam | Consequência das linhas de cima |
| `tests/common/` | `Shown` (pixel de um retângulo) e a trava `DESKGRIP_E2E` | Eram de `real_thread` e agora servem às quatro suítes reais |
| `ci.yml` | Liga `org.a11y.Status.IsEnabled` na sessão do Ubuntu | O AccessKit só publica a árvore com a acessibilidade ligada. É a saída prevista no plano |

### Escolhas desta etapa

| Decisão | Por quê |
|---|---|
| `wait` com `change` compara com a última imagem que o cliente recebeu | A mudança que aconteceu entre a imagem e o pedido não se perde |
| `screen` com `window` corta o retângulo no monitor em que a janela mais aparece | A captura fora da tela falha no X11 |
| Janela coberta: a imagem mostra o que está na tela e a resposta avisa quem cobre | Trazer a janela para a frente mudaria o foco sem o cliente pedir |
| `type` com `app` ou `window` é recusado com `unsupported` se a janela não estiver em foco | O teclado vai para a janela em foco: o texto cairia em outro programa |
| `TYPE_CHUNK` é 8 no Windows | A `xa11y` espera 10 ms por caractere ali; com 20, a parada passaria dos 200 ms |
| No Wayland o texto vai inteiro numa chamada | A `xa11y` confere o layout antes da primeira tecla. Em pedaços, metade do texto sairia antes da recusa. Custo: a parada não corta o texto no meio |
| No X11 o caractere fora do layout usa uma tecla vazia do mapa, devolvida no `Drop` | Tecla em uso não é tocada. Se o processo for morto à força no meio, a tecla fica com o caractere até a sessão reabrir |
| `drag` segura 200 ms depois de apertar e antes de soltar | Programa que decide o arrasto por tempo perde o gesto rápido demais |
| Uma linha de `scroll` é um passo da roda da `xa11y` | Quantas linhas de texto o passo anda é de cada programa |
| `release_all` só solta o que este servidor pode ter apertado | A pessoa pode estar segurando uma modificadora dela |
| `windows::list` real veio da etapa 3 para cá | `screen` com `window` depende dela. As ações sobre janela continuam na etapa 3 |
| Árvore: valor de campo de senha não sai | A `xa11y` diz quando o campo é de senha |

Do servidor MCP da `xa11y` (`src/mcp/tools.rs` da 0.17.0, MIT) vieram só a ideia dos nomes de argumento e dos limites da árvore. Nenhum código foi copiado; o `NOTICE` da etapa de publicação deve citar a referência.

### O que o CI mostrou

A primeira execução da etapa (51878962812, commit `042f0e7`) ficou vermelha nos três sistemas, por três causas:

| Causa | Onde | Correção |
|---|---|---|
| O rótulo `Cheguei` nunca aparecia: o egui acorda um pouco antes do prazo pedido e a janela de teste não pedia de novo | Os três | Defeito da janela de teste: cada quadro pede o tempo que falta |
| A janela vinha sem título na árvore, e `window` não a achava | Ubuntu | No X11, janela sem nome recebe o `_NET_WM_NAME` da janela do mesmo processo mais próxima |
| O sistema não dizia qual aplicativo tem o foco (`AXFocusedApplication` vazio), embora o teclado chegasse à janela | macOS | Sem resposta, vale a janela comum mais à frente (`CGWindowListCopyWindowInfo`) |

Segunda execução (51881827245, commit `88a49aa`), com `check` e `doctor-macos` verdes:

| Suíte | macOS 26, 1024 × 768 | Windows, 1024 × 768 | Ubuntu 24.04, X11, 1280 × 800 |
|---|---|---|---|
| `real_thread` | 1 de 1 | 1 de 1 | 1 de 1 |
| `real_screen` | 4 de 4 | 4 de 4 | 4 de 4 |
| `real_input` | 3 de 3 | 3 de 3 | 3 de 3 |
| `real_a11y` | 3 de 3 | 3 de 3 | 3 de 3 |

Duas apostas se confirmaram: a árvore do AccessKit aparece nos três, no Linux com a acessibilidade ligada na sessão; e `olá, mundo ✓ 日本` sai inteiro no X11 com layout US, com `ctrl+a` e `f5` funcionando depois.

**Lentidão conhecida no Windows.** A primeira leitura da lista de aplicativos de cada processo demora 20 s no executor (`App::list` da `xa11y`: 20,2 s; depois, milésimos por aplicativo). Atinge a primeira chamada com `window` ou `app`, e a parada espera essa chamada acabar. A leitura da janela em foco, sem escopo, não passa por ali. Não se sabe se acontece fora do executor. A etapa 3, que escreve `windows` e `apps`, deve decidir se lista por `EnumWindows`.

### Não testado

- Wayland inteiro, inclusive o monitor medido pela captura e o texto numa chamada só.
- Dois monitores de verdade, e escala diferente de 1 em qualquer sistema. Só no simulado.
- Janela coberta por outra na tela real. Só no simulado.
- A parada em até 200 ms no meio de `type`, `drag` e `key` na entrada real. Só no simulado, com 10 ms por chamada.
- A devolução do mapa do X11 depois de um erro no meio, e o que acontece com o processo morto à força.
- `toggle`, `expand`, `collapse`, `select`, `show_menu`, `focus` e `scroll_into_view` de `element` num programa real. `press` e `set_value` passaram nos três.

## 26/12/2026, etapa 3: janelas, aplicativos, HTTP, cursor e tecla de emergência

### Mudanças em arquivo congelado

| Arquivo | O que mudou | Por quê |
|---|---|---|
| `platform/mod.rs` | `quit_app` recebe `AppInfo`; `find_app` mora ao lado de `find_window` | Dois programas podem ter o mesmo nome. Quem escolhe é a ferramenta, uma vez, e a espera acompanha o mesmo processo |
| `platform/fake.rs` | Cenário `headless` | Provar que sem tela só `status` responde |
| `dispatch.rs` | Ferramenta indisponível na sessão volta `unsupported` antes de tocar no sistema; saiu o canal `CursorEvent`; `Options::stop_key` | A tabela de `status` e a resposta não têm como discordar; com canal, "esconder" só dizia que o pedido saiu, não que a janela já não estava na frente do clique |
| `mcp.rs` | `Server` é clonável e o servidor do stdio o recebe pronto | A `rmcp` cria um por pedido no HTTP |
| `error.rs` | Saiu `not_implemented` | Não há mais o que responda isso |

### Escolhas desta etapa

| Decisão | Por quê |
|---|---|
| `x`, `y`, `width` e `height` de `windows` são pixels da última imagem, e a posição pode cair fora dela | Uma unidade só em todas as ferramentas. Fora da imagem é como a janela vai a outro monitor |
| No Windows, janelas e aplicativos vêm de `EnumWindows`, não da `xa11y` | A primeira `App::list` levava 20 s no executor. O número da janela é o mesmo que a `xa11y` usa, e só a janela escolhida passa pela acessibilidade |
| No Windows, posição e tamanho contam só o que se vê | O sistema soma uma borda invisível de alguns pixels em volta |
| No macOS, o id da janela é o número que o sistema dá a ela | A acessibilidade numera pela ordem, que muda a cada foco |
| `maximize` no macOS leva a janela ao canto do monitor e a estica, e `restore` devolve o retângulo de antes | A acessibilidade do macOS não tem "maximizar". Tela cheia seria outra coisa |
| `apps` com `quit` pede e espera até 3 s; se o programa continuar aberto, a resposta diz | Ele pode estar perguntando se salva. Matar o processo perderia trabalho da pessoa |
| No Linux, `apps` com `open` aceita caminho ou nome no `PATH` | Ler os arquivos `.desktop` só se alguém pedir pelo nome do menu |
| No macOS, a permissão aparece com o nome novo do painel, e a de acessibilidade também com o antigo | Conferido nos textos do próprio macOS 27.2: "Controle do Dispositivo e Acesso a Dados" e "Gravação do Áudio do Sistema e da Tela" |
| `--http` aceita qualquer porta de loopback; a documentação e os testes usam de 4320 a 4329 | A faixa é combinado do projeto, não regra do produto: quem tiver a faixa ocupada precisa de saída |
| A janela não abre com o desktop simulado | O cursor magenta na tela do dono indicaria um clique que não existe |
| `--no-overlay` desliga também a tecla de emergência | As duas dependem do mesmo laço de janelas. `deskgrip stop` continua valendo |
| `--stop-key` pede uma modificadora, ou uma tecla de função | Uma letra sozinha pararia tudo a cada uso |
| A seta da janela é a imagem gerada por `domain/cursor.rs`, com transparência | O polígono é côncavo e o egui não o preenche. Assim a tela e a imagem têm a mesma seta |
| `winit` entrou como dependência direta no macOS e no Windows | O `eframe` só deixa tirar o ícone do Dock, o roubo de foco e a borda do Windows por tipos dela, que ele não reexporta. Já estava na árvore, na mesma versão |
| O cursor é sempre desenhado na imagem | No X11 a janela dizia estar no lugar sem ter aparecido, e a imagem saía sem cursor |
| `objc2-app-kit` entrou no macOS | Pedir para um programa sair como o menu dele pede. Já estava na árvore |

### O que o CI mostrou

Só uma execução rodou: 51895422226, commit `ae2c125`, https://github.com/edsuuu/deskgrip/actions/runs/51895422226. `check` e `doctor-macos` verdes; os três jobs reais vermelhos.

| Suíte | macOS 26 | Windows | Ubuntu 24.04, X11 |
|---|---|---|---|
| `real_desktop` | 1 de 4 | 2 de 4 | 1 de 3 |
| `real_overlay` | 1 de 4 | 4 de 4 | 2 de 4 |
| `real_a11y`, `real_input`, `real_screen` | Verdes | Verdes | Verdes |
| `real_thread` | Verde | Verde | Vermelho |

| Falha | Onde | Causa | Correção |
|---|---|---|---|
| `opens_and_quits_a_program_by_path`, `opens_a_program_by_name` | Os três (o segundo não existe no Linux) | Do teste: esperava a resposta terminando em "encerrado", e ela segue com a vista. O programa abriu e saiu | O teste procura a palavra |
| `the_seven_actions_change_the_window` | macOS e Ubuntu | Do teste: a janela andou, como a lista mostra, mas a de teste não redesenhou e disse a posição velha. As ações depois de "mover" não chegaram a rodar ali. No Windows as sete passaram | A janela de teste redesenha a cada 250 ms |
| Captura com prazo estourado em dois testes de `real_overlay` | macOS | O ScreenCaptureKit trava quando dois processos do mesmo programa capturam | Só um processo captura por vez no teste. O limite vale também para quem abrir dois servidores |
| `the_emergency_key_stops_and_never_resumes` | macOS | Quem envia a tecla pela `xa11y` responde que ela não chegou. Não se sabe se o atalho disparou: o teste parou antes de olhar | O teste passa a olhar só se parou |
| Marcador ausente da tela em dois testes de `real_overlay` e em `real_thread` | Ubuntu | Causa provável, pela leitura da `winit`: ela põe o pedido de posição na fila e só o envia no quadro seguinte, que não vinha | Um quadro a mais depois de mover; a janela só conta como parada depois dele e só conta como aberta 300 ms depois do primeiro |

**Nenhuma dessas correções rodou no CI.** A execução seguinte (51900027399, commit `74dcbe3`), repetida uma vez, não começou: o GitHub recusou os jobs por pagamento ou limite de gasto da conta. Aqui elas só passaram por `clippy` nos três alvos e pela suíte simulada.

### O quadro da janela em cada sistema

Gravado por `DESKGRIP_OVERLAY_SHOT` na execução 51895422226 e olhado um a um, em `docs/evidencias/design/`.

| Sistema | O que se vê |
|---|---|
| macOS | Seta magenta com contorno branco, fundo transparente |
| Windows | A mesma seta. Na captura da tela havia também uma borda cinza de 1 pixel em volta da janela, posta pelo sistema; a remoção não foi vista em tela |
| Ubuntu, sem compositor | Marcador quadrado magenta de 12 pontos com borda branca |

### Clique que atravessa a janela do cursor

| Sistema | `click_through()` | Prova |
|---|---|---|
| Windows | `true` | `clicks_go_through_the_window` verde na execução 51895422226 (endereço acima): outro processo clicou com a janela parada em cima do alvo, e o alvo recebeu. A retirada da borda veio depois e não foi provada de novo |
| macOS | `false` | O teste parou na captura, antes do clique |
| Linux X11 | `false` | O teste parou na conferência do marcador, antes do clique |

### Não testado

- `real_desktop` e `real_overlay` com as correções acima, nos três sistemas.
- No macOS e no X11: redimensionar, minimizar, maximizar, restaurar, focar e fechar uma janela de verdade.
- Tecla de emergência no macOS. No Windows e no X11 ela parou, e apertada de novo continuou parada.
- Pedido de senha na frente e tela bloqueada de verdade. Só no simulado.
- Wayland inteiro, com as permissões e a tabela dele.
- Escala diferente de 100% e dois monitores de verdade, também para a janela do cursor.

## 26/12/2026, etapa 4: integração, exemplo, README, validação e CI

### Rodadas de correção por sistema

O GitHub recusava os jobs por cobrança da conta desde a etapa 3 (última recusa: 51906569596). Às 06:07 UTC eles voltaram a começar, sem mudança nossa. A partir daí, cada envio levou as correções dos três sistemas juntas.

| Execução | Commit | macOS 26 | Windows | Ubuntu 24.04, X11 |
|---|---|---|---|---|
| [51907025615](https://github.com/edsuuu/deskgrip/actions/runs/51907025615), a partida | `af21408` | Vermelho | Vermelho | Vermelho |
| [51908772744](https://github.com/edsuuu/deskgrip/actions/runs/51908772744) | `cc5be7c` | Rodada 1, vermelho | Rodada 1: suíte verde, gravação vermelha | Rodada 1, vermelho |
| [51910326676](https://github.com/edsuuu/deskgrip/actions/runs/51910326676) | `153f345` | Rodada 2, **verde** | Rodada 2, vermelho | Rodada 2, vermelho |
| [51912127977](https://github.com/edsuuu/deskgrip/actions/runs/51912127977) | `e2cab30` | Sem correção para ele; vermelho | Rodada 3, **verde** | Rodada 3, **verde** |
| [51913383338](https://github.com/edsuuu/deskgrip/actions/runs/51913383338) | `4f4f7f0` | Rodada 3, **verde** | Sem correção para ele, **verde** | Sem correção para ele, **verde** |

### O que falhou e como ficou

| Falha | Onde | Causa | Correção |
|---|---|---|---|
| O cursor não estava na tela em `real_overlay` | Os três | Do teste: `move` responde antes de a janela chegar, e a captura vinha 120 ms depois | O teste procura o cursor por até 5 s. Ele aparece entre 140 e 420 ms |
| O cursor não aparecia mesmo esperando | Ubuntu | O pedido de ficar por cima ia antes de o gerenciador de janelas conhecer a janela, e a próxima a abrir a cobria | Ver a linha seguinte |
| A janela do cursor tomava o foco ao abrir, e o clique não a atravessava | Ubuntu | O Openbox dá o foco a janela nova e põe nela uma moldura, que recebe o clique | `override_redirect`: ela fica fora do gerenciador de janelas. Fica por cima, sem foco e sem moldura |
| `windows` com `maximize` dava `timeout` | macOS | O sistema não deixa a janela por trás da barra de menus nem do Dock, e a `xa11y` só aceita a posição e o tamanho exatos | O lugar vem de `NSScreen.visibleFrame`, lido ao abrir. Mudar o Dock pede abrir o servidor de novo |
| `windows` com `focus` dava `blocked_by_system` | Windows | O Windows só troca a janela da frente a pedido de quem fez a última entrada | Um movimento de mouse de zero pixel antes do pedido. Janela com mais privilégio continua recusada |
| A primeira `tree` dava `E_FAIL` | Windows | A automação do Windows falha se for aberta pela primeira vez em duas threads juntas, e a janela do cursor também a abre | Aberta antes da janela |
| `apps` com `open` devolvia outro programa | macOS, uma vez em quatro | Valia o primeiro processo novo da lista, e um auxiliar do sistema apareceu antes do TextEdit | Processo novo só vale se estiver na frente, ou no fim do prazo |
| Quase toda a suíte | Windows | O terminal do próprio executor cobria a janela de teste | O CI minimiza as janelas dele antes |
| O texto não chegava ao campo no teste do foco | Windows, uma vez | Do teste: o ponteiro já seguia para outro lugar quando a janela de teste atendeu o clique | O teste espera a janela atender antes de mover |
| `sessão sem tela` no Inspector | Ubuntu | Ele não repassa o `DISPLAY` | Vai com `-e`, e o README avisa |

### Clique que atravessa a janela do cursor, nos três

`clicks_go_through_the_window` passou no macOS (51908772744), no Windows (51908772744) e no X11 (51912127977): outro processo clica com a janela parada em cima do alvo, e o alvo recebe. Como valia para os três, a constante `CLICK_THROUGH`, a variável `DESKGRIP_OVERLAY_TRUST` e o esconder antes do clique saíram, em vez de ficar ligados. A execução 51913383338 já é sem eles.

### Wayland: não testado

O job abre o Sway sem tela e tenta `tree` e `element`. Duas barreiras, nesta ordem:

1. `tree` precisa do tamanho da tela, que no Wayland só se conhece capturando, e o portal responde `No such interface "org.freedesktop.portal.Screenshot"`. Pelo que se sabe do `xdg-desktop-portal`, ele só oferece a captura quando há também um diálogo de permissão, que ninguém responderia no executor, e a regra do projeto é não conceder permissão por script.
2. A janela de teste escreve a posição dos controles, que o Wayland não informa: ela fica calada, e o teste para em `a janela de teste não abriu`.

Fechar isso pede uma máquina com Wayland e alguém na frente, ou que `tree` funcione sem saber o tamanho da tela, o que muda o contrato.

### Escolhas desta etapa

| Decisão | Por quê |
|---|---|
| O macOS volta para a matriz `real`, e `deskgrip doctor` é o primeiro passo depois de compilar, nos três sistemas | A aposta da permissão herdada se confirmou, e um job só de `doctor` compilava tudo de novo no executor mais caro. Sem as permissões o job fica vermelho e a suíte não começa: continua sem passar por verde |
| O CI compila uma vez, em `release`, e testa esse executável | O executável guardado é o que foi testado. Antes, `fixture` e testes pediam recursos diferentes das bibliotecas, e quase tudo compilava duas vezes |
| O cache é salvo logo depois de compilar | A ação só salvava no fim de um job verde: cada execução vermelha jogava fora 7 a 26 minutos |
| Commit só de documento não dispara o CI | Minutos limitados |
| A sessão é gravada dentro do job `real`; `evidencia` só junta e monta os vídeos, no Ubuntu | Gravar num job à parte pediria outra compilação por sistema, e o `ffmpeg` só precisa ser instalado uma vez |
| No Ubuntu, a sessão X11 abre num passo e fica até o fim | Os passos seguintes ficam iguais nos três sistemas |
| `examples/run.rs` usa `target` em todas as chamadas | O mesmo `tarefa.json` serve ao simulado e à janela de teste, que tem barra de título e outro tamanho |
| O exemplo para na primeira chamada que falhar e ainda grava a sessão | Os passos dependem do anterior, e a sessão mostra onde parou |
| O job do Wayland tenta só `tree` e `element`, num teste à parte | O executor não dá `/dev/uinput`, e permissão não se concede por script |
| Os roteiros de `qa/` se recusam a rodar no desktop real sem `DESKGRIP_E2E=1` | Ver o caso abaixo |

### Um `click` que chegou ao desktop real

Ao experimentar o Inspector no Mac de desenvolvimento, com `DESKGRIP_PLATFORM=fake` definido no terminal, o servidor abriu o desktop real: o Inspector não repassa o ambiente ao processo que inicia. Uma chamada de `click` chegou ao servidor. A tela estava bloqueada e ela voltou `locked`, antes de qualquer entrada: o registro local tem só essa linha, nada foi clicado, capturado nem pedido ao sistema. A pasta de estado criada por ela foi apagada.

O que mudou: `qa/inspector.sh` leva a variável com `-e` e para se ninguém disser em qual desktop está, e o README ensina a pôr a variável na configuração do cliente, porque quem registra o simulado cairia no mesmo engano. Que o próprio `deskgrip` avise na primeira resposta quando o desktop é o real mudaria o contrato e fica para o dono decidir.

## 26/12/2026, etapa 5: página, licença, comunidade e QA

### Escolhas desta etapa

| Decisão | Por quê |
|---|---|
| A sessão gravada mudou: abre a segunda janela, leva-a para o lado, clica nela por pixel e volta | O pedido é um cursor andando entre janelas, e a sessão anterior só tinha uma. Assim o palco repete o que aconteceu, sem inventar passo |
| A página usa a sessão do macOS da execução 51916477148 | É a primeira completa com as duas janelas. A 51917566418 repete a mesma tarefa e é a que vale para a validação |
| As três janelas do palco são a de teste, a segunda dela e "a imagem que volta" | As duas primeiras são reais; a terceira mostra o que o modelo recebe, que é a ideia do projeto |
| O palco é desenhado por `qa/palco.mjs` a partir da árvore gravada, e o Actions cobra que a página e a sessão batam | Desenho à mão sairia do lugar na primeira gravação nova |
| Título abaixo de 56 px, e não os 112 px do plano | Com o título do plano, o palco saía da primeira dobra. O produto é o maior elemento |
| A cena roda uma vez, para quando a pessoa mexe ou o palco sai da tela, e nunca rola a página | Movimento que não para distrai de ler |
| Abaixo de 700 px de palco, o desenho não encolhe: a câmera segue o cursor | Encolhido a 320 px, nenhum rótulo se lia |
| Sem botão de tema: segue o do sistema | Ninguém pediu, e o sistema já responde |
| Playwright e axe só no Actions, com versão presa no fluxo e sem `package.json` | A página não tem dependência nem compilação |
| Marca de provado na matriz só no macOS, no Windows e no X11 | É o que o README diz, e o Wayland nunca passou |
| Fontes do pacote `@fontsource-variable`, só o recorte latino, com a licença ao lado | Sem pedido a outro servidor |

### O que apareceu no caminho

| Falha | Causa | O que foi feito |
|---|---|---|
| A segunda janela de teste saía meio preta na imagem | Ela só pintava onde havia texto | `fixture` pinta a área toda |
| A gravação falhava no Ubuntu com `not_found` para a segunda janela | A `eframe` só publica a janela principal na acessibilidade do Linux, e `windows` lista o que está publicado ali | No Linux a tarefa pula os quatro passos da segunda janela, e o limite entrou no README. Completar a lista pelo X11 muda `windows` e fica para decidir |
| O vídeo perdia 2 dos 13 quadros | O filtro de taxa descarta quadro quando o tamanho da imagem muda | A taxa virou opção de saída. São 325 quadros, e as 13 imagens aparecem |
| O primeiro teste da página ficou parado 10 minutos no Firefox | Sem JavaScript, ele nunca responde à espera das fontes | O teste não espera fonte nesse caso, e o passo tem prazo de 12 minutos |

### Execuções da página

Além das duas do CI com a sessão nova, em que só a gravação do Ubuntu ficou vermelha (51915305336 e 51916477148), a página levou cinco envios: 51917566449 (parada), 51918948415 (verde; as fotos mostraram o topo e a matriz fora do lugar), 51919507624 (verde; uma legenda cortada a 375 px), 51920284141 (verde; a matriz partia palavra a 1024 px) e 51921067323, que vale.

## 26/12/2026, correções da revisão

| Decisão | Por quê |
|---|---|
| O número da vista nunca volta a ser usado, nem quando a chamada falha | Um lote que falhava informava `vista 2` e devolvia o número; a imagem seguinte também saía como `vista 2`, e o clique caía no lugar errado |
| O lote que falha mantém a vista nova | A resposta dele já disse o número e os retângulos. A vista de antes só volta quando a resposta é um erro sem texto do lote, como a `screen` cuja imagem falhou |
| Chamada cancelada também devolve a vista de antes | Quem cancela não lê a resposta. Sem isso, o lote cancelado deixaria no stdio os pixels da vista 1 lidos na vista 2 |
| Pull request roda só o `check` e, quando mexe nela, a tela da página. Os três sistemas ficam para os envios à `main` e à `work/build` | Quem contribui recebe formatação, clippy e os testes simulados; a matriz ocupa mais três máquinas |
| Todo `.md` fica fora do gatilho do CI, em qualquer pasta | `*.md` só valia na raiz, e mudar `qa/roteiro.md` compilava nos três sistemas |

## 26/12/2026, o job do Wayland

O job `wayland` nunca tinha passado. O motivo escrito na etapa 4 estava incompleto: não era limite do executor. Eram três causas, uma escondendo a outra.

| Causa | Correção |
|---|---|
| A janela de teste só falava a posição dos controles, que o Wayland não informa. O teste esperava 30 s por uma linha que não vinha | Sem posição, ela escreve uma linha dizendo que abriu |
| `tree` e `element` pediam uma captura ao portal só para saber o tamanho da tela | Com uma tela, o tamanho vem do compositor (`wl_output`), sem captura, sem pergunta e sem arquivo no disco. Com mais de uma, segue medido pela captura |
| No Sway, janela que se publica sem nome na acessibilidade ficava sem título, e `window` não a achava. O X11 já completava o título | O título vem do `swaymsg -t get_tree`, pelo processo e pelo lugar da janela |

`wayland-client` virou dependência direta, na versão que a `xa11y` e a `arboard` já traziam. Prova: execução [51991500214](https://github.com/edsuuu/deskgrip/actions/runs/51991500214), com os três sistemas e o `wayland` verdes. O portal de captura não respondia no executor e não foi tentado de novo: captura, mouse e teclado no Wayland seguem não testados.

## 26/12/2026, o lugar dos controles no Sway

A `tree` do job mostrava a janela em `0,25` e "Contagem" em `40,16`, acima dela. A janela vinha do Sway; o controle, do programa, que no Wayland não sabe onde está. Uma sonda provisória perguntou a cada programa onde ele acha que a própria janela está ([51994050709](https://github.com/edsuuu/deskgrip/actions/runs/51994050709) e [51995381444](https://github.com/edsuuu/deskgrip/actions/runs/51995381444)), com o Sway 1.9:

| Programa | De onde conta | Tamanho que dá à janela |
|---|---|---|
| Janela de teste (`egui`), GTK 3 e Qt 6 comuns, Chrome em tela cheia | Da janela | Igual ao do Sway |
| Janela de teste no XWayland | Da tela | Igual ao do Sway |
| GTK 3 com barra de título própria | Da sombra em volta da janela | 352x299, contra 300x247 do Sway |
| Chrome lado a lado com outras | Da sombra em volta da janela | 20 px a mais na altura |
| GTK 4 | Da janela, só quando perguntado assim | A `xa11y` não devolve retângulo nenhum |

| Decisão | Por quê |
|---|---|
| Somar a diferença entre onde o Sway põe a janela e onde o programa diz que ela está | Uma conta só serve aos dois jeitos: no XWayland a diferença é zero. Nada depende do nome do programa |
| Tamanhos diferentes: sem retângulo | A diferença é a sombra ou a escala, e o Sway não diz quanto dela fica de cada lado. O erro seria de 10 px no Chrome e de 26 no GTK 3, o bastante para acertar o controle vizinho |
| A conta parte do conteúdo da janela (`rect` mais `window_rect`), e não do canto dela | O Sway desenha 2 px de borda, que o programa não conta |
| Sem resposta do `swaymsg`, também sem retângulo | Antes sairia o contado da janela |
| Janela do processo achada pelo título e, entre várias, pelo tamanho. Em dúvida, nenhuma | Pelo lugar, duas janelas sem nome lado a lado ganhavam o mesmo título, porque as duas se dizem em `0,0` |
| Duas janelas na acessibilidade que caem na mesma do Sway: a sem nome continua sem | O Chrome publica uma segunda janela, sem nome, que o Sway não conhece |
| `zbus` como dependência direta, na versão que a `xa11y` já traz | O retângulo da janela que a `xa11y` devolve já vem trocado pelo do Sway: o que o programa disse só se lê perguntando de novo |
| Só no Sway | Nos outros compositores não há de onde tirar a posição da janela. X11, macOS e Windows seguem com o retângulo como vinha |
| O job `wayland` perdeu o `continue-on-error` | Ele passa, e agora reprova a execução: com a falha posta de propósito, a [51995606650](https://github.com/edsuuu/deskgrip/actions/runs/51995606650) saiu vermelha só por ele |

O clique de mouse não roda nesse executor: `/dev/uinput` é só do administrador, e a permissão não se concede por script. No lugar dele, o teste recorta a tela com o `grim` onde a `tree` diz que está o "Alvo C" e confere que o laranja começa exatamente ali. Sem a correção o mesmo teste falha, com "Contagem" em `40,16` fora da janela (no log da [51995012190](https://github.com/edsuuu/deskgrip/actions/runs/51995012190), uma sonda que só registra e por isso aparece verde). Prova com tudo verde: [51997534278](https://github.com/edsuuu/deskgrip/actions/runs/51997534278).

## 26/12/2026, lugar desconhecido não é fora da vista

| Decisão | Por quê |
|---|---|
| Sem retângulo, a `tree` diz `lugar desconhecido` | Dizia `fora da vista`, e o cliente rolava a tela ou pedia outra imagem à toa. O formato da linha não muda, e `fora da vista` continua para o que está fora da imagem |
| Sem retângulo, mas com `[offscreen]`, segue `fora da vista` | É o caso do item rolado para fora: aí rolar resolve |
| `WindowInfo.bounds` virou `Option` | Janela sem lugar conhecido saía como `@0,0 0x0`, e `screen` respondia que ela estava fora dos monitores. No Sway isso acontece com duas janelas do mesmo programa com título e tamanho iguais |
| `screen` com essa janela responde `unsupported`, e não `not_found` | A janela existe. É o mesmo código do `click` com `target` em elemento sem posição |

No Sway de verdade, com a janela de teste abrindo a segunda com o mesmo título e tamanho: execução [52002061680](https://github.com/edsuuu/deskgrip/actions/runs/52002061680), com os três sistemas e o `wayland` verdes. Ali a janela também sai sem título, porque o Sway não diz qual das duas é: ela se acha pelo id que `windows` mostra.
