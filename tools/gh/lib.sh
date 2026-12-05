# The helpers gh-replays and gh-check share, sourced: the private repository a lab branch's tree and other private
# files go to, age-encrypted, and the workflow runs started from here.
#
# The sourcing script sets TOOL (its name, for messages and its last-run file) and WF (its workflow's file name) first.
# GH_REPLAYS_REPO is the repository the workflows run in (default FastRSC/FastRSC); RECORDINGS_URL the private
# repository, pushed to with git's own credentials (default https://github.com/FastRSC/replay-recordings.git);
# FASTRSC_REPLAYS_KEY the age key the runs' output is encrypted to (default ~/.config/fastrsc-replays/age.key), beside
# which recordings.pub and age.pub are the recipients of what is pushed.
REPO=${GH_REPLAYS_REPO:-FastRSC/FastRSC}
URL=${RECORDINGS_URL:-https://github.com/FastRSC/replay-recordings.git}
KEY=${FASTRSC_REPLAYS_KEY:-$HOME/.config/fastrsc-replays/age.key}
KEYS=$(dirname "$KEY")
# The src/, sel/ and ref/ branches a run pushes are deleted this many days after.
KEEP_DAYS=7
# GitHub refuses a file over 100 MB.
MAX_FILE=$((100 * 1024 * 1024))
SCRATCH=$(mktemp -d)
trap 'rm -rf "$SCRATCH"' EXIT

die() { echo "$TOOL: $*" >&2; exit 1; }

# The run `run` last started from this checkout: kept in its git directory, so each worktree has its own.
last_file() {
  local g
  if g=$(git rev-parse --absolute-git-dir 2>/dev/null); then
    echo "$g/$TOOL-last-run"
  else
    echo "${XDG_STATE_HOME:-$HOME/.local/state}/$TOOL-last-run"
  fi
}

latest() {  # latest [status]: the newest run's id, of that status if given
  local q=(run list -R "$REPO" --workflow "$WF" -L 1 --json databaseId --jq '.[0].databaseId')
  [ -n "${1:-}" ] && q+=(--status "$1")
  gh "${q[@]}"
}

default_run() {  # default_run [status]: the run `run` last started from here, else the latest (of that status)
  local f
  f=$(last_file)
  if [ -s "$f" ]; then cat "$f"; else latest "${1:-}"; fi
}

out_dir() {  # out_dir <run>: where a fetched run's files go
  local data=${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}
  [ -d "$data" ] || data=$PWD/build
  echo "$data/$TOOL/$1"
}

recipients() {  # the recipients of what is pushed: the workflow's key and the logs' key
  local r
  for r in recordings.pub age.pub; do [ -f "$KEYS/$r" ] || die "no recipients file $KEYS/$r"; done
  echo "-R $KEYS/recordings.pub -R $KEYS/age.pub"
}

# push_private <branch> <message> <name>=<file>...: one orphan commit on <branch> of the private repository, each file
# age-encrypted to <name>.age, and INDEX, plaintext, naming each one's plaintext SHA-256 and bytes
# (tools/replays/open-recordings reads it; a <name> ending .tar is unpacked).
push_private() {
  local branch=$1 msg=$2
  shift 2
  local tmp rcpt
  rcpt=$(recipients)
  tmp=$(mktemp -d -p "$SCRATCH")
  git init -q --bare "$tmp/git"
  printf '# path\tplaintext sha256\tplaintext bytes\n' > "$tmp/INDEX"
  : > "$tmp/tree"
  local pair name plain oid
  for pair in "$@"; do
    name=${pair%%=*} plain=${pair#*=}
    # shellcheck disable=SC2086
    age -e $rcpt -o "$tmp/enc" "$plain"
    [ "$(stat -c %s "$tmp/enc")" -le "$MAX_FILE" ] || die "$name is over the 100 MB GitHub takes"
    oid=$(git --git-dir "$tmp/git" hash-object -w "$tmp/enc")
    printf '%s.age\t%s\t%s\n' "$name" "$(sha256sum < "$plain" | cut -d' ' -f1)" "$(stat -c %s "$plain")" >> "$tmp/INDEX"
    printf '100644 blob %s\t%s.age\n' "$oid" "$name" >> "$tmp/tree"
  done
  oid=$(git --git-dir "$tmp/git" hash-object -w "$tmp/INDEX")
  printf '100644 blob %s\tINDEX\n' "$oid" >> "$tmp/tree"
  local tree commit
  tree=$(git --git-dir "$tmp/git" mktree < "$tmp/tree")
  commit=$(git --git-dir "$tmp/git" -c user.name='fastrsc replays' -c user.email=replays@fastrsc.invalid \
    commit-tree "$tree" -m "$msg")
  git --git-dir "$tmp/git" push -q "$URL" "+$commit:refs/heads/$branch" 2> "$tmp/err" ||
    die "push to $branch failed: $(cat "$tmp/err")"
}

# private_index <branch>: the INDEX of the branch's commit in the private repository, or nothing when there is no
# such branch. Fetches no encrypted file.
private_index() {
  local tmp
  tmp=$(mktemp -d -p "$SCRATCH")
  git init -q --bare "$tmp/git"
  git --git-dir "$tmp/git" fetch -q --depth 1 --filter=blob:none "$URL" "+refs/heads/$1:refs/x" 2>/dev/null || return 0
  git --git-dir "$tmp/git" show refs/x:INDEX 2>/dev/null || true
}

# encrypt_text: stdin age-encrypted, ASCII-armoured, to the recipients of what is pushed: a workflow input only the
# workflow's key reads.
encrypt_text() {
  local rcpt
  rcpt=$(recipients)
  # shellcheck disable=SC2086
  age -e -a $rcpt
}

# clean: the src/, sel/ and ref/ branches whose commit is older than KEEP_DAYS, deleted. The workflows' deploy key is
# read-only, so only a client that pushes them deletes them.
clean() {
  local tmp
  tmp=$(mktemp -d -p "$SCRATCH")
  git init -q --bare "$tmp/git"
  if ! git --git-dir "$tmp/git" fetch -q --depth 1 --filter=tree:0 "$URL" \
      '+refs/heads/src/*:refs/old/src/*' '+refs/heads/sel/*:refs/old/sel/*' '+refs/heads/ref/*:refs/old/ref/*' \
      2>"$tmp/err"; then
    echo "$TOOL: the old src/, sel/ and ref/ branches not cleaned: $(head -1 "$tmp/err")" >&2
    return 0
  fi
  local cutoff old
  cutoff=$(($(date +%s) - KEEP_DAYS * 86400))
  mapfile -t old < <(git --git-dir "$tmp/git" for-each-ref --format='%(committerdate:unix) %(refname)' refs/old |
    awk -v c="$cutoff" '$1 < c { sub("^refs/old/", "", $2); print ":refs/heads/" $2 }')
  [ ${#old[@]} -gt 0 ] || return 0
  if git --git-dir "$tmp/git" push -q "$URL" "${old[@]}" 2> "$tmp/err"; then
    echo "deleted ${#old[@]} branch(es) older than $KEEP_DAYS days"
  else
    echo "$TOOL: the old src/, sel/ and ref/ branches not deleted: $(head -1 "$tmp/err")" >&2
  fi
}

# branch_id <name> <sha>: a src/ branch's id, the sha's first 12 digits and the name made safe.
branch_id() {
  local name
  name=$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]' | sed -E 's/[^a-z0-9]+/-/g; s/^-+//' | cut -c1-40 | sed -E 's/-+$//')
  echo "${2:0:12}-${name:-commit}"
}

# send_tree <tree> <id> <message>: the tree (git archive, no history) to src/<id>; prints the branch.
send_tree() {
  local tmp
  tmp=$(mktemp -d -p "$SCRATCH")
  git archive --format=tar --prefix=tree/ "$1" | xz -T0 -6 > "$tmp/tree.tar"
  push_private "src/$2" "$3" "tree.tar=$tmp/tree.tar" >&2
  echo "src/$2"
}

# send_branch <ref>: the commit's tree to src/<id>; prints the branch.
send_branch() {
  local ref=$1 commit name
  commit=$(git rev-parse --verify -q "$ref^{commit}") || die "no commit $ref here"
  if [ "$ref" = HEAD ]; then
    name=$(git symbolic-ref --short -q HEAD || echo detached)
    [ -z "$(git status --porcelain --untracked-files=no)" ] ||
      echo "$TOOL: uncommitted changes are not sent: the run builds $name at ${commit:0:12}" >&2
  else
    name=$(git rev-parse --symbolic-full-name "$ref" 2>/dev/null || true)
    case $name in
      refs/heads/* | refs/tags/*) name=${name#refs/*/} ;;
      refs/remotes/*) name=${name#refs/remotes/} ;;
      *) name=commit ;;
    esac
  fi
  send_tree "$commit" "$(branch_id "$name" "$commit")" "Lab branch $name at $commit"
}

# send_worktree: the checkout as it is, uncommitted changes and untracked files that are not ignored included, to
# src/<id>, id the tree's sha and the branch's name; prints the branch. Neither the index nor any ref changes.
send_worktree() {
  local name idx tree top
  name=$(git symbolic-ref --short -q HEAD || echo detached)
  top=$(git rev-parse --show-toplevel)
  idx=$(mktemp -p "$SCRATCH")
  rm -f "$idx"
  cp "$(git -C "$top" rev-parse --path-format=absolute --git-path index)" "$idx" 2>/dev/null || true
  GIT_INDEX_FILE=$idx git -C "$top" add -A -- . >/dev/null
  tree=$(GIT_INDEX_FILE=$idx git -C "$top" write-tree)
  send_tree "$tree" "$(branch_id "$name" "$tree")" "Lab checkout $name, tree $tree"
}

# find_run <title> <since>: the id of the dispatched run of that name created at or after <since> (epoch seconds).
find_run() {
  gh run list -R "$REPO" --workflow "$WF" --event workflow_dispatch -L 50 --json databaseId,displayTitle,createdAt |
    python3 -c '
import datetime, json, sys
title, since = sys.argv[1], int(sys.argv[2])
for r in sorted(json.load(sys.stdin), key=lambda r: r["createdAt"]):
    t = datetime.datetime.fromisoformat(r["createdAt"].replace("Z", "+00:00")).timestamp()
    if r["displayTitle"] == title and t >= since:
        print(r["databaseId"])
        break
' "$1" "$2"
}

# dispatch <title> <args>...: starts the workflow on main with the args (gh workflow run's -f pairs), its run named
# <title>; records and prints the run's id.
dispatch() {
  local title=$1 since run said
  shift
  since=$(($(date +%s) - 300))
  said=$(gh workflow run "$WF" -R "$REPO" --ref main "$@")
  # gh prints the new run's URL, where it knows it.
  run=$(grep -oE '/actions/runs/[0-9]+' <<< "$said" | head -1 | grep -oE '[0-9]+$' || true)
  for _ in $(seq 60); do
    [ -n "$run" ] && break
    run=$(find_run "$title" "$since")
    [ -n "$run" ] && break
    sleep 3
  done
  [ -n "$run" ] || die "no run named '$title' showed up; $TOOL list"
  echo "$run" > "$(last_file)"
  echo "$run"
}

# new_tag: a word that finds a run among those in flight, in its name.
new_tag() { od -An -N4 -tx1 /dev/urandom | tr -d ' \n'; }
