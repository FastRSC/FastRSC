#!/bin/bash
# The schema bench (docs/schema.md §6) on a scratch Postgres 19: the schema the migrations make, written and read by the
# store's own code. Every measurement starts on a fresh copy of the seeded database. Needs a deployment jar
# (:backbone:fatJar), whose store SchemaBench calls and whose pgjdbc it connects with.
#   run.sh setup            the cluster and the seeded database: N characters (20,000) with banks of 40 to 160, then 200 with
#                           banks of 1,200
#   run.sh micro            each save kind on 200 characters, after a checkpoint and again
#   run.sh stream <name> <intensity> <seconds> [setting=value ...]
#   run.sh series           the stream at the bench's mix (twice), busy and under each setting, then login, logs, logs full
#                           and ceiling
#   run.sh login            the login's read
#   run.sh logs [full]      ten worlds' game log writers; full: on a day already holding four hours of lines
#   run.sh ceiling          10,000 saves a second offered for 45 s
#   run.sh stop             the cluster stopped
set -eo pipefail
. "$(dirname "$0")/../lab-env.sh"
[ -n "${SCRATCH:-}" ] || need_var FASTRSC_DATA
S=${SCRATCH:-$FASTRSC_DATA/scratch/schema}
PGB=${PGB:-/tmp/embedded-pg/PG-d8867147feeced6de6632541d19bf4c4/bin}
JH=${JAVA_HOME:-$HOME/.asdf/installs/java/temurin-27.0.1+100000004}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
JAR=${JAR:-$REPO/backbone/build/libs/fastrsc-deployment.jar}
MIGRATIONS=$REPO/backbone/src/main/resources/fastrsc/backbone/db
N=${N:-20000}
PORT=${PORT:-43391}
P="psql -h 127.0.0.1 -p $PORT -U postgres -q -v ON_ERROR_STOP=1"
CP=$S/classes:$JAR
gate() { # the box's memory gate before a JVM: 4 GiB of the cgroup free
  local max; max=$(cat /sys/fs/cgroup/memory.max)
  [ "$max" = max ] && return
  while [ $(( $(cat /sys/fs/cgroup/memory.current) + 4294967296 )) -ge "$max" ]; do sleep 10; done
}
bench() { gate; "$JH/bin/java" -Xmx${XMX:-2g} -Dpg.port="$PORT" -Dpg.data="$S/pgdata" -cp "$CP" fastrsc.backbone.store.SchemaBench "$@" 2>&1 | grep -v JAVA_TOOL; }
migrate() { # the database: every migration, in order, each in one transaction as a boot runs those it finds missing
  for f in $(ls "$MIGRATIONS" | grep -E '^V[0-9]+__.*\.sql$' | sort -V); do $P -1 -f "$MIGRATIONS/$f" "$1"; done
}
stream() { # name intensity seconds [setting=value ...]
  local name=$1 intensity=$2 secs=$3; shift 3
  $P -c "ALTER SYSTEM RESET wal_compression" -c "ALTER SYSTEM SET checkpoint_timeout = '30s'" postgres
  for kv in "$@"; do $P -c "ALTER SYSTEM SET ${kv%%=*} = '${kv#*=}'" postgres; done
  $P -c "SELECT pg_reload_conf()" postgres >/dev/null
  fresh run_t seeded
  echo "=== $name $(date +%T) load $(cut -d' ' -f1-3 /proc/loadavg) mem $(( $(cat /sys/fs/cgroup/memory.current) / 1048576 )) MB settings: $*"
  bench stream run_t "$N" 30 "$secs" 80 "$intensity" true
}
fresh() { $P -c "DROP DATABASE IF EXISTS $1" -c "CREATE DATABASE $1 TEMPLATE $2 STRATEGY FILE_COPY" postgres; }
case "$1" in
  setup)
    mkdir -p "$S/classes"
    "$JH/bin/javac" -d "$S/classes" -cp "$JAR" "$REPO/tools/schema-bench/SchemaBench.java" "$REPO/tools/schema-bench/SnapshotBench.java"
    if [ ! -d "$S/pgdata" ]; then
      "$PGB/initdb" -D "$S/pgdata" -U postgres -A trust -E UTF8 --locale=C >/dev/null
      cat >> "$S/pgdata/postgresql.conf" <<CONF
port = $PORT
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
    fi
    "$PGB/pg_ctl" -D "$S/pgdata" status >/dev/null || "$PGB/pg_ctl" -D "$S/pgdata" -l "$S/pg.log" start -w
    $P -c "DROP DATABASE IF EXISTS seeded" -c "CREATE DATABASE seeded" postgres
    $P -c "CREATE EXTENSION pg_stat_statements; CREATE EXTENSION pg_walinspect; CREATE EXTENSION pgstattuple" seeded
    migrate seeded
    bench seed seeded "$N" 200 ;;
  micro)
    fresh micro_t seeded
    $P -At -c "SELECT format('ALTER TABLE %s SET (autovacuum_enabled = false);', s.relid::regclass) FROM pg_stat_user_tables s JOIN pg_class c ON c.oid = s.relid WHERE c.relkind = 'r'" micro_t | $P micro_t
    bench micro micro_t ;;
  stream)
    shift; stream "$@" ;;
  series)
    { stream bench 1.0 180; stream bench2 1.0 180; stream busy 3.0 180
      stream bench-pglz 1.0 180 wal_compression=pglz; stream bench-ckpt90 1.0 180 checkpoint_timeout=90s
      stream prop 1.0 180 checkpoint_timeout=90s wal_compression=pglz; stream r5 1.0 300 checkpoint_timeout=150s
      $P -c "ALTER SYSTEM RESET wal_compression" -c "ALTER SYSTEM SET checkpoint_timeout = '30s'" -c "SELECT pg_reload_conf()" postgres >/dev/null
    } > "$S/runs-$(date +%H%M).txt"
    "$0" login > "$S/login-1.txt"; "$0" logs > "$S/logs-1.txt"; "$0" logs full > "$S/logs-2.txt"; "$0" ceiling > "$S/ceiling-1.txt" ;;
  ceiling)
    fresh run_t seeded; echo "=== ceiling $(date +%T) load $(cut -d' ' -f1-3 /proc/loadavg)"
    XMX=3g bench stream run_t "$N" 2 45 80 1.0 true ;;
  login)
    fresh login_t seeded; bench login login_t 2000 ;;
  logs)
    $P -c "DROP DATABASE IF EXISTS logs_t" -c "CREATE DATABASE logs_t" postgres
    $P -c "CREATE EXTENSION pg_stat_statements; CREATE EXTENSION pg_walinspect" logs_t
    migrate logs_t
    $P -c "ALTER SYSTEM SET checkpoint_timeout = '5min'" -c "SELECT pg_reload_conf()" postgres >/dev/null
    # the store's game log writer drains once a second (GameLogWriter.PERIOD_NS)
    bench logs logs_t 10 120 1000 1 "$([ "$2" = full ] && echo true || echo false)"
    $P -c "ALTER SYSTEM SET checkpoint_timeout = '30s'" -c "SELECT pg_reload_conf()" postgres >/dev/null ;;
  stop)
    "$PGB/pg_ctl" -D "$S/pgdata" stop -m fast ;;
esac
