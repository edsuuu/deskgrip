#!/usr/bin/env bash
# O MCP Inspector, um cliente que não é deste projeto, lista e chama por stdio e
# por HTTP. Pede Node 24 e o executável já compilado.
#
#   DESKGRIP_E2E=1 bash qa/inspector.sh target/release
#   DESKGRIP_PLATFORM=fake DESKGRIP_HOME=/pasta bash qa/inspector.sh target/release
set -euo pipefail

bin=$1/deskgrip
[[ $OSTYPE == msys* ]] && bin+=.exe
address=127.0.0.1:4321

# O Inspector não repassa o ambiente ao servidor: sem isto, o simulado viraria o
# desktop de verdade.
server=("$bin" serve)
if [[ ${DESKGRIP_PLATFORM:-} == fake ]]; then
  server+=(-e DESKGRIP_PLATFORM=fake -e "DESKGRIP_HOME=${DESKGRIP_HOME:?diga a pasta de estado do teste}")
elif [[ ${DESKGRIP_E2E:-} != 1 ]]; then
  echo "isto captura a tela; use DESKGRIP_E2E=1 numa máquina de teste, ou DESKGRIP_PLATFORM=fake" >&2
  exit 1
fi
# No Linux é por estas que o servidor acha a tela.
for name in DISPLAY WAYLAND_DISPLAY XDG_RUNTIME_DIR DBUS_SESSION_BUS_ADDRESS; do
  if [[ -n ${!name:-} ]]; then server+=(-e "$name=${!name}"); fi
done

inspect() {
  npx -y @modelcontextprotocol/inspector@2.20.0 --cli "$@"
}

check() {
  local name=$1
  shift
  inspect "$@" --method tools/list | node -e '
    const { tools } = JSON.parse(require("fs").readFileSync(0));
    console.log(process.argv[1], tools.length, "ferramentas:", tools.map((tool) => tool.name).join(", "));
    process.exit(tools.length === 15 && tools.every((tool) => tool.inputSchema.type === "object") ? 0 : 1);
  ' "$name"
  inspect "$@" --method tools/call --tool-name screen --tool-arg max_edge=640 | node -e '
    const { content, isError } = JSON.parse(require("fs").readFileSync(0));
    const [text, image] = content;
    console.log(process.argv[1], text.text, image?.mimeType, image?.data.length);
    process.exit(!isError && image?.mimeType === "image/jpeg" ? 0 : 1);
  ' "$name"
}

check stdio "${server[@]}"

"$bin" serve --http "$address" --no-overlay &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for _ in $(seq 50); do
  curl --silent --output /dev/null "http://$address/mcp" && break
  sleep 0.2
done
check http "http://$address/mcp" --transport http --header "Authorization: Bearer $("$bin" key)"
