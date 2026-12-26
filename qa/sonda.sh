dbus-update-activation-environment WAYLAND_DISPLAY DISPLAY SWAYSOCK XDG_CURRENT_DESKTOP XDG_RUNTIME_DIR
/usr/libexec/at-spi-bus-launcher --launch-immediately &
sleep 2
dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus org.freedesktop.DBus.Properties.Set \
  string:org.a11y.Status string:IsEnabled variant:boolean:true
echo "DISPLAY=$DISPLAY"; swaymsg -t get_version; swaymsg -t get_seats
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
from PyQt5.QtWidgets import *
a = QApplication([]); keep = []
for title in ["Qt A", "Flutua Qt B"]:
    w = QWidget(); w.setWindowTitle(title); w.resize(300, 200); w.move(100, 70)
    b = QPushButton("Botao " + title, w); b.move(50, 60); w.show(); keep.append(w)
a.exec()
PY
QT_QPA_PLATFORM=wayland QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1 /usr/bin/python3 qt.py &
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
echo "== cursor"
at() { /usr/bin/python3 - "$1" <<'PY'
import json, subprocess, sys
def walk(n):
    if n.get("name") == "deskgrip Fixture" and n.get("shell") == sys.argv[1]:
        print(int(n["rect"]["x"] + n["window_rect"]["x"] + 250), int(n["rect"]["y"] + n["window_rect"]["y"] + 26))
    for c in n["nodes"] + n["floating_nodes"]: walk(c)
walk(json.loads(subprocess.check_output(["swaymsg", "-t", "get_tree", "-r"])))
PY
}
click() { swaymsg "seat - cursor set $1 $2, seat - cursor press button1"; sleep 0.3; swaymsg "seat - cursor release button1"; sleep 1; }
click $(at xdg_shell); grep click f1.log; echo "sem ponteiro: $?"
wlrctl pointer move 1 1; swaymsg -t get_seats
click $(at xdg_shell); grep click f1.log; echo "depois do wlrctl: $?"
swaymsg "seat - cursor set $(at xdg_shell)"; wlrctl pointer click left; sleep 1; grep click f1.log; echo "clique do wlrctl: $?"
click $(at xwayland); grep click f2.log; echo "xwayland: $?"
tail -5 chrome.log
swaymsg exit
