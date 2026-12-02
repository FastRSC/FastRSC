#!/usr/bin/env bash
# fastrsc-backup: one consistent dump of the deployment's database (docs/deploy.md, Backups).
#
#   fastrsc-backup            dump the database to $FASTRSC_BACKUP_DIR and prune old dumps
#
# pg_dump reads one snapshot, so the dump is consistent while the worlds run: every character, session, clan and bus row
# as of one moment. It is checked by reading its table of contents back before it takes its final name, so a dump with
# the final name is whole. Restoring it rolls every character back to that moment (fastrsc-restore).
#
# Settings, from the environment (the systemd unit reads them from /etc/fastrsc/backup.env):
#   FASTRSC_DB                 the deployment's database (default fastrsc)
#   FASTRSC_BACKUP_DIR         where dumps go (default /var/backups/fastrsc)
#   FASTRSC_BACKUP_KEEP_DAYS   dumps older than this many days are deleted after a good dump (default 14; 0 keeps all)
#   PGHOST, PGPORT, PGUSER, PGPASSFILE   libpq's own: how pg_dump reaches the database
set -euo pipefail

db=${FASTRSC_DB:-fastrsc}
dir=${FASTRSC_BACKUP_DIR:-/var/backups/fastrsc}
keep=${FASTRSC_BACKUP_KEEP_DAYS:-14}

if [[ $# -ne 0 ]]; then
    echo "usage: fastrsc-backup (settings from the environment; see the script's header)" >&2
    exit 2
fi
if ! [[ $keep =~ ^[0-9]+$ ]]; then
    echo "FASTRSC_BACKUP_KEEP_DAYS is a whole number of days, not $keep" >&2
    exit 2
fi

umask 077
mkdir -p "$dir"
stamp=$(date -u +%Y%m%dT%H%M%SZ)
out="$dir/$db-$stamp.dump"
partial="$dir/.$db-$stamp.dump.partial"
trap 'rm -f -- "$partial"' EXIT

started=$(date +%s)
pg_dump --format=custom --no-password --file="$partial" "$db"
# A dump that cannot be listed back is not kept.
pg_restore --list "$partial" >/dev/null
mv -- "$partial" "$out"
sha256sum -- "$out" | sed 's|  .*/|  |' >"$out.sha256"

if [[ $keep -gt 0 ]]; then
    find "$dir" -maxdepth 1 -type f \( -name "$db-*.dump" -o -name "$db-*.dump.sha256" \) -mtime +"$keep" -print -delete
fi

echo "fastrsc-backup: $out ($(du -h -- "$out" | cut -f1), $(($(date +%s) - started)) s)"
