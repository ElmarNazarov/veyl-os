#!/bin/bash
# Runs as root inside the test machine and reports on the serial port.
# The login prompt of the port would cut this script off.
systemctl mask --runtime --now serial-getty@ttyAMA0.service
exec >/dev/ttyAMA0 2>&1
export HOME=/root PATH=/usr/bin
echo "TEST started"
systemctl is-system-running --wait
systemctl --failed --no-legend --plain | sed 's/^/TEST failed unit: /'
echo "TEST page size $(getconf PAGE_SIZE), $(sed -n 's/^PRETTY_NAME=//p' /etc/os-release), SELinux $(getenforce), name $(hostname)"
for program in claude codex veylctl node uv qs; do
  echo "TEST $program: $("$program" --version 2>&1 | head -n 1)"
done
until pgrep -x qs >/dev/null || pgrep -x tuigreet >/dev/null; do sleep 2; done
sleep 60
echo "TEST login screen: $(pgrep -lx 'qs|tuigreet' | tr '\n' ' ')"
echo "TEST picture login"
sleep 20
# The way of the login screen itself: its user, its socket.
answer="$(runuser -u greetd -- python3 -c '
import json, socket
service = socket.socket(socket.AF_UNIX)
service.connect("/run/greetd-setup.sock")
user = {"language": "ru", "login": "tester", "name": "Tester", "password": "veyl-test"}
service.sendall(json.dumps(user).encode() + b"\n")
print(service.makefile().readline())')"
echo "TEST first user: $answer"
printf '%s\n' '[initial_session]' 'command = "/usr/libexec/veyl/session"' 'user = "tester"' \
  >>/etc/greetd/config.toml
rm -f /run/greetd.run
systemctl restart greetd
as_tester=(runuser -u tester -- env "XDG_RUNTIME_DIR=/run/user/$(id -u tester)")
for _ in $(seq 60); do
  sleep 5
  "${as_tester[@]}" systemctl --user is-active --quiet veyl-shell.service && break
done
sleep 90
"${as_tester[@]}" veylctl status | sed 's/^/TEST status: /'
"${as_tester[@]}" veylctl doctor | sed 's/^/TEST doctor: /'
"${as_tester[@]}" systemctl --user --failed --no-legend --plain | sed 's/^/TEST failed user unit: /'
journalctl -b -q -t audit -g 'avc:.*denied' -n 5 -o cat | sed 's/^/TEST denied: /'
echo "TEST picture desktop"
sleep 20
echo "TEST end"
systemctl poweroff
