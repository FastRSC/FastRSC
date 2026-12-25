# The helpers gh-replays and gh-check share, sourced: the private repository a lab branch's tree and other private
# files go to, age-encrypted, and the workflow runs started from here.
#
# The sourcing script sets TOOL (its name, for messages and its last-run file) and WF (its workflow's file name) first.
# GH_REPLAYS_REPO is the repository the workflows run in (default FastRSC/FastRSC); RECORDINGS_URL the private
# repository of the long-lived files, enc/<set> and ref/<id> (default https://github.com/FastRSC/replay-recordings.git);
# SCRATCH_URL the private repository of a run's own branches, src/<id> and sel/<id> (default
# https://github.com/FastRSC/replay-scratch.git); both pushed to with git's own credentials. FASTRSC_REPLAYS_KEY the
# age key the runs' output is encrypted to (default ~/.config/fastrsc-replays/age.key), beside which recordings.pub and
# age.pub are the recipients of what is pushed.
REPO=${GH_REPLAYS_REPO:-FastRSC/FastRSC}
URL=${RECORDINGS_URL:-https://github.com/FastRSC/replay-recordings.git}
SCRATCH_URL=${SCRATCH_URL:-https://github.com/FastRSC/replay-scratch.git}
KEY=${FASTRSC_REPLAYS_KEY:-$HOME/.config/fastrsc-replays/age.key}
KEYS=$(dirname "$KEY")
# FASTRSC_CORPUS: the corpus directory, and FASTRSC_DATA the data directory: from the environment, else the checkout's
# ops/paths.env (tools/lab-env.sh).
# shellcheck source=../lab-env.sh
. "$(dirname "${BASH_SOURCE[0]}")/../lab-env.sh"
CORPUS=${FASTRSC_CORPUS:-}
# The ref/ branches are deleted this many days after they were pushed, a src/ or sel/ branch once the run that read it
# is fetched, else this many hours after.
KEEP_DAYS=7
KEEP_HOURS=24
# GitHub refuses a file over 100 MB.
MAX_FILE=$((100 * 1024 * 1024))
SCRATCH=$(mktemp -d)
# This run's src/ and sel/ branches end with it, so that no other run shares one: deleting it then breaks none.
RUN_TAG=$(od -An -N4 -tx1 /dev/urandom | tr -d ' \n')

# On the way out: the src/ and sel/ branches pushed for a run that was never dispatched, deleted.
on_exit() {
  if [ -s "$SCRATCH/sent" ] && [ ! -e "$SCRATCH/dispatched" ]; then
    # shellcheck disable=SC2046
    drop $(cat "$SCRATCH/sent") || true
  fi
  rm -rf "$SCRATCH"
}
trap on_exit EXIT

die() { echo "$TOOL: $*" >&2; exit 1; }

# need_corpus: the tool fails unless FASTRSC_CORPUS names the corpus directory.
need_corpus() { [ -n "$CORPUS" ] || die "set FASTRSC_CORPUS (the corpus directory; the maintainers' is in ops/paths.env)"; }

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
  local data=${FASTRSC_DATA:-}
  [ -n "$data" ] && [ -d "$data" ] || data=$PWD/build
  echo "$data/$TOOL/$1"
}

# prune_runs <keep>: of the fetched runs beside out_dir's, the newest <keep> kept (RUNS_KEPT overrides), the rest
# deleted; a run's results are in the checkout that fetched them and on GitHub, so these are only for a later look.
prune_runs() {
  local dir keep=${RUNS_KEPT:-$1}
  dir=$(dirname "$(out_dir x)")
  [ -d "$dir" ] || return 0
  (cd "$dir" && ls -t | grep -E '^[0-9]+$' | tail -n +"$((keep + 1))" | xargs -r rm -rf --)
}

recipients() {  # the recipients of what is pushed: the workflow's key and the logs' key
  local r
  for r in recordings.pub age.pub; do [ -f "$KEYS/$r" ] || die "no recipients file $KEYS/$r"; done
  echo "-R $KEYS/recordings.pub -R $KEYS/age.pub"
}

# repo_of <branch>: the private repository a branch is in: src/ and sel/ the scratch repository's, the rest the
# recordings repository's.
repo_of() {
  case $1 in
    src/* | sel/*) echo "$SCRATCH_URL" ;;
    *) echo "$URL" ;;
  esac
}

# push_private <branch> <message> <name>=<file>...: one orphan commit on <branch> of its private repository, each file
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
  # One push at a time from this machine, a refused pack write tried again: GitHub drops concurrent pushes' packs into
  # a large repository ("unable to write file ... pack").
  local try
  mkdir -p "$KEYS"
  for try in 1 2 3 4; do
    if flock "$KEYS/push.lock" git --git-dir "$tmp/git" push -q "$(repo_of "$branch")" "+$commit:refs/heads/$branch" \
        2> "$tmp/err"; then
      break
    fi
    grep -q 'unable to write file\|index-pack failed' "$tmp/err" && [ "$try" -lt 4 ] ||
      die "push to $branch failed: $(cat "$tmp/err")"
    sleep $((try * 20))
  done
  [ "$(repo_of "$branch")" != "$SCRATCH_URL" ] || echo "$branch" >> "$SCRATCH/sent"
}

# private_index <branch>: the INDEX of the branch's commit in its private repository, or nothing when there is no
# such branch. Fetches no encrypted file.
private_index() { private_show "$1" INDEX; }

# private_show <branch> <path>: one file of the branch's commit in the private repository, as stored (an .age file
# stays encrypted), or nothing when there is no such branch or file. Fetches no other file.
private_show() {
  local tmp
  tmp=$(mktemp -d -p "$SCRATCH")
  git init -q --bare "$tmp/git"
  git --git-dir "$tmp/git" fetch -q --depth 1 --filter=blob:none "$(repo_of "$1")" "+refs/heads/$1:refs/x" 2>/dev/null ||
    return 0
  git --git-dir "$tmp/git" show "refs/x:$2" 2>/dev/null || true
}

# encrypt_text: stdin age-encrypted, ASCII-armoured, to the recipients of what is pushed: a workflow input only the
# workflow's key reads.
encrypt_text() {
  local rcpt
  rcpt=$(recipients)
  # shellcheck disable=SC2086
  age -e -a $rcpt
}

# sweep <url> <seconds> <kind>...: the <kind>/ branches of the repository whose commit is older than that, deleted.
sweep() {
  local url=$1 age=$2 tmp k specs=() heads=()
  shift 2
  for k in "$@"; do
    specs+=("+refs/heads/$k/*:refs/old/$k/*")
    heads+=("refs/heads/$k/*")
  done
  # A fetch of patterns that match nothing fails.
  [ -n "$(git ls-remote "$url" "${heads[@]}" 2>/dev/null)" ] || return 0
  tmp=$(mktemp -d -p "$SCRATCH")
  git init -q --bare "$tmp/git"
  if ! git --git-dir "$tmp/git" fetch -q --depth 1 --filter=tree:0 "$url" "${specs[@]}" 2>"$tmp/err"; then
    echo "$TOOL: the old branches of $url not cleaned: $(head -1 "$tmp/err")" >&2
    return 0
  fi
  local cutoff old
  cutoff=$(($(date +%s) - age))
  mapfile -t old < <(git --git-dir "$tmp/git" for-each-ref --format='%(committerdate:unix) %(refname)' refs/old |
    awk -v c="$cutoff" '$1 < c { sub("^refs/old/", "", $2); print ":refs/heads/" $2 }')
  [ ${#old[@]} -gt 0 ] || return 0
  if git --git-dir "$tmp/git" push -q "$url" "${old[@]}" 2> "$tmp/err"; then
    echo "deleted ${#old[@]} old branch(es) of $url"
  else
    echo "$TOOL: the old branches of $url not deleted: $(head -1 "$tmp/err")" >&2
  fi
}

# clean: the scratch repository's src/ and sel/ branches older than KEEP_HOURS (and any left in the recordings
# repository, where no run reads them), and the recordings repository's ref/ older than KEEP_DAYS, deleted. The
# workflows' deploy keys are read-only, so only a client that pushes them deletes them.
clean() {
  sweep "$SCRATCH_URL" $((KEEP_HOURS * 3600)) src sel
  sweep "$URL" $((KEEP_HOURS * 3600)) src sel
  sweep "$URL" $((KEEP_DAYS * 86400)) ref
}

# drop <branch>...: those src/ and sel/ branches of the scratch repository deleted, now.
drop() {
  local b refs=() err
  for b in "$@"; do
    [[ $b =~ ^(src|sel)/[a-z0-9][a-z0-9.-]*$ ]] && refs+=(":refs/heads/$b")
  done
  [ ${#refs[@]} -gt 0 ] || return 0
  err=$(mktemp -p "$SCRATCH")
  if git push -q "$SCRATCH_URL" "${refs[@]}" 2> "$err"; then
    echo "deleted ${refs[*]#:refs/heads/}" >&2
  else
    echo "$TOOL: ${refs[*]#:refs/heads/} not deleted: $(head -1 "$err")" >&2
  fi
}

# drop_run <run> [<name>]: once the run has ended, the src/ and sel/ branches of its tag, the last word of its name,
# deleted: nothing reads them again (gh-replays rerun sends the commit anew). With its name, the run has ended.
drop_run() {
  local said status title=${2:-} tag
  if [ -z "$title" ]; then
    said=$(gh run view "$1" -R "$REPO" --json status,displayTitle --jq '"\(.status) \(.displayTitle)"') || return 0
    read -r status title <<< "$said"
    [ "$status" = completed ] || return 0
  fi
  tag=${title##* }
  [[ $tag =~ ^[0-9a-f]{8}$ ]] || return 0
  # shellcheck disable=SC2046
  drop $(git ls-remote "$SCRATCH_URL" 'refs/heads/src/*' 'refs/heads/sel/*' 2>/dev/null |
    awk -v t="$tag" '{ sub("^refs/heads/", "", $2) } substr($2, length($2) - 7) == t { print $2 }')
}

# branch_id <sha>: a src/ branch's id, the sha's first 12 digits and, after a dot, RUN_TAG. The id is in the public run's
# name and log, so it names no lab branch: the branch's name goes only into the private commit's message.
branch_id() {
  echo "${1:0:12}.$RUN_TAG"
}

# src_name <src/id> and src_commit <src/id>: what a run's name says of a src/ branch: `lab`, never the lab branch's
# name (a run's name is public), and the first 7 digits of its commit (or, for a checkout sent as it is, its tree).
src_name() { echo lab; }
src_commit() { local id=${1#src/}; echo "${id:0:7}"; }

# The folders send_tree packs as tars of their own: each file GitHub takes is at most 100 MB, and the whole tree packs
# to more. open-recordings unpacks every tar it is sent into the one tree.
SEND_PARTS=(hbj rust)

# pack <out> [git archive args...]: the archive, compressed: zstd (out ending .zst; its long window, which
# open-recordings unpacks with) when SEND_ZSTD is set, else xz.
pack() {
  local out=$1
  shift
  if [ -n "${SEND_ZSTD:-}" ]; then
    git archive --format=tar --prefix=tree/ "$@" | zstd -q -T0 -9 --long=27 > "$out"
  else
    git archive --format=tar --prefix=tree/ "$@" | xz -T0 -6 > "$out"
  fi
}

# send_tree <tree> <id> <message>: the tree (no history) to src/<id>, without the folders SEND_EXCLUDE (an array)
# names; prints the branch.
send_tree() {
  local tmp spec=(.) d files=() ext=tar
  [ -z "${SEND_ZSTD:-}" ] || ext=tar.zst
  tmp=$(mktemp -d -p "$SCRATCH") || die "no scratch directory"
  for d in ${SEND_EXCLUDE[@]+"${SEND_EXCLUDE[@]}"}; do spec+=(":(exclude)$d"); done
  # Called in a command substitution, where errexit is off: each step fails the send itself.
  for d in "${SEND_PARTS[@]}"; do
    spec+=(":(exclude)$d")
    [[ " ${SEND_EXCLUDE[*]-} " != *" $d "* ]] && git cat-file -e "$1:$d" 2> /dev/null || continue
    pack "$tmp/$d.$ext" "$1" -- "$d" || die "the tree $1's $d did not pack"
    files+=("$d.$ext=$tmp/$d.$ext")
  done
  pack "$tmp/tree.$ext" "$1" -- "${spec[@]}" || die "the tree $1 did not pack"
  push_private "src/$2" "$3" "tree.$ext=$tmp/tree.$ext" "${files[@]}" >&2 || die "the tree $1 was not sent"
  echo "src/$2"
}

# send_delta <commit> <tree> <id> <message>: the tree as its change since the commit's merge base with origin/main, M,
# to src/<id>; prints the branch. The runners lay the change over src/base-<M's first 12 digits>-<the day>, M's whole
# tree (send_tree, SEND_EXCLUDE aside), which the day's first run on M sends and every other run on it that day reuses,
# until the sweep (clean). The change is delta.tar.zst (tools/checks/checks.py delta): delta/BASE names the base's branch, delta/DELETED
# the paths M has and the tree has not, delta/SKIP the folders SEND_EXCLUDE names, which the runner drops, and tree/
# each path the tree adds or changes.
send_delta() {
  local commit=$1 tree=$2 id=$3 msg=$4 m base tmp skip=()
  m=$(git merge-base origin/main "$commit") || die "no merge base with origin/main"
  # Named for the day (UTC) too: the sweep deletes a branch a day old, so today's base outlives every run sent today.
  base=base-${m:0:12}-$(date -u +%Y%m%d)
  if ! git ls-remote --exit-code -q "$SCRATCH_URL" "refs/heads/src/$base" > /dev/null 2>&1; then
    echo "$TOOL: the base, main at ${m:0:12}, sent first (once for every run on it)" >&2
    ( SEND_EXCLUDE=(); send_tree "$m" "$base" "Main at $m" > /dev/null ) || die "the base ${m:0:12} was not sent"
  fi
  tmp=$(mktemp -d -p "$SCRATCH") || die "no scratch directory"
  for d in ${SEND_EXCLUDE[@]+"${SEND_EXCLUDE[@]}"}; do skip+=("$d"); done
  python3 -I "$(dirname "${BASH_SOURCE[0]}")/../checks/checks.py" delta "$(git rev-parse --show-toplevel)" "$m" "$tree" \
    "$tmp/delta.tar" ${skip[@]+"${skip[@]}"} >&2 || die "the change since ${m:0:12} did not pack"
  mkdir -p "$tmp/delta" && echo "src/$base" > "$tmp/delta/BASE"
  tar -rf "$tmp/delta.tar" -C "$tmp" delta/BASE || die "the change since ${m:0:12} did not pack"
  zstd -q -T0 -9 --long=27 "$tmp/delta.tar" -o "$tmp/delta.tar.zst" || die "the change since ${m:0:12} did not pack"
  push_private "src/$id" "$msg" "delta.tar.zst=$tmp/delta.tar.zst" >&2 || die "the change was not sent"
  echo "src/$id"
}

# same_as_checkout <top> <tree>: dies unless the tree holds exactly the checkout's files as they are: the tracked ones
# that are there and the untracked ones not ignored, each with its content and mode, and each initialised submodule at
# its checked-out commit. A tree that silently lost changes would test something else.
same_as_checkout() {
  local top=$1 tree=$2
  python3 -I - "$top" "$tree" <<'EOF' || die "the tree sent is not the checkout as it is: nothing was run"
import os, subprocess, sys
top, tree = sys.argv[1], sys.argv[2]
git = lambda *a, **k: subprocess.run(['git', '-C', top, *a], check=True, capture_output=True, **k).stdout
want = {}
for e in git('ls-tree', '-r', '-z', tree).split(b'\0'):
    if e:
        meta, path = e.split(b'\t', 1)
        mode, _, sha = meta.split(b' ')
        want[path.decode()] = (mode.decode(), sha.decode())
files = [p.rstrip('/') for p in git('ls-files', '-z', '--cached', '--others', '--exclude-standard').decode().split('\0') if p]
have = {}
plain = []
for p in sorted(set(files)):
    f = os.path.join(top, p)
    if os.path.islink(f):
        have[p] = ('120000', subprocess.run(['git', 'hash-object', '--stdin'], input=os.readlink(f).encode(),
                                            check=True, capture_output=True).stdout.decode().strip())
    elif os.path.isdir(f):
        sub = subprocess.run(['git', '-C', f, 'rev-parse', 'HEAD'], capture_output=True, text=True)
        if sub.returncode == 0 and os.path.exists(os.path.join(f, '.git')):
            have[p] = ('160000', sub.stdout.strip())
        elif p in want and want[p][0] == '160000':
            have[p] = want[p]
    elif os.path.isfile(f):
        have[p] = ('100755' if os.access(f, os.X_OK) else '100644', None)
        plain.append(p)
if plain:
    shas = subprocess.run(['git', '-C', top, 'hash-object', '--stdin-paths'],
                          input='\n'.join(plain) + '\n', check=True, capture_output=True, text=True).stdout.split()
    for p, s in zip(plain, shas):
        have[p] = (have[p][0], s)
bad = sorted(p for p in set(want) | set(have) if want.get(p) != have.get(p))
if bad:
    sys.exit('differs from the checkout: ' + ', '.join(bad[:10]) + (f' and {len(bad) - 10} more' if len(bad) > 10 else ''))
EOF
}

# send_branch <ref> [<name>]: the commit's tree to src/<id>, its private commit naming <name> (default the ref's); prints
# the branch.
send_branch() {
  local ref=$1 commit name=${2:-}
  commit=$(git rev-parse --verify -q "$ref^{commit}") || die "no commit $ref here"
  if [ -n "$name" ]; then
    :
  elif [ "$ref" = HEAD ]; then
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
  if [ -n "${SEND_DELTA:-}" ]; then
    send_delta "$commit" "$commit" "$(branch_id "$commit")" "Lab branch $name at $commit"
  else
    send_tree "$commit" "$(branch_id "$commit")" "Lab branch $name at $commit"
  fi
}

# send_worktree: the checkout as it is, uncommitted changes and untracked files that are not ignored included, to
# src/<id>, id the tree's sha; prints the branch. Neither the index nor any ref changes.
send_worktree() {
  local name idx tree top
  name=$(git symbolic-ref --short -q HEAD || echo detached)
  top=$(git rev-parse --show-toplevel) || die "not in a checkout"
  idx=$(mktemp -p "$SCRATCH") || die "no scratch directory"
  rm -f "$idx"
  cp "$(git -C "$top" rev-parse --path-format=absolute --git-path index)" "$idx" ||
    die "the checkout's index could not be copied"
  GIT_INDEX_FILE=$idx git -C "$top" add -A -- . > /dev/null || die "git add -A of the checkout failed: nothing was sent"
  tree=$(GIT_INDEX_FILE=$idx git -C "$top" write-tree) || die "git write-tree failed: nothing was sent"
  same_as_checkout "$top" "$tree"
  if [ -n "${SEND_DELTA:-}" ]; then
    send_delta HEAD "$tree" "$(branch_id "$tree")" "Lab checkout $name, tree $tree"
  else
    send_tree "$tree" "$(branch_id "$tree")" "Lab checkout $name, tree $tree"
  fi
}

# send_reference <commit | jar | ref/ID>: a reference server's jar to ref/<id>, id the first 12 digits of the commit its
# openrsc-reference.properties names; prints the branch. A commit names a jar of $CORPUS/jars (a prefix will do), ref/ID
# one already sent.
send_reference() {
  local a=$1 jar sha id
  if [[ $a == ref/* ]]; then
    git ls-remote --exit-code -q "$URL" "refs/heads/$a" > /dev/null 2>&1 ||
      die "no $a in the recordings repository (deleted after $KEEP_DAYS days): send the jar again"
    echo "$a"
    return
  fi
  if [ -f "$a" ]; then
    jar=$a
  else
    [[ $a =~ ^[0-9a-f]{4,40}$ ]] || die "--reference: a commit, a jar or ref/<id>, not $a"
    need_corpus
    local found=("$CORPUS"/jars/"$a"*.jar)
    [ -f "${found[0]}" ] || die "no jar $CORPUS/jars/$a*.jar"
    [ ${#found[@]} -eq 1 ] || die "$a names ${#found[@]} jars in $CORPUS/jars"
    jar=${found[0]}
  fi
  sha=$(python3 -I -c '
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    for line in z.read("openrsc-reference.properties").decode().splitlines():
        if line.startswith("git="):
            print(line[4:].strip())
' "$jar" 2>/dev/null) || true
  [[ $sha =~ ^[0-9a-f]{12,40}$ ]] || die "$jar names no reference commit (openrsc-reference.properties, git=)"
  id=${sha:0:12}
  push_private "ref/$id" "Reference jar at $sha" "reference.jar=$jar" >&2
  echo "ref/$id"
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
  # The run may start without this client finding it: its branches stay for it.
  : > "$SCRATCH/dispatched"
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

# run_status <run>: the run's status as GitHub says it (queued, in_progress, completed, ...), or nothing when GitHub did
# not answer.
run_status() { gh run view "$1" -R "$REPO" --json status --jq .status 2> /dev/null || true; }

# await_run <run> <seconds> [shown]: back once the run has completed, as `gh run view` says: `gh run watch`, polling
# every <seconds>, follows it meanwhile (its progress on stdout with `shown`), and a watch that ends before the run did
# (a transient API error, a dropped connection) is started again. Dies after AWAIT_TRIES looks in a row that GitHub did
# not answer.
AWAIT_TRIES=${AWAIT_TRIES:-15}
await_run() {
  local run=$1 every=$2 shown=${3:-} status unanswered=0
  while true; do
    if [ -n "$shown" ]; then
      gh run watch "$run" -R "$REPO" --interval "$every" || true
    else
      gh run watch "$run" -R "$REPO" --interval "$every" > /dev/null 2>&1 || true
    fi
    status=$(run_status "$run")
    case $status in
      completed) return 0 ;;
      '')
        unanswered=$((unanswered + 1))
        [ "$unanswered" -lt "$AWAIT_TRIES" ] ||
          die "run $run: GitHub did not say its status $AWAIT_TRIES times in a row; $TOOL watch $run, then $TOOL fetch $run" ;;
      *)
        unanswered=0
        echo "$TOOL: the watch of run $run ended with the run $status: watching again" >&2 ;;
    esac
    sleep "$every"
  done
}

# follow_run <run> <seconds>: await_run, its progress shown, then whether the run succeeded.
follow_run() {
  await_run "$1" "$2" shown
  [ "$(gh run view "$1" -R "$REPO" --json conclusion --jq .conclusion)" = success ]
}

# need_completed <run>: dies unless the run has completed: until then its results are not all there.
need_completed() {
  local status
  status=$(run_status "$1")
  [ -n "$status" ] || die "run $1: GitHub did not say its status"
  [ "$status" = completed ] || die "run $1 is $status, not completed: $TOOL watch $1, then $TOOL fetch $1"
}

# new_tag: a word that finds a run among those in flight, the last of its name: RUN_TAG. A run's name is its words
# joined by ` · `: the workflow, what ran, `lab` and its commit's first 7 digits for a lab branch, the options, the tag.
new_tag() { echo "$RUN_TAG"; }
