#!/bin/bash
# gh-share.sh: one shard of the rerecord workflow (.github/workflows/rerecord.yml): its rows of the plan recorded again
# on the reference jar, then each new file replayed into that jar. Everything it prints reads recorded content: the
# workflow pipes it through age, and only gh-rerecord.py counts reaches the public log.
#
#   ROWS=<this shard's rows of the runner plan> JAR=<reference jar> RERECORD=<rerecord's install> RREC=<rrec's install>
#   REC=<the full set's decrypted clone, or empty> SENT=<the sent sources' directory> X=<data roots' directory>
#   RES=<results directory> LANES=<rows at once> HEAP=<-Xmx> TIMEOUT=<seconds a row> [VERIFY=1] tools/rerecord/gh-share.sh
#
# A row (gh-rerecord.py prepare): id, mode, out, source (rec:<path in REC> or sent:<path in SENT>), its SHA-256,
# client, sequence, suffix, overrides, root (plain or custom-<recipe>), zstd, scenario, ticks, zone, locale. A
# rerecord row runs tools/rerecord's Rerecord, a hostile or members row its Hostile or Members, each on the jar's own
# data root (--data-root) in the source META's zone and locale, as the boot requires (Boot.placeRefusal). A source whose
# SHA-256 is not the plan's fails its row (exit 98). A file whose old copy is stored in zstd is recompressed (rrec
# recompress, level 19), so the corpus is stored as it was.
#
# Writes RES/files/<out>, RES/results/<id>.json (id, out, mode, exit, seconds, the RESULT line), RES/logs/<id>/ for a
# row that failed or had problems, RES/share.json; with VERIFY=1, RES/verify/<zone>.txt, rrec verify's report of the
# new files replayed into the jar (--fresh-loaders, as gh-shard.sh replays into a reference jar).
set -uo pipefail
: "${ROWS:?}" "${JAR:?}" "${RERECORD:?}" "${RREC:?}" "${SENT:?}" "${X:?}" "${RES:?}" "${LANES:?}" "${HEAP:?}" "${TIMEOUT:?}"
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$RES/files" "$RES/results" "$RES/logs"
read -r PLAIN CUSTOM < <(python3 -I "$here/gh-rerecord.py" roots "$JAR" "$X")
[ -d "$PLAIN" ] && [ -d "$CUSTOM" ] || { echo "no data roots made from $JAR"; exit 1; }
# Names resolve from this file alone, so a lookup of a name that is no host fails at once, as on the recording
# machine: the reference's internet check resolves monitor_ip every tick (Server.java:1141), and an explorer's staff
# command sets it to a player's name; a runner's resolver takes seconds to give up, and the tick times out.
printf '127.0.0.1 localhost\n::1 localhost\n' > "$RES/hosts"
export JAR RERECORD RREC REC SENT RES HEAP TIMEOUT PLAIN CUSTOM

one() {
  local id mode out src sha client seq suffix ov root zstd scen ticks zone locale
  IFS=$'\t' read -r id mode out src sha client seq suffix ov root zstd scen ticks zone locale <<< "$1"
  [ "$suffix" = - ] && suffix=
  [ "$ov" = - ] && ov=
  case $src in
    rec:*) src=${REC:?}/${src#rec:} ;;
    sent:*) src=$SENT/${src#sent:} ;;
  esac
  local dir=$CUSTOM
  [ "$root" = plain ] && dir=$PLAIN
  local dst=$RES/files/$out log=$RES/logs/$id java=$JAVA_HOME/bin/java
  local opts="-Xmx$HEAP -Djdk.net.hosts.file=$RES/hosts"
  if [ "$zone" != - ]; then opts="$opts -Duser.timezone=$zone"; export TZ=$zone; fi
  if [ "$locale" != - ]; then
    local country=${locale#*-}
    [ "$country" = "$locale" ] && country=
    opts="$opts -Duser.language=${locale%%-*}${country:+ -Duser.country=$country}"
  fi
  mkdir -p "$(dirname "$dst")" "$log"
  local t0 t1 rc
  t0=$(date +%s.%N)
  if [ ! -f "$src" ] || [ "$(sha256sum < "$src" | cut -d' ' -f1)" != "$sha" ]; then
    echo "row $id: its source is not the one planned" > "$log.out"
    rc=98
  else
    case $mode in
      rerecord)
        # shellcheck disable=SC2086
        JAVA_OPTS=$opts timeout "$TIMEOUT" "$RERECORD/bin/rerecord" --data-root "$dir" "$src" "$JAR" "$dst" "$log" \
          "$suffix" "$seq" "$client" $ov > "$log.out" 2>&1 < /dev/null ;;
      hostile | members)
        local cls=Hostile
        [ "$mode" = members ] && cls=Members
        # shellcheck disable=SC2086
        timeout "$TIMEOUT" "$java" $opts -XX:MaxMetaspaceSize=1g --enable-native-access=ALL-UNNAMED \
          --add-exports java.base/jdk.internal.vm=ALL-UNNAMED -cp "$RERECORD/lib/*" "fastrsc.tools.rerecord.$cls" \
          --data-root "$dir" "$src" "$JAR" "$(dirname "$dst")" "$log" "$scen" > "$log.out" 2>&1 < /dev/null ;;
      *) echo "row $id: no mode $mode" > "$log.out"; false ;;
    esac
    rc=$?
  fi
  t1=$(date +%s.%N)
  if [ $rc = 0 ] && [ "$zstd" = 1 ] && [ -f "$dst" ]; then
    "$java" -cp "$RERECORD/lib/*" fastrsc.harness.cli.Rrec recompress --level 19 "$dst" >> "$log.out" 2>&1 < /dev/null || rc=97
  fi
  [ $rc = 0 ] && [ ! -f "$dst" ] && rc=96
  local line
  line=$(grep -m1 '^RESULT ' "$log.out" | sed 's/^RESULT //')
  printf '{"id":%s,"out":"%s","mode":"%s","exit":%s,"secs":%s,"recompress":%s,"result":%s}\n' "$id" "$out" "$mode" "$rc" \
    "$(awk -v a="$t0" -v b="$t1" 'BEGIN { printf "%.1f", b - a }')" \
    "$(awk -v a="$t1" -v b="$(date +%s.%N)" 'BEGIN { printf "%.1f", b - a }')" "${line:-null}" > "$RES/results/$id.json"
  if [ $rc = 0 ] && { [ "$mode" != rerecord ] || [[ $line == *'"problems":[]'* ]]; }; then
    rm -rf "$log" "$log.out"
  fi
}
export -f one

t0=$(date +%s)
# Longest first, so the last lane to finish is a short one.
sort -t$'\t' -k13,13nr "$ROWS" | xargs -d '\n' -r -P "$LANES" -I{} bash -c 'one "$1"' _ {}
printf '{"cores":%s,"lanes":%s,"heap":"%s","rows":%s,"secs":%s}\n' "$(nproc)" "$LANES" "$HEAP" "$(grep -c . "$ROWS")" \
  "$(($(date +%s) - t0))" > "$RES/share.json"
echo "recorded: $(python3 -I "$here/gh-rerecord.py" counts "$RES" || true)"

[ "${VERIFY:-}" = 1 ] || exit 0
mkdir -p "$RES/verify"
# One rrec verify a zone and locale: a replay boots in its recording's or is refused.
while IFS=$'\t' read -r zone locale; do
  mapfile -t files < <(awk -F'\t' -v z="$zone" -v l="$locale" '$14 == z && $15 == l { print $1 "\t" $3 }' "$ROWS" |
    while IFS=$'\t' read -r id out; do
      grep -q '"exit":0' "$RES/results/$id.json" && [ -f "$RES/files/$out" ] && echo "$RES/files/$out"
    done)
  [ ${#files[@]} -gt 0 ] || continue
  opts="-Xmx4g"
  [ "$zone" != - ] && opts="$opts -Duser.timezone=$zone"
  if [ "$locale" != - ]; then
    country=${locale#*-}
    [ "$country" = "$locale" ] && country=
    opts="$opts -Duser.language=${locale%%-*}${country:+ -Duser.country=$country}"
  fi
  name=$(printf '%s %s' "$zone" "$locale" | tr -c 'A-Za-z0-9\n' _)
  echo "=== verify ${#files[@]} file(s) in $zone, $locale"
  ( [ "$zone" != - ] && export TZ=$zone
    RREC_OPTS=$opts "$RREC/bin/rrec" verify --no-dump --fresh-loaders --target "$JAR" --jobs "$LANES" \
      --log-dir "$RES/verify/logs-$name" --data-root "$PLAIN" --data-root "$CUSTOM" "${files[@]}" 2>&1 ) |
    tee "$RES/verify/$name.txt"
done < <(cut -f14,15 "$ROWS" | sort -u)
echo "verified: $(python3 -I "$here/gh-rerecord.py" counts "$RES" || true)"
