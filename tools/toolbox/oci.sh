# shellcheck shell=bash
# oci.sh: an image's layers fetched from ghcr.io by their digests, once the image's manifest is verified as the build of
# a workflow of FastRSC/FastRSC's main (gh attestation verify). Sourced by tools/toolbox/toolbox (the toolbox image) and
# tools/launcher/package (the OpenJDK builds, tools/openjdk); the caller defines say and die.
#
#   oci_field LOCK NAME N                 the Nth tab-separated field of LOCK's line NAME (2 version, 3 digest, 4 bytes)
#   oci_token REPOSITORY                  an anonymous token to pull REPOSITORY (fastrsc/toolbox)
#   oci_attested REPOSITORY WORKFLOW DIGEST TOKEN DIR
#                                         the manifest DIGEST, once its attestation by WORKFLOW (its file name under
#                                         .github/workflows) is verified; prints its path, in DIR, where a second call
#                                         finds it
#   oci_blob REPOSITORY TOKEN MANIFEST DIGEST BYTES FILE
#                                         the layer DIGEST of BYTES bytes, one of the verified MANIFEST's, into FILE,
#                                         checked against both
#
# The images are public: the registry's token is an anonymous one. The attestation is read with gh, as GH_TOKEN (a job's
# github.token) or gh's login, else from the API without one (a public reader's).
OCI_SOURCE=FastRSC/FastRSC

oci_field() {
  local v
  v=$(awk -F'\t' -v c="$2" -v n="$3" '$1 == c { print $n; exit }' "$1")
  [ -n "$v" ] || die "$1 has no $2"
  printf '%s\n' "$v"
}

oci_token() {
  curl -fsS --retry 5 --retry-all-errors "https://ghcr.io/token?service=ghcr.io&scope=repository:$1:pull" |
    python3 -I -c 'import json, sys; print(json.load(sys.stdin)["token"])'
}

oci_attested() {
  local repository=$1 workflow=$OCI_SOURCE/.github/workflows/$2 digest=$3 tok=$4 dir=$5 m tmp out
  [[ $digest =~ ^sha256:[0-9a-f]{64}$ ]] || die "the image is not a digest: $digest"
  m=$dir/oci-manifest-${digest#sha256:}.json
  if [ -f "$m" ]; then echo "$m"; return 0; fi
  mkdir -p "$dir"
  tmp=$(mktemp -p "$dir")
  curl -fsSL --retry 5 --retry-all-errors -H "Authorization: Bearer $tok" \
    -H 'Accept: application/vnd.oci.image.manifest.v1+json' -o "$tmp" "https://ghcr.io/v2/$repository/manifests/$digest"
  [ "sha256:$(sha256sum < "$tmp" | cut -d' ' -f1)" = "$digest" ] || die "the image's manifest is not $digest"
  local verify=(gh attestation verify "$tmp" --repo "$OCI_SOURCE" --signer-workflow "$workflow" --source-ref refs/heads/main)
  if [ -z "${GH_TOKEN:-}" ] && ! gh auth status > /dev/null 2>&1; then
    # No login: the attestations from the API, which serves a public repository's to anyone.
    out=$(curl -fsS --retry 5 "https://api.github.com/repos/$OCI_SOURCE/attestations/$digest" 2>&1) ||
      die "no attestation of $digest ($out)"
    printf '%s' "$out" | python3 -I -c '
import json, sys
for a in json.load(sys.stdin)["attestations"]:
    print(json.dumps(a["bundle"]))' > "$tmp.jsonl"
    verify+=(--bundle "$tmp.jsonl")
  fi
  out=$("${verify[@]}" 2>&1) || { printf '%s\n' "$out" >&2; die "the image $digest is not attested by $workflow"; }
  rm -f "$tmp.jsonl"
  mv "$tmp" "$m"
  say "image $digest: attested by $workflow"
  echo "$m"
}

oci_blob() {
  local repository=$1 tok=$2 manifest=$3 layer=$4 bytes=$5 file=$6
  [[ $layer =~ ^sha256:[0-9a-f]{64}$ ]] || die "the layer is not a digest: $layer"
  python3 -I -c '
import json, sys
m = json.load(open(sys.argv[1]))
sys.exit(not any(l["digest"] == sys.argv[2] and str(l["size"]) == sys.argv[3] for l in m["layers"]))' \
    "$manifest" "$layer" "$bytes" || die "the layer $layer is not one of the attested image's"
  curl -fsSL --retry 5 --retry-all-errors -H "Authorization: Bearer $tok" -o "$file" \
    "https://ghcr.io/v2/$repository/blobs/$layer"
  [ "$(stat -c %s "$file")" = "$bytes" ] || die "$layer: $(stat -c %s "$file") bytes, the lock says $bytes"
  [ "sha256:$(sha256sum "$file" | cut -d' ' -f1)" = "$layer" ] || die "$file: its digest is not the lock's $layer"
}
