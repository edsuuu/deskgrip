#!/usr/bin/env bash
# Roda examples/run contra a janela de teste e guarda as imagens que o próprio
# deskgrip devolveu, a sessão e o registro. Move o ponteiro e digita: só em máquina de teste.
#
#   cargo build --workspace --release --bins --examples
#   DESKGRIP_E2E=1 bash qa/gravar.sh target/release evidencia
set -euo pipefail

bin=$1
folder=$2
if [[ ${DESKGRIP_E2E:-} != 1 ]]; then
  echo "isto move o ponteiro e digita; use DESKGRIP_E2E=1 numa máquina de teste" >&2
  exit 1
fi

mkdir -p "$folder"
events=$folder/janela.log
"$bin/fixture" > "$events" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for _ in $(seq 60); do
  grep -q "rect Alvo C" "$events" && break
  sleep 0.5
done
# O gerenciador de janelas ainda põe a moldura depois do primeiro quadro.
sleep 2
task=examples/tarefa.json
if [[ $OSTYPE == linux* ]]; then
  # No Linux a segunda janela de teste não se publica na acessibilidade, e o
  # deskgrip só vê janela publicada: saem os quatro passos dela.
  task=$folder/tarefa.json
  jq 'del(.[9:13])' examples/tarefa.json > "$task"
fi
DESKGRIP_HOME=$folder/estado "$bin/examples/run" "$task" "$folder"
grep -v "fixture: rect" "$events"
