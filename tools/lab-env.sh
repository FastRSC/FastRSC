# shellcheck shell=bash
# Sourced by the tools that read the maintainers' directories: FASTRSC_DATA, FASTRSC_CORPUS, OPENRSC_UPSTREAM,
# FASTRSC_REFERENCE and REPLAYS_ROOT, from the environment, else from the checkout's ops/paths.env, which only the
# maintainers' repository has. A tool that needs one that is set nowhere fails, naming it (need_var).
_lab_env=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/ops/paths.env
if [ -f "$_lab_env" ]; then
  while IFS='=' read -r _lab_key _lab_value; do
    [[ $_lab_key =~ ^[A-Z][A-Z0-9_]*$ ]] || continue
    [ -n "${!_lab_key:-}" ] && continue
    _lab_value=${_lab_value//\$\{HOME\}/$HOME}
    export "$_lab_key=${_lab_value//\$HOME/$HOME}"
  done < "$_lab_env"
fi
unset _lab_env _lab_key _lab_value

# need_var <VAR>: the tool fails, naming VAR, unless it is set.
need_var() {
  [ -n "${!1:-}" ] || { echo "${TOOL:-$(basename "$0")}: set $1 (the maintainers' is in ops/paths.env)" >&2; exit 2; }
}
