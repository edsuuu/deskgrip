# Primeiras tarefas

Pequenas, reais e com um jeito de saber que terminou. Leia antes o [CONTRIBUTING.md](../CONTRIBUTING.md). Todas passam pela suíte simulada; as marcadas com um sistema pedem também aquela máquina.

| Tarefa | Onde mexer | Pronta quando |
|---|---|---|
| Conferir o Windows a 150% e a 200% de escala | `tests/real_screen.rs`, `tests/real_input.rs`, README | A suíte `real_*` passa numa máquina com essa escala, e a tabela do README diz qual. Se falhar, o relato do erro já ajuda |
| Conferir uma tela Retina e um segundo monitor | Os mesmos testes, no macOS | A suíte passa a 2x, e um clique acerta no segundo monitor, com ele à esquerda do principal |
| Ver o cursor no X11 com compositor | `src/overlay.rs` | Uma foto do quadro com a seta transparente no lugar do quadrado, com o Picom ou no GNOME em X11 |
| `tree` no Wayland sem saber o tamanho da tela | `src/platform/real/monitors.rs`, `src/tools/a11y.rs` | A árvore volta quando o portal não oferece a captura, e diz que o lugar dos elementos não foi conferido. Muda o contrato: abra uma issue antes |
| Imagem na área de transferência | `src/tools/desktop.rs`, `src/platform/real/clipboard.rs` | `clipboard` com `get` devolve o bloco de imagem quando não há texto. A `arboard` já lê imagem; falta ligar o recurso dela. Muda o contrato: abra uma issue antes |
| Abrir aplicativo pelo nome no Linux | `src/platform/real/apps.rs` | `apps` com `open` acha `Firefox` pelo arquivo `.desktop`, e não só pelo nome do executável |
| Reler a área livre da tela no macOS | `src/platform/real/monitors.rs` | `windows` com `maximize` acerta depois de mudar o Dock de lugar com o servidor aberto |
| Trava na virada do registro | `src/log.rs` | Dois servidores que viram o arquivo de 10 MB no mesmo instante não perdem o `.1` |
| Receita do Homebrew e pacote do winget | Repositório à parte | Instala a partir de um executável publicado. Depende de haver uma versão publicada e assinada |

Os limites que o código já declara estão nos comentários `ponytail:` de `src/`, com o teto de cada um e o caminho para subir.
