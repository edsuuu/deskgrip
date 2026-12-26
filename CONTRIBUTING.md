# Contribuir

Tarefas pequenas para começar: [docs/primeiras-tarefas.md](docs/primeiras-tarefas.md). O desenho do projeto está em [docs/arquitetura.md](docs/arquitetura.md), e o porquê das escolhas em [docs/decisoes.md](docs/decisoes.md).

## Preparar

Pede Rust; o `rustup` baixa a versão do `rust-toolchain.toml` sozinho. No Linux, instale a `libxkbcommon-dev`.

```sh
cargo test -p deskgrip --no-default-features
```

Essa é a suíte simulada: usa um desktop de mentira, não abre janela, não move o ponteiro e não pede permissão. Roda em qualquer máquina.

## Cuidado com a suíte real

As suítes `real_*` movem o ponteiro, clicam e digitam na tela de verdade. Só rodam com `DESKGRIP_E2E=1`, e o lugar delas é uma máquina de teste ou o CI. Ao testar com um cliente MCP, ponha `DESKGRIP_PLATFORM=fake` na configuração do cliente, porque vários não repassam o ambiente do terminal.

## Antes de abrir o pull request

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p deskgrip --no-default-features
```

- Um assunto por pull request, com o teste que falharia sem a mudança.
- Código em inglês; texto de tela, erro, comentário e documentação em português.
- Dependência nova só com motivo escrito, em versão exata.
- Só `src/platform/real/` conhece a `xa11y` e o sistema.
- Mudança em ferramenta, argumento ou código de erro muda o contrato, que está em `docs/arquitetura.md`: abra uma issue antes.
- O que não rodou de verdade num sistema é dito como não testado, no README e no pull request.

## A página

Fica em `site/`, sem etapa de compilação. O desenho do palco e a lista de chamadas saem de `site/data/sessao.json`, uma sessão gravada pelo CI:

```sh
node qa/palco.mjs            # reescreve o palco e a lista em site/index.html
node qa/palco.mjs --conferir # só confere
```

O teste de tela (`qa/site.mjs`) roda no GitHub Actions, em Chromium, Firefox e WebKit.

## Licença

Ao contribuir, você concorda em publicar a contribuição sob a [Apache-2.0](LICENSE).
