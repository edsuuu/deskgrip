dbus-update-activation-environment WAYLAND_DISPLAY DISPLAY SWAYSOCK XDG_CURRENT_DESKTOP XDG_RUNTIME_DIR
/usr/libexec/at-spi-bus-launcher --launch-immediately &
sleep 2
dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus org.freedesktop.DBus.Properties.Set \
  string:org.a11y.Status string:IsEnabled variant:boolean:true
echo "DISPLAY=$DISPLAY"; swaymsg -t get_version; swaymsg -t get_seats
DESKGRIP_E2E=1 cargo test --workspace --release --test wayland_a11y -- --ignored --test-threads=1 --nocapture
echo "testes: $?"
[ -n "$SO_O_TESTE" ] && { swaymsg exit; exit; }
fixture=target/release/fixture
$fixture > f1.log 2>&1 &
sleep 4
env -u WAYLAND_DISPLAY $fixture > f2.log 2>&1 &
sleep 4
cat > gtk3.py <<'PY'
import gi; gi.require_version("Gtk", "3.0")
from gi.repository import Gtk
for title in ["Gtk3 A", "Flutua Gtk3 B"]:
    w = Gtk.Window(title=title); w.set_default_size(300, 200)
    if "B" in title:
        w.set_titlebar(Gtk.HeaderBar(title=title, show_close_button=True))
    f = Gtk.Fixed(); b = Gtk.Button(label="Botao " + title); f.put(b, 50, 60); w.add(f); w.show_all()
Gtk.main()
PY
GDK_BACKEND=wayland /usr/bin/python3 gtk3.py &
cat > gtk4.py <<'PY'
import gi; gi.require_version("Gtk", "4.0")
from gi.repository import Gtk
def go(app):
    w = Gtk.ApplicationWindow(application=app, title="Flutua Gtk4"); w.set_default_size(300, 200)
    f = Gtk.Fixed(); f.put(Gtk.Button(label="Botao Gtk4"), 50, 60); w.set_child(f); w.present()
a = Gtk.Application(application_id="a.b.c"); a.connect("activate", go); a.run()
PY
GDK_BACKEND=wayland /usr/bin/python3 gtk4.py &
cat > qt.py <<'PY'
from PyQt6.QtWidgets import *
a = QApplication([]); keep = []
for title in ["Qt A", "Flutua Qt B"]:
    w = QWidget(); w.setWindowTitle(title); w.resize(300, 200); w.move(100, 70)
    b = QPushButton("Botao " + title, w); b.move(50, 60); w.show(); keep.append(w)
a.exec()
PY
QT_QPA_PLATFORM=wayland QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1 QT_ACCESSIBILITY=1 /usr/bin/python3 qt.py &
google-chrome --no-sandbox --no-first-run --user-data-dir=$PWD/perfil --ozone-platform=wayland \
  --force-renderer-accessibility 'data:text/html,<title>Pagina</title><button style="position:absolute;left:50px;top:60px">Botao Web</button>' > chrome.log 2>&1 &
sleep 15
cat > dump.py <<'PY'
import gi; gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
def show(n, depth):
    try:
        role, name = n.get_role_name(), n.get_name()
        c = n.get_component_iface()
        if c and (depth < 3 or role in ("push button", "button", "label")):
            s, w = c.get_extents(Atspi.CoordType.SCREEN), c.get_extents(Atspi.CoordType.WINDOW)
            f = lambda r: (r.x, r.y, r.width, r.height)
            print("  " * depth, role, repr(name), "screen", f(s), "window", f(w))
        for i in range(min(n.get_child_count(), 40)):
            child = n.get_child_at_index(i)
            if child and depth < 14: show(child, depth + 1)
    except Exception as e: print("  " * depth, "erro", e)
d = Atspi.get_desktop(0)
for i in range(d.get_child_count()):
    a = d.get_child_at_index(i); print("APP", a.get_name(), a.get_process_id(), a.get_toolkit_name()); show(a, 0)
PY
cat > nodes.py <<'PY'
import json, subprocess
def walk(n):
    if n.get("pid"):
        print({k: n.get(k) for k in ("id", "pid", "name", "shell", "type", "border", "rect", "window_rect", "geometry", "deco_rect")})
    for c in n["nodes"] + n["floating_nodes"]: walk(c)
walk(json.loads(subprocess.check_output(["swaymsg", "-t", "get_tree", "-r"])))
PY
/usr/bin/python3 nodes.py; timeout 60 /usr/bin/python3 dump.py
cat > ask.py <<'PY'
import json, subprocess
p = subprocess.Popen(["target/release/deskgrip", "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def ask(i, method, params):
    p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": i, "method": method, "params": params}) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())
ask(0, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "sonda", "version": "1"}})
p.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
def call(tool, **args):
    r = ask(1, "tools/call", {"name": tool, "arguments": args})
    print("==", tool, args); print(r["result"]["content"][0]["text"] if "result" in r else r)
call("status")
call("windows", action="list")
for title in ["Gtk3 A", "Flutua Gtk3 B", "Flutua Gtk4", "Qt A", "Flutua Qt B", "Pagina"]:
    call("tree", window=title, selector="button")
call("tree", app="gtk3.py", selector="button")
call("tree", app="gtk3.py")
call("click", window="Gtk3 A", target="button[name='Botao Gtk3 A']")
call("click", window="Flutua Gtk3 B", target="button[name='Botao Flutua Gtk3 B']")
PY
timeout 120 /usr/bin/python3 ask.py
ls -l /dev/uinput
swaymsg exit
