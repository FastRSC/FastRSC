#!/bin/bash
# The schema bench (docs/schema.md §6) on a scratch Postgres 19. Every measurement starts on a fresh copy of a seeded
# database. Needs main's deployment jar (for Writes, PgCharacterStore and CharacterRow) and pgjdbc in it.
#   run.sh setup            the cluster, the three schemas' databases, seeded with 20,200 characters each
#   run.sh micro            each save kind on 200 characters, after a checkpoint and again
#   run.sh stream <name> <old|arr|rows> <intensity> <seconds> [setting=value ...]
#   run.sh series           every stream run of docs/schema.md §3.2 and §3.3, then login, logs, logs full and ceiling
#   run.sh login            the login's read on each schema
#   run.sh logs [full]      ten worlds' game log writers on each schema; full: on tables holding four hours of rows
#   run.sh ceiling          10,000 saves a second offered for 45 s on each schema
set -e
S=${SCRATCH:-${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}/scratch/schema}
PGB=${PGB:-/tmp/embedded-pg/PG-d8867147feeced6de6632541d19bf4c4/bin}
JH=${JAVA_HOME:-$HOME/.asdf/installs/java/temurin-27.0.1+0}
JAR=${JAR:-$S/main-02185ff-deployment.jar}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
MAIN=${MAIN:-$(cd "$(git -C "$REPO" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)}
INTEGRITY=${INTEGRITY:-$MAIN/.worktrees/integrity}
P="psql -h 127.0.0.1 -p 43391 -U postgres -q -v ON_ERROR_STOP=1"
CP=$S/classes:$JAR
gate() { # the box's memory gate before a JVM: the cgroup under 20 GiB
  while [ "$(cat /sys/fs/cgroup/memory.current)" -ge 21474836480 ]; do sleep 10; done
}
bench() { gate; "$JH/bin/java" -Xmx${XMX:-3g} -Dpg.data="$S/pgdata" -cp "$CP" fastrsc.backbone.store.SchemaBench "$@" 2>&1 | grep -v JAVA_TOOL; }
old_schema() { # the database: main's migrations (build1's V12 among them), integrity's V13
  for f in "$MAIN"/backbone/src/main/resources/fastrsc/backbone/db/V{1,2,3,4,5,6,7,8,9,10,11,12}__*.sql \
      "$INTEGRITY"/backbone/src/main/resources/fastrsc/backbone/db/V13__handovers.sql; do $P -f "$f" "$1"; done
}
stream() { # name schema intensity seconds [setting=value ...]
  local name=$1 schema=$2 intensity=$3 secs=$4; shift 4
  $P -c "ALTER SYSTEM RESET wal_compression" -c "ALTER SYSTEM SET checkpoint_timeout = '30s'" postgres
  for kv in "$@"; do $P -c "ALTER SYSTEM SET ${kv%%=*} = '${kv#*=}'" postgres; done
  $P -c "SELECT pg_reload_conf()" postgres >/dev/null
  fresh run_t ${schema}_s
  echo "=== $name $(date +%T) load $(cut -d' ' -f1-3 /proc/loadavg) mem $(( $(cat /sys/fs/cgroup/memory.current) / 1048576 )) MB settings: $*"
  bench stream run_t $schema 20000 30 "$secs" 80 "$intensity" true
}
prefill_logs() { # about four hours of rows at 289 a second, as a live day's tables hold by its afternoon
  $P -c "INSERT INTO chat_logs (world, time, sender, message) SELECT 1 + g % 10, 1789990000 + g / 289, 'c' || (1 + abs(hashint4(g)) % 20000), 'selling lobs noted gf' FROM generate_series(1, 4500000) g" logs_old
  $P -c "INSERT INTO private_message_logs (world, time, sender, message, reciever) SELECT 1 + g % 10, 1789990000 + g / 289, 'c' || (1 + abs(hashint4(g)) % 20000), 'where is the bank', 'c' || (1 + abs(hashint4(g + 7)) % 20000) FROM generate_series(1, 170000) g" logs_old
  $P -c "INSERT INTO generic_logs (world, time, message) SELECT 1 + g % 10, 1789990000 + g / 289, 'c' || (1 + abs(hashint4(g)) % 20000) || ' picked up 1 x Bones at 120, 650' FROM generate_series(1, 225000) g" logs_old
  $P -c "INSERT INTO trade_logs (world, time, player1, player2, player1_items, player2_items, player1_ip, player2_ip) SELECT 1 + g % 10, 1789990000 + g / 289, 'c' || (1 + abs(hashint4(g)) % 20000), 'c' || (1 + abs(hashint4(g + 3)) % 20000), '373:5,10:1000', '150:20', '10.0.0.1', '10.0.0.2' FROM generate_series(1, 105000) g" logs_old
  $P -c "INSERT INTO game_log (at_gs, world, kind, actor, target, message, detail) SELECT 1789990000 + g / 289, 1 + g % 10, CASE WHEN g % 100 < 90 THEN 'chat' WHEN g % 100 < 94 THEN 'private' WHEN g % 100 < 98 THEN 'generic' ELSE 'trade' END::log_kind, 1 + abs(hashint4(g)) % 20000, CASE WHEN g % 100 BETWEEN 90 AND 93 THEN 1 + abs(hashint4(g + 7)) % 20000 END, 'selling lobs noted gf', NULL FROM generate_series(1, 5000000) g" logs_new
  for d in logs_old logs_new; do $P -c "VACUUM ANALYZE" $d; done
}
fresh() { $P -c "DROP DATABASE IF EXISTS $1" -c "CREATE DATABASE $1 TEMPLATE $2 STRATEGY FILE_COPY" postgres; }
case "$1" in
  setup)
    mkdir -p "$S/classes"
    "$JH/bin/javac" -d "$S/classes" -cp "$JAR" "$REPO/tools/schema-bench/SchemaBench.java" "$REPO/tools/schema-bench/SnapshotBench.java"
    if [ ! -d "$S/pgdata" ]; then
      "$PGB/initdb" -D "$S/pgdata" -U postgres -A trust -E UTF8 --locale=C >/dev/null
      cat >> "$S/pgdata/postgresql.conf" <<CONF
port = 43391
listen_addresses = '127.0.0.1'
unix_socket_directories = '$S'
shared_buffers = 512MB
max_connections = 120
work_mem = 4MB
max_wal_size = 1GB
checkpoint_timeout = 30s
wal_keep_size = 4GB
synchronous_commit = on
track_io_timing = on
track_wal_io_timing = on
shared_preload_libraries = 'pg_stat_statements'
pg_stat_statements.track = all
pg_stat_statements.max = 5000
CONF
      "$PGB/pg_ctl" -D "$S/pgdata" -l "$S/pg.log" start -w
    fi
    for v in old arr rows; do
      $P -c "CREATE DATABASE ${v}_s" postgres
      $P -c "CREATE EXTENSION pg_stat_statements; CREATE EXTENSION pg_walinspect; CREATE EXTENSION pgstattuple" ${v}_s
      if [ $v = old ]; then old_schema old_s; else $P -f "$REPO/tools/schema-bench/new.sql" ${v}_s; fi
      bench seed ${v}_s $v 20200 -20000
    done ;;
  micro)
    for v in old arr rows; do
      fresh ${v}_m ${v}_s
      $P -At -c "SELECT format('ALTER TABLE %I SET (autovacuum_enabled = false);', relname) FROM pg_stat_user_tables JOIN pg_class ON pg_class.oid = relid WHERE relkind = 'r'" ${v}_m | $P ${v}_m
      echo "=== $v"; bench micro ${v}_m $v
    done ;;
  stream)
    shift; stream "$@" ;;
  series)
    { stream old-bench old 1.0 180; stream arr-bench arr 1.0 180; stream old-bench2 old 1.0 180; stream arr-bench2 arr 1.0 180
      stream old-busy old 3.0 180; stream arr-busy arr 3.0 180; stream rows-bench rows 1.0 180
      stream old-bench-pglz old 1.0 180 wal_compression=pglz; stream arr-bench-pglz arr 1.0 180 wal_compression=pglz
      stream old-bench-ckpt90 old 1.0 180 checkpoint_timeout=90s; stream arr-bench-ckpt90 arr 1.0 180 checkpoint_timeout=90s
      stream old-prop old 1.0 180 checkpoint_timeout=90s wal_compression=pglz; stream arr-prop arr 1.0 180 checkpoint_timeout=90s wal_compression=pglz
      stream old-r5 old 1.0 300 checkpoint_timeout=150s; stream arr-r5 arr 1.0 300 checkpoint_timeout=150s
      $P -c "ALTER SYSTEM RESET wal_compression" -c "ALTER SYSTEM SET checkpoint_timeout = '30s'" -c "SELECT pg_reload_conf()" postgres >/dev/null
    } > "$S/runs-$(date +%H%M).txt"
    "$0" login > "$S/login-1.txt"; "$0" logs > "$S/logs-1.txt"; "$0" logs full > "$S/logs-2.txt"; "$0" ceiling > "$S/ceiling-1.txt" ;;
  ceiling)
    for v in old arr; do fresh run_t ${v}_s; echo "=== ceiling-$v $(date +%T) load $(cut -d' ' -f1-3 /proc/loadavg)"
      XMX=4g bench stream run_t $v 20000 2 45 80 1.0 true; done ;;
  login)
    for v in old arr; do fresh ${v}_l ${v}_s; bench login ${v}_l $v 2000; done ;;
  logs)
    $P -c "DROP DATABASE IF EXISTS logs_old" -c "CREATE DATABASE logs_old" -c "DROP DATABASE IF EXISTS logs_new" -c "CREATE DATABASE logs_new" postgres
    old_schema logs_old; $P -f "$REPO/tools/schema-bench/new.sql" logs_new
    for d in logs_old logs_new; do $P -c "CREATE EXTENSION pg_stat_statements; CREATE EXTENSION pg_walinspect" $d; done
    if [ "$2" = full ]; then prefill_logs; echo "sizes: old $($P -At -c "SELECT pg_size_pretty(pg_database_size(current_database()))" logs_old) new $($P -At -c "SELECT pg_size_pretty(pg_database_size(current_database()))" logs_new)"; fi
    $P -c "ALTER SYSTEM SET checkpoint_timeout = '5min'" -c "SELECT pg_reload_conf()" postgres >/dev/null
    # main commits a batch as soon as rows wait (GameLogWriter.run): about six a second a world at the persist bench, so a drain each 160 ms
    bench logs logs_old old 10 120 160 1 false
    if [ "$2" != full ]; then $P -c "TRUNCATE chat_logs, private_message_logs, generic_logs, trade_logs" logs_old; fi
    bench logs logs_old old 10 120 1000 1 true; bench logs logs_new new 10 120 1000 1 true
    $P -c "ALTER SYSTEM SET checkpoint_timeout = '30s'" -c "SELECT pg_reload_conf()" postgres >/dev/null ;;
esac
