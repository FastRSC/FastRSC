#!/usr/bin/env bash
# fastrsc-restore: a dump from fastrsc-backup into a database of its own, then, if asked, in place of the deployment's
# (docs/deploy.md, Restoring).
#
#   fastrsc-restore <dump>              restore into <db>_restored_<stamp> and report what it holds
#   fastrsc-restore <dump> --replace    the same, then rename the deployment's database to <db>_before_<stamp> and the
#                                       restored one to <db>; every world must be stopped
#
# The deployment's database is never written: the dump goes into a new one, in one transaction, so a restore that fails
# leaves nothing behind but an empty database it names. --replace refuses while any world of the deployment is up with a
# fresh heartbeat, or while anything is connected to the database. The old database is kept under its new name; drop it
# by hand once the restored one has been checked.
#
# After a restore every character is as it was when the dump was taken, sessions included: the worlds' next boot reaps
# the instances the dump still has up (their heartbeats are stale), which frees every session. An import made after the
# dump is gone with its provenance row, so that source character can be imported again.
#
# Settings, from the environment:
#   FASTRSC_DB         the deployment's database (default fastrsc)
#   FASTRSC_DB_OWNER   the role that owns its tables, which the restored tables are made by (default fastrsc)
#   PGHOST, PGPORT, PGUSER, PGPASSFILE   libpq's own; PGUSER needs CREATEDB and membership in FASTRSC_DB_OWNER
set -euo pipefail

db=${FASTRSC_DB:-fastrsc}
owner=${FASTRSC_DB_OWNER:-fastrsc}

usage() {
    echo "usage: fastrsc-restore <dump> [--replace]" >&2
    exit 2
}
[[ $# -ge 1 && $# -le 2 ]] || usage
dump=$1
replace=false
if [[ $# -eq 2 ]]; then
    [[ $2 == --replace ]] || usage
    replace=true
fi
[[ -f $dump ]] || { echo "no dump at $dump" >&2; exit 2; }

if [[ -f $dump.sha256 ]]; then
    (cd -- "$(dirname -- "$dump")" && sha256sum --check --quiet -- "$(basename -- "$dump").sha256")
fi
pg_restore --list "$dump" >/dev/null

q() {
    psql --no-psqlrc --no-password --quiet --tuples-only --no-align --set=ON_ERROR_STOP=1 "$@"
}

connected() {
    q --dbname=postgres --command="SELECT count(*) FROM pg_stat_activity WHERE datname = '$db' AND pid <> pg_backend_pid()"
}

if $replace; then
    if [[ $(q --dbname="$db" --command="SELECT to_regclass('worlds') IS NOT NULL") == t ]]; then
        up=$(q --dbname="$db" --command="SELECT string_agg(number || ' (' || name || ')', ', ' ORDER BY number) FROM worlds
            WHERE up AND heartbeat > now() - interval '2 minutes'")
        if [[ -n $up ]]; then
            echo "worlds still up on $db: $up. Stop every realm first (systemctl stop 'fastrsc@*')." >&2
            exit 1
        fi
    fi
    if [[ $(connected) != 0 ]]; then
        echo "$(connected) connection(s) to $db (a world, the importer, a psql?); stop them first. Nothing restored." >&2
        exit 1
    fi
fi

stamp=$(date -u +%Y%m%dT%H%M%SZ)
target="${db}_restored_$stamp"
q --dbname=postgres --command="CREATE DATABASE \"$target\" OWNER \"$owner\" TEMPLATE template0 ENCODING 'UTF8'"
pg_restore --no-password --exit-on-error --single-transaction --no-owner --role="$owner" --dbname="$target" "$dump"

echo "fastrsc-restore: $dump restored into $target:"
q --dbname="$target" --field-separator=' ' --command="
    SELECT 'migrations', string_agg(name, ',' ORDER BY name) FROM schema_migrations
    UNION ALL SELECT 'accounts', count(*)::text FROM accounts
    UNION ALL SELECT 'characters', count(*)::text FROM characters
    UNION ALL SELECT 'sessions held', (xpath('/row/n/text()', query_to_xml('SELECT count(*) AS n FROM '
        || coalesce(to_regclass('game_sessions'), to_regclass('sessions')) || ' WHERE world IS NOT NULL', false, true, '')))[1]::text
    UNION ALL SELECT 'imports', count(*)::text FROM imports
    UNION ALL SELECT 'last save', coalesce(max(saved_at)::text, 'none') FROM characters" | sed 's/^/  /'

if ! $replace; then
    echo "The deployment's database $db is untouched. To put the restored one in its place, stop every realm and run"
    echo "  fastrsc-restore $dump --replace"
    echo "or rename by hand; drop $target when it is not wanted."
    exit 0
fi

others=$(connected)
if [[ $others != 0 ]]; then
    echo "$others connection(s) to $db remain (a world, the importer, a psql?); nothing renamed. $target is kept." >&2
    exit 1
fi
before="${db}_before_$stamp"
q --dbname=postgres --command="ALTER DATABASE \"$db\" RENAME TO \"$before\"" --command="ALTER DATABASE \"$target\" RENAME TO \"$db\""
echo "fastrsc-restore: $db is now the restored database; the one it replaced is $before (drop it once checked)."
