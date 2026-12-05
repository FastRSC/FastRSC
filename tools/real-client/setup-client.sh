#!/usr/bin/env bash
# A portable rscplus run directory pointed at one local world (docs/real-client.md).
#
#   setup-client.sh <run dir> <port> <world name> [directory holding client.pem]
#
# The run directory gets a copy of the downloaded rscplus.jar (the download stays untouched), a config.ini
# (portable mode, no update check, every session recorded, the client's caught exceptions logged) and one world
# file: 127.0.0.1 at <port>, members, with that client.pem (a data root's, or the pair a bench's root is assembled with)
# as the login key.
set -euo pipefail

run=$1
port=$2
name=$3
. "$(dirname "$0")/../lab-env.sh"
{ [ -n "${4:-}" ] && [ -n "${RSCPLUS_JAR:-}" ]; } || need_var FASTRSC_DATA
root=${4:-${FASTRSC_DATA:-}/data-roots/ecd3a7f13cdd2e84}
jar=${RSCPLUS_JAR:-${FASTRSC_DATA:-}/real-client/rscplus-Latest-20250202/rscplus.jar}

mkdir -p "$run/worlds"
cp "$jar" "$run/rscplus.jar"

# The key's modulus and exponent in decimal, from the X.509 SubjectPublicKeyInfo.
read -r modulus exponent < <(python3 -I - "$root/client.pem" <<'EOF'
import base64, sys
der = base64.b64decode(''.join(l for l in open(sys.argv[1]) if not l.startswith('-----')))
def tlv(b, i):
    t, n = b[i], b[i + 1]
    i += 2
    if n & 0x80:
        k = n & 0x7f
        n = int.from_bytes(b[i:i + k], 'big')
        i += k
    return t, i, n
_, i, _ = tlv(der, 0)            # SubjectPublicKeyInfo
_, j, n = tlv(der, i)            # AlgorithmIdentifier
i = j + n
_, i, n = tlv(der, i)            # BIT STRING
i += 1                           # unused-bits byte
_, i, _ = tlv(der, i)            # RSAPublicKey
_, i, n = tlv(der, i)
mod = int.from_bytes(der[i:i + n], 'big')
i += n
_, i, n = tlv(der, i)
exp = int.from_bytes(der[i:i + n], 'big')
print(mod, exp)
EOF
)

cat > "$run/worlds/01_${name}.ini" <<EOF
name=$name
url=127.0.0.1
port=$port
servertype=1
rsa_pub_key=$modulus
rsa_exponent=$exponent
hiscores_url=
registration_api_url=
world_population_url=
server_extension=
world_id=
download_flag=
EOF

cat > "$run/config.ini" <<EOF
first_time=false
check_updates=false
update_confirmation=false
record_automatically=true
record_automatically_first_time=false
record_kb_mouse=false
exception_handler=true
log_verbosity=4
log_show_timestamps=true
log_force_timestamps=true
start_loginscreen=true
save_logininfo=false
welcome_enabled=false
show_playerinfo=true
show_owninfo=true
show_npcinfo=false
hide_roofs=true
world=1
EOF
echo "$run: world $name at 127.0.0.1:$port"
