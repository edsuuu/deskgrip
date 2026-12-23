# Decisões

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
8. **Parada de emergência por arquivo e por tecla**; só a pessoa retoma.
9. **Registro com redação**: texto digitado e área de transferência entram como contagem de caracteres.
10. **Cursor em janela pequena**, deslocada 1 ponto do ponteiro, e desenhado na imagem quando a janela não existe. Aparece nas capturas de propósito.
11. **`eframe` 0.38.1** para a janela do cursor e para a janela de teste, com `glow` e `wgpu`. Recurso `overlay` do Cargo, ligado por padrão.
12. **Janela de teste única em `eframe` com AccessKit**, que escreve os próprios eventos e retângulos na saída: é a verdade independente dos testes.
13. **Desktop simulado dentro do produto** (`HANDPILOT_PLATFORM=fake`): é a prova local possível neste Mac e o modo de experimentar sem dar permissão.
14. **Wayland declarado, não provado.** Caminho da `xa11y` (`uinput`, portal). Um job com Sway tenta a árvore; se não fechar, o README diz não testado.
15. **Identidade visual**: preto, branco e magenta só onde o agente age; títulos em Unbounded e chamadas em Geist Mono, que nenhum projeto irmão usa.
16. **Licença Apache-2.0** e instalação pela fonte ou pelo artefato do CI.
17. **Tarefas paralelas em worktrees**, compilando sem o recurso `overlay` para caber na máquina dividida.

### O que foi executado no planejamento

Protótipo descartável em pasta temporária, apagada ao final. Resultados na seção "Protótipo" de `docs/arquitetura.md`. Versões conferidas no crates.io e no registro do npm em 23/12/2026. O protótipo não capturou a tela, não moveu o mouse e não abriu janela.

### Pendências que só o dono resolve

- Liberar Gravação de Tela para o programa que roda os agentes e manter a tela desbloqueada durante as suítes com janela.
- Publicar o repositório, para o CI provar Windows, Linux e macOS e gerar o print e o vídeo.
- Assinar os executáveis.
