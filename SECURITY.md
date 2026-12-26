# Segurança

## O que o deskgrip é

Um servidor que entrega o computador inteiro a um agente: ele vê a tela, clica, digita, abre e fecha programas. O padrão é acesso total, sem lista de aplicativos proibidos e sem confirmação. Isso é o produto, e não uma falha. Quem liga um agente a ele aceita que esse agente possa errar ou ser enganado por um texto que leu na tela.

O que o projeto promete é menor, e é isso que tratamos como segurança: as opções que restringem funcionam, a parada para, o HTTP não sai deste computador e o registro não guarda o que não deve.

## O que conta como falha

- Agir com `--read-only` ligado, por qualquer ferramenta ou por dentro de um lote.
- Continuar agindo depois da parada de emergência sem que alguém rode `deskgrip resume`.
- Alcançar o HTTP de outra máquina ou de uma página aberta no navegador, ou usá-lo sem a chave.
- No HTTP, aceitar um clique calculado sobre uma imagem vencida, ou sem dizer de qual imagem saiu.
- A chave do HTTP, o texto digitado ou o que foi copiado aparecer no registro, sem `--log-text`.
- Contornar uma trava do sistema: tela bloqueada, pedido de senha ou janela com mais privilégio.
- Arquivo da pasta de estado legível por outra pessoa do mesmo computador.

## O que não conta

- O agente apagar, enviar ou comprar algo com o acesso que recebeu.
- Um texto na tela convencer o modelo a fazer o que não devia. O deskgrip avisa o modelo de que aquilo é dado, e o aviso não é uma barreira.
- Um agente que também tem terminal rodar `deskgrip resume`. A parada é um freio da pessoa, não uma cerca contra o agente.
- Outro programa da mesma pessoa ler a chave ou a pasta de estado.
- Falha da `xa11y` ou do sistema que existe sem o deskgrip. Relate lá, e avise aqui se der para reduzir o efeito.

## Como relatar

Use **Report a vulnerability**, na aba Security do repositório. Não abra issue pública. Diga o sistema, a versão (`deskgrip --version`), as opções usadas e os passos, de preferência contra o desktop simulado (`DESKGRIP_PLATFORM=fake`). Confira se o relato não leva a sua chave, a sua tela nem o seu registro.

Só a versão mais recente recebe correção.
