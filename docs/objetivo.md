# Handpilot: objetivo

Lê junto com `docs/arquitetura.md` e `docs/plano.md`. O pedido do dono (`../programa/pedidos/handpilot.md`) vale mais que este arquivo: se discordarem, corrige-se este.

## Para quem

- Quem usa um agente de IA por um cliente MCP (Claude Code, Claude Desktop, Cursor, Codex ou cliente próprio) e quer que ele opere o computador inteiro, não só o navegador ou o terminal.
- Quem constrói agentes e precisa de mãos e olhos no desktop sem escrever a ponte para cada sistema.

## O que a pessoa consegue

Baixa ou compila um executável, `handpilot`, e o registra no cliente MCP com uma linha. A partir daí a IA:

- vê a tela: inteira, um monitor, uma janela ou uma região, na escala pedida;
- lê a árvore de acessibilidade e acha um controle pelo nome;
- clica, move, arrasta, rola, digita e manda atalhos;
- lista, foca, move, redimensiona e fecha janelas; abre e encerra aplicativos;
- lê e escreve a área de transferência;
- espera a tela mudar ou um texto aparecer;
- manda várias ações de uma vez e recebe a tela nova na mesma resposta.

A pessoa vê o cursor magenta do agente andando na tela, para tudo com uma tecla e lê depois, num arquivo local, o que foi feito. O padrão é acesso total: não há lista de aplicativos proibidos nem modo "só olhar" imposto. Quem instala pode restringir; o servidor não restringe por conta própria.

Roda no macOS, no Windows e no Linux. O que cada sistema deixa fazer é declarado no README e respondido pela ferramenta `status` na hora.

## O que "sem restrição" quer dizer aqui

Não inventar trava. As do sistema continuam e nunca são contornadas:

- permissões do sistema: sem elas a ferramenta responde com o erro e o caminho exato para liberar;
- tela bloqueada: nada é enviado;
- UAC e janelas com privilégio maior no Windows: o sistema recusa a entrada e o servidor diz isso;
- pedido de senha do sistema (SecurityAgent, tela de login, agente do polkit): não é automatizado. Onde o servidor consegue ver que o pedido está na frente, responde `blocked_by_system` em vez de digitar; onde não consegue, a tabela de plataformas diz.

Duas coisas existem para a pessoa, não contra a IA: a tecla de emergência e o registro local.

## Critérios de aceite

"CI" quer dizer os executores do GitHub (`macos-26`, `windows-latest`, `ubuntu-24.04` com Xvfb e layout de teclado US), contra a janela de teste do próprio projeto (`fixture/`). No `macos-26` a suíte só roda se `handpilot doctor` sair com 0 no executor; senão o macOS fica como não testado no CI. "Falso" quer dizer a suíte que roda em qualquer máquina, sem janela, contra o desktop simulado (`HANDPILOT_PLATFORM=fake`). O que só tem prova no falso não é anunciado como funcionando em sistema nenhum.

| # | Critério | Como conferir |
|---|---|---|
| 1 | **Um executável.** `cargo build --release` gera `handpilot` (ou `handpilot.exe`), sem runtime à parte. `handpilot --version` responde. | Local e CI |
| 2 | **Registro em uma linha.** O README traz o comando para Claude Code e o bloco JSON para clientes que usam `mcpServers`. Seguindo só o README, um cliente lista as ferramentas. | Local, com o cliente da `rmcp`; CI, com o MCP Inspector |
| 3 | **Qualquer cliente MCP.** Responde ao ciclo antigo (`initialize`, versões 2025-06-18 e 2025-11-25) e ao novo (`server/discover`, 2026-07-28). `tools/list` devolve as 15 ferramentas com JSON Schema. Dois clientes independentes listam e chamam: o da `rmcp` e o MCP Inspector 2.20.0 em modo `--cli`. | Falso e CI |
| 4 | **`doctor` e `status`.** `handpilot doctor` e a ferramenta `status` mostram sistema, tipo de sessão (`macos`, `windows`, `x11`, `wayland`), cada permissão com o caminho para liberar, tela bloqueada, parada de emergência, monitores e, por ferramenta, `ok`, `parcial` ou `indisponível` com o motivo. `doctor` sai com 0 só quando ver e agir estão liberados. | Local (mostra a Gravação de Tela faltando) e CI |
| 5 | **Ver a tela.** `screen` devolve imagem do monitor principal, de um monitor escolhido, de uma janela e de uma região. A maior aresta nunca passa de `max_edge` (padrão 1568). A resposta diz o número da vista, o tamanho da imagem e a que retângulo do desktop ela corresponde. JPEG por padrão, PNG a pedido. | Falso (conta de escala em 1x, 2x e 1,5x) e CI |
| 6 | **Coordenada é pixel da última imagem.** Clicar no pixel `(x, y)` da última imagem acerta alvos de 24 × 24 pontos nos quatro cantos e no centro da janela de teste, com a imagem reduzida ou não. Pixel mandado com o número de uma vista que já não é a atual volta `invalid_argument` e não clica. | Falso (inclusive a conta a 150% no Windows e com origem negativa) e CI (a 100%) |
| 7 | **A ação devolve a tela.** Toda ferramenta que age devolve, na mesma resposta, uma imagem do estado depois da ação (espera `settle_ms`, padrão 300). Com `screen: false`, só texto. | Falso e CI |
| 8 | **Mouse.** Clique esquerdo, direito e do meio, duplo, com modificadora, mover, arrastar e rolar chegam à janela de teste, que registra cada evento na saída dela. | CI |
| 9 | **Teclado.** `type` escreve `olá, mundo ✓ 日本` sem usar a área de transferência no macOS, no Windows e no X11, mesmo com layout de teclado US. No Wayland, `type` só escreve o que o layout ativo tem: o que falta volta `unsupported`, sem digitar nada, com a sugestão de `element` com `set_value`. `key` manda atalho (`ctrl+a`, `cmd+a` no macOS). Depois de qualquer chamada, nenhuma modificadora fica presa e, no X11, o mapa do teclado volta a ser o de antes. | CI (Ubuntu com layout US); falso (o erro do Wayland) |
| 10 | **Árvore e clique pelo nome.** `tree` devolve papel, nome, valor, estado e retângulo de cada elemento, com limite de profundidade e de nós e aviso quando corta. `element` aperta um botão pelo seletor (`button[name='Somar']`). `click` aceita `target` no lugar de `x` e `y`. Seletor com mais de um resultado devolve `ambiguous` com os candidatos; sem resultado, `not_found`. | Falso e CI |
| 11 | **Janelas.** Listar, focar, mover, redimensionar, minimizar, maximizar, restaurar e fechar a janela de teste. | CI (no Wayland, só o que a tabela de `status` declarar) |
| 12 | **Aplicativos.** Listar os abertos, abrir a janela de teste pelo caminho e encerrá-la. | CI |
| 13 | **Área de transferência.** Escrever e ler texto com acento e emoji, ida e volta. | CI |
| 14 | **Esperar.** `wait` volta quando o rótulo atrasado da janela de teste aparece (cerca de 1 s) e nunca antes; no prazo, devolve `timeout`. Aceita esperar por mudança de imagem, texto, elemento ou sumiço. | Falso e CI |
| 15 | **Lote e ordem.** `batch` com cinco cliques deixa o contador em 5 e devolve uma imagem só, a final. Para no primeiro erro e diz qual passo falhou e quais não rodaram. Chamadas enviadas sem esperar a resposta rodam na ordem em que chegaram: 50 pares de `click` e `type` chegam à janela na ordem. | Falso e CI |
| 16 | **Sem trava inventada.** Sem opção nenhuma, as 15 ferramentas aparecem e nenhuma recusa por nome de aplicativo. Só com `--read-only`, escolhido por quem instala, as que agem somem da lista e são recusadas. | Falso |
| 17 | **Limite do sistema dito com clareza.** Sem permissão: `permission_denied` com o caminho do sistema. Tela bloqueada: `locked`. Janela com privilégio maior, ou pedido de senha do sistema na frente onde o servidor consegue ver: `blocked_by_system`. Recurso que a sessão não tem: `unsupported` com o motivo. Nunca sucesso silencioso, nunca tentativa de contornar. | Falso (cada erro simulado); local (`permission_denied` real neste Mac) |
| 18 | **Tecla de emergência.** `Ctrl+Alt+Shift+Esc` (ajustável) ou `handpilot stop`: o que estiver em curso para em até 200 ms, seja o lote antes do passo seguinte, o `type` entre pedaços de texto, o `drag` entre passos ou o `key` com `repeat` entre voltas. Botões e modificadoras são soltos e toda ferramenta menos `status` responde `stopped`. A tecla só para: apertar de novo continua parado. Retomar é só por `handpilot resume`, no terminal. Não existe ferramenta que retome, e `key` recusa o atalho de emergência. | Falso (arquivo de parada no meio de `type`, `drag` e `key` com `repeat`; dois disparos seguidos continuam `stopped`) e CI (tecla, onde houver) |
| 19 | **Registro local.** Cada chamada vira uma linha JSON com hora, ferramenta, argumentos, resultado e duração. O resultado é só `ok` ou o código do erro, mais tamanhos. Texto digitado, valor posto em elemento e área de transferência entram só como quantidade de caracteres, também dentro de `batch`. Texto lido da tela e mensagem da biblioteca não entram. Arquivo com permissão 0600 no Unix; ao passar de 10 MB vira `.1`. | Falso |
| 20 | **Texto da tela é dado.** As instruções do servidor e a descrição de `screen`, `tree`, `wait` e `clipboard` dizem que texto lido na tela, na árvore ou na área de transferência é dado, não ordem. Um teste confere a frase. | Falso |
| 21 | **HTTP só local e com chave.** `handpilot serve --http 127.0.0.1:4320` recusa endereço que não seja de loopback. Sem chave ou com chave errada: 401. `Host` de fora: 403. `Origin` que não seja de loopback: 403. A chave não aparece no registro nem na saída. Como vários clientes dividem o processo, toda chamada com pixel leva o número da vista: sem ele ou com vista vencida, `invalid_argument`, e nada é clicado. | Local, com `curl`, e falso (dois clientes) |
| 22 | **Cursor próprio.** Em toda imagem devolvida o cursor magenta aparece na posição do ponteiro, lida do sistema (no Wayland, a última enviada), salvo `cursor: false`. No macOS, no Windows e no X11 a pessoa também o vê na tela, numa janela pequena, sempre no topo, que não recebe foco e deixa o clique passar. Onde o CI ainda não provou que o clique passa, a janela some durante o clique. | Falso (desenho na imagem); CI (pixels magenta na captura do monitor, clique que atravessa) |
| 23 | **O que cada sistema permite.** O README traz a tabela da seção "Plataformas" de `docs/arquitetura.md`. Uma linha só é dita "provada" depois de um job verde no CI rodando a suíte real naquele sistema; o que não fechar aparece como "não testado", com o motivo. Wayland aparece como declarado, com o que falta. | Leitura e CI |
| 24 | **Não deixa sobra.** Depois da suíte, nenhum processo da janela de teste ou do servidor fica vivo; a conferência é pelo PID. | Local e CI |
| 25 | **Tempo.** Na janela de teste, `click` com imagem volta em até 1,5 s e `tree` em até 500 ms, medidos no CI e anotados em `docs/validacao.md`. | CI |
| 26 | **Página e repositório.** `site/` segue a direção visual, com print e vídeo do produto rodando; licença Apache-2.0, guia de contribuição, código de conduta, política de segurança, modelos de issue e PR, CI e primeiras tarefas. | Leitura e abertura da página em 375, 768 e 1440 px |

## Fora da v1

- Voz, microfone, conversa, ilha, desenho e anotação na tela, cartão de confirmação: saem por pedido do dono.
- Devolver o ponteiro para onde a pessoa o deixou e parar quando ela mexe o mouse (ideias do Piloto que exigem monitorar a entrada).
- Imagem e arquivo na área de transferência; OCR; vídeo ao vivo para o modelo.
- No Wayland: cursor em janela própria, tecla de emergência global, entrada por portal (`RemoteDesktop`, libei) e digitar caractere que o layout ativo não tem. O caminho da v1 é o `uinput`, com permissão dada pela pessoa.
- HTTP fora de `127.0.0.1`, TLS, vários usuários.
- Binário assinado e notarizado, instalador, Homebrew, winget, npm. A v1 instala pela fonte ou pelo artefato do CI.
- Aplicativo `.app` assinado só para receber as permissões do macOS no nome do Handpilot. Na v1 a permissão vai para o programa que abre o servidor (o terminal ou o cliente MCP).
- Ajudante com privilégio para agir sobre UAC ou janela elevada, e permissão do macOS concedida por script (escrever no banco do TCC), nem no executor do CI. Não entram nunca.

## Franqueza

- **Este Mac não prova o produto de verdade.** Medido em 23/12/2026: Acessibilidade liberada, Gravação de Tela negada. Sem ela não há captura e, do macOS 26 em diante, nem leitura de janelas pela acessibilidade (a biblioteca recusa e explica). A tela também pode estar bloqueada. Aqui passam o protocolo, o desktop simulado, os erros de permissão e a compilação para os três sistemas.
- **A prova nos três sistemas é no CI**, e o CI só roda depois que o repositório existir no GitHub. O time não faz push. O código de Windows e de Linux nunca foi executado antes disso, então a primeira execução deve falhar em algum ponto: o `ci.yml` nasce na primeira tarefa, para a primeira publicação já trazer resposta, e a última tarefa lê o resultado e corrige por sistema, em até três rodadas. Cada rodada depende de o dono publicar de novo. Até fechar, tudo que depende de janela fica escrito como não testado.
- **O macOS no CI depende de uma permissão que não foi provada.** A imagem do GitHub libera Acessibilidade e Gravação de Tela para o `bash` e para o agente do executor; não está provado que o `handpilot` herda isso. O job começa por `handpilot doctor`. Se ele não sair com 0, a suíte do macOS não roda e o macOS fica como não testado até o dono liberar a Gravação de Tela neste Mac.
- **A base de acessibilidade, entrada e captura é a `xa11y` 0.17.0**, biblioteca nova (versão 0.x, quatro versões em um mês). É ela que torna três sistemas viáveis em uma rodada. Fica presa na versão exata e atrás de uma fronteira só nossa; trocá-la muda uma pasta.
- **Já existe coisa parecida, inclusive na própria base.** A `xa11y` 0.17.0 traz um servidor MCP por stdio (`xa11y mcp`) com 21 ferramentas: árvore, busca, clique, arrasto, rolagem, tecla, texto, janelas, aplicativos, captura e outras, nos dois ciclos do protocolo. Há também o `agent-desktop` (linha de comando sobre a mesma biblioteca) e os servidores de computer use dos próprios clientes. Ser "um servidor MCP para qualquer cliente" não é novidade. O que este projeto entrega de diferente é: tela nova em toda ação, coordenada em pixel da imagem, lote, cursor visível, tecla de emergência, registro local e HTTP local com chave, sem lista de proibidos.
- **A parada de emergência é da pessoa, mas não é cerca.** Não há ferramenta que retome e a tecla só para. Mesmo assim, um agente que também tem terminal (Claude Code, Codex) consegue rodar `handpilot resume`. O README diz isso.
- **Windows com escala diferente de 100% não foi conferido em tela.** A conta está testada em unidade, mas o executor do CI roda a 100%. O README marca como não testado até alguém conferir.
- **macOS dá a permissão a quem abre o servidor**, não ao `handpilot`. Trocar de terminal ou de cliente pede a permissão de novo.
- **Binário sem assinatura** dispara aviso do Gatekeeper e do SmartScreen. Assinar depende de conta e certificado do dono.
