#!/usr/bin/env bash
# compare.sh <out>: the window against the stand-in site (standin/site.py) on this machine, for launcher-gui.yml: its own
# snapshots (sign-in, characters, the settings, the splash; at scale 1 and 2), the screen with it on it, and its
# start-up, memory and size, in <out>/metrics.txt. Run from the tree's root, the window, fastrsc-cli and fastrsc-release
# built for release.
set -uo pipefail
out=$1
mkdir -p "$out"
out=$(cd "$out" && pwd)
root=$(pwd)
exe=
case $(uname -s) in
  MINGW* | MSYS* | CYGWIN*) os=windows; exe=.exe; py=python ;;
  Darwin) os=macos; py=python3 ;;
  *) os=linux; py=python3 ;;
esac
gui=${GUI:-$root/launcher-gui-rs/target/release/fastrsc-gui$exe}
cli=${CLI:-$root/launcher-rs/target/release/fastrsc-cli$exe}
release_tool=${RELEASE_TOOL:-$root/launcher-rs/target/release/fastrsc-release$exe}
work=$(mktemp -d)
port=47711
metrics=$out/metrics.txt
: > "$metrics"
say() { printf '%s\n' "$*" | tee -a "$metrics"; }
native() { if [[ $os == windows ]]; then cygpath -w "$1"; else printf '%s' "$1"; fi; }

shot_screen() {
  case $os in
    windows)
      powershell -NoProfile -Command "Add-Type -AssemblyName System.Windows.Forms,System.Drawing;
        \$b = [System.Windows.Forms.SystemInformation]::VirtualScreen;
        \$i = New-Object System.Drawing.Bitmap \$b.Width, \$b.Height;
        \$g = [System.Drawing.Graphics]::FromImage(\$i); \$g.CopyFromScreen(\$b.Left, \$b.Top, 0, 0, \$i.Size);
        \$i.Save('$(native "$out/$1.png")')" || say "screen $1: not taken"
      ;;
    macos) screencapture -x "$out/$1.png" || say "screen $1: not taken" ;;
    *) ;;
  esac
}

# The resident memory of process <pid> (its program named <name>, for Windows) and of its children, in MiB.
memory() {
  local pid=$1 name=$2 p
  case $os in
    windows)
      powershell -NoProfile -Command "Get-Process -Name $name,fastrsc-cli -ErrorAction SilentlyContinue | ForEach-Object {
        '{0} working_set={1:N1} private={2:N1}' -f \$_.ProcessName, (\$_.WorkingSet64/1MB), (\$_.PrivateMemorySize64/1MB) }"
      ;;
    *)
      for p in "$pid" $(pgrep -P "$pid"); do
        printf '%s rss=%.1f\n' "$(ps -o comm= -p "$p" | xargs basename)" "$(echo "$(ps -o rss= -p "$p") / 1024" | bc -l)"
      done
      ;;
  esac
}

# Process <pid> stopped; its fastrsc-cli ends with it.
stop() {
  kill "$1" 2> /dev/null
  wait "$1" 2> /dev/null
  sleep 1
}

site() {
  if [[ -n ${site_pid:-} ]]; then kill "$site_pid" 2> /dev/null; wait "$site_pid" 2> /dev/null; fi
  "$py" -I "$root/launcher-gui-rs/standin/site.py" "$port" --release-dir "$(native "$work/rel")" "$@" > "$work/site.log" 2>&1 &
  site_pid=$!
  for _ in $(seq 50); do curl -fs "http://127.0.0.1:$port/api/site" > /dev/null && return; sleep 0.2; done
  say "the stand-in site did not start"; cat "$work/site.log"
}

home() {
  rm -rf "$work/$1"
  mkdir -p "$work/$1/config"
  printf 'port.kimchi=47901\nport.radium=47902\n' > "$work/$1/config/settings.properties"
  native "$work/$1"
}

wait_file() {
  for _ in $(seq "$2"); do [[ -f $1 ]] && return 0; sleep 0.2; done
  return 1
}

# A release signed by a key of its own, with two clients.
mkdir -p "$work/rel"
key=$("$release_tool" keygen "$(native "$work/rel.key")")
zero=$(printf '0%.0s' $(seq 64))
cat > "$work/rel/release.json" << EOF
{"format":1,"serial":1,"tag":"v1","runtimes":[],"clients":[{"id":"idlersc","name":"IdleRSC","version":"1","main":"IdleRSC.jar","realms":[],"artifacts":[{"asset":"idlersc.zip","sha256":"$zero","size":1}]},{"id":"rsc-c","name":"rsc-c","version":"1","main":"rsc-c","realms":["authentic"],"artifacts":[{"asset":"rsc-c.zip","sha256":"$zero","size":1}]}]}
EOF
"$release_tool" sign "$(native "$work/rel.key")" "$(native "$work/rel/release.json")" > /dev/null
common=(--site "http://127.0.0.1:$port" --release "http://127.0.0.1:$port/release/" --trust-key "$key")

say "os=$os $(uname -m)"
say "size fastrsc-gui=$(wc -c < "$gui") fastrsc-cli=$(wc -c < "$cli")"

# The window's own snapshots, at each scale, the sign-in approved once it shows.
for scale in 1 2; do
  for delay in 0 2; do
    site --approve never --release-delay "$delay"
    dir=$out/rust-$scale$([[ $delay == 0 ]] || echo -splash)
    SLINT_SCALE_FACTOR=$scale "$gui" --cli "$(native "$cli")" --home "$(home "r$scale$delay")" "${common[@]}" \
      --shots "$(native "$dir")" --quit-after-shots > "$dir.log" 2>&1 &
    p=$!
    wait_file "$dir/signin.png" 150 && curl -fs -X POST "http://127.0.0.1:$port/standin/approve" > /dev/null
    wait_file "$dir/settings.png" 100
    sleep 1
    stop "$p"
    say "rust scale $scale delay $delay: $(grep -h 'window shown' "$dir.log")"
  done
done

# Each window idle on the screen, signed in: its memory and the screen.
site --approve now
"$gui" --cli "$(native "$cli")" --home "$(home rust-idle)" "${common[@]}" > "$work/rust-idle.log" 2>&1 &
p=$!
sleep 10
shot_screen screen-rust
say "rust idle: $(grep -h 'window shown' "$work/rust-idle.log")"
memory "$p" fastrsc-gui | while read -r l; do say "rust idle $l"; done
stop "$p"

kill "$site_pid" 2> /dev/null; wait "$site_pid" 2> /dev/null; fi
  "$py" -I "$root/launcher-gui-rs/standin/site.py" "$port" --release-dir "$(native "$work/rel")" "$@" > "$work/site.log" 2>&1 &
  site_pid=$!
  for _ in $(seq 50); do curl -fs "http://127.0.0.1:$port/api/site" > /dev/null && return; sleep 0.2; done
  say "the stand-in site did not start"; cat "$work/site.log"
}

home() {
  rm -rf "$work/$1"
  mkdir -p "$work/$1/config"
  printf 'port.kimchi=47901\nport.radium=47902\n' > "$work/$1/config/settings.properties"
  native "$work/$1"
}

wait_file() {
  for _ in $(seq "$2"); do [[ -f $1 ]] && return 0; sleep 0.2; done
  return 1
}

# A release signed by a key of its own, with two clients.
mkdir -p "$work/rel"
key=$("$release_tool" keygen "$(native "$work/rel.key")")
zero=$(printf '0%.0s' $(seq 64))
cat > "$work/rel/release.json" << EOF
{"format":1,"serial":1,"tag":"v1","runtimes":[],"clients":[{"id":"idlersc","name":"IdleRSC","version":"1","main":"IdleRSC.jar","realms":[],"artifacts":[{"asset":"idlersc.zip","sha256":"$zero","size":1}]},{"id":"rsc-c","name":"rsc-c","version":"1","main":"rsc-c","realms":["authentic"],"artifacts":[{"asset":"rsc-c.zip","sha256":"$zero","size":1}]}]}
EOF
"$release_tool" sign "$(native "$work/rel.key")" "$(native "$work/rel/release.json")" > /dev/null
common=(--site "http://127.0.0.1:$port" --release "http://127.0.0.1:$port/release/" --trust-key "$key")

say "os=$os $(uname -m)"
say "size fastrsc-gui=$(wc -c < "$gui") fastrsc-cli=$(wc -c < "$cli")"

# The window's own snapshots, at each scale, the sign-in approved once it shows.
for scale in 1 2; do
  for delay in 0 2; do
    site --approve never --release-delay "$delay"
    dir=$out/rust-$scale$([[ $delay == 0 ]] || echo -splash)
    SLINT_SCALE_FACTOR=$scale "$gui" --cli "$(native "$cli")" --home "$(home "r$scale$delay")" "${common[@]}" \
      --shots "$(native "$dir")" --quit-after-shots > "$dir.log" 2>&1 &
    p=$!
    wait_file "$dir/signin.png" 150 && curl -fs -X POST "http://127.0.0.1:$port/standin/approve" > /dev/null
    wait_file "$dir/settings.png" 100
    sleep 1
    stop "$p"
    say "rust scale $scale delay $delay: $(grep -h 'window shown' "$dir.log")"
  done
done

# Each window idle on the screen, signed in: its memory and the screen.
site --approve now
"$gui" --cli "$(native "$cli")" --home "$(home rust-idle)" "${common[@]}" > "$work/rust-idle.log" 2>&1 &
p=$!
sleep 10
shot_screen screen-rust
say "rust idle: $(grep -h 'window shown' "$work/rust-idle.log")"
memory "$p" fastrsc-gui | while read -r l; do say "rust idle $l"; done
stop "$p"

for scale in 1 2; do
  site --approve never
  # The packages' options (tools/launcher/package).
  opts=(-XX:+UseSerialGC -XX:MaxNewSize=16m -XX:MinHeapFreeRatio=10 -XX:MaxHeapFreeRatio=30 -XX:+UseCompactObjectHeaders
    -Dfastrsc.cli="$(native "$cli")")
  [[ $scale == 1 ]] || opts+=(-Dsun.java2d.uiScale=2)
  java "${opts[@]}" -jar "$jar" --home "$(home "java$scale")" "${common[@]}" > "$work/java$scale.log" 2>&1 &
  p=$!
  sleep 8
  shot_screen "screen-java-$scale-signin"
  curl -fs -X POST "http://127.0.0.1:$port/standin/approve" > /dev/null
  sleep 5
  shot_screen "screen-java-$scale-main"
  if [[ $scale == 1 ]]; then
    sleep 5
    memory "$p" java | while read -r l; do say "java idle $l"; done
  fi
  stop "$p"
done

kill "$site_pid" 2> /dev/null
cat "$metrics"
