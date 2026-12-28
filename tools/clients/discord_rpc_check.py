#!/usr/bin/env python3
"""The Discord Rich Presence jars the Java clients ship, each file in them traced to what its publisher publishes.

Two jars carry Discord RPC (Vatuu/discord-rpc 1.6.2, MIT: its Java classes, JNA 4.5.1 and Discord's discord-rpc 3.4.0
libraries): the OpenRSC desktop client's vendored clients/openrsc/PC_Client/lib/discord-rpc.jar, which its jar embeds,
and IdleRSC's com.github.Vatuu:discord-rpc:1.6.2 from JitPack, fat-jarred into IdleRSC.jar (Gradle's verification
metadata pins it too). Each is checked by its SHA-256, then every entry in it must be one of:

- JNA's: the same bytes as the entry of Maven Central's jna-4.5.1.jar, which is checked against its pinned SHA-256,
  against Central's .sha1 and against its PGP signature by JNA's maintainer (keys/, fingerprint JNA_KEY);
- Discord's library for a system: the same bytes as the file in Discord's own release zips of discord-rpc v3.4.0
  (github.com/discord/discord-rpc, each zip by its pinned SHA-256: Discord publishes no checksum or signature);
- a class of Vatuu/discord-rpc: the same bytes as javac makes from its source at the tag 1.6.2 (the commit VATUU,
  fetched by git, which checks every object by its hash), with -g -source 8 -target 8, on the JDK the jar was built
  with: Temurin 11 for the vendored jar (its manifest: Build-Jdk 11.0.1), Temurin 8 for JitPack's (each as pinned
  and as Adoptium's .sha256.txt gives it);
- its Maven metadata: pom.xml the same as the source's, pom.properties and the manifest (build stamps only).

Anything else fails the check. Run by tools/checks/pins; needs curl, git, gpg and python3. Prints what it proved.

    discord_rpc_check.py ROOT
"""
import hashlib
import os
import subprocess
import sys
import tempfile
import zipfile

ROOT = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), '..', '..'))
KEYS = os.path.join(ROOT, 'tools', 'clients', 'keys')

VENDORED = ('clients/openrsc/PC_Client/lib/discord-rpc.jar',
            '197b5686e2e98dd7aebfc69b2a7ac64294316ae8a36cd196c7591fcc419729bb')
JITPACK = ('https://jitpack.io/com/github/Vatuu/discord-rpc/1.6.2/discord-rpc-1.6.2.jar',
           '9d347944144ab5d777e16d6e8be108de0c5bf5f6c8cf4f2e04e5d2dd69fbb54e')
JNA = ('https://repo1.maven.org/maven2/net/java/dev/jna/jna/4.5.1/jna-4.5.1.jar',
       'fbc9de96a0cc193a125b4008dbc348e9ed54e5e13fc67b8ed40e645d303cc51b')
JNA_KEY = 'FA7929F83AD44C4590F6CC6815C71C0A4E0B8EDD'
DISCORD = {
    'discord-rpc-win.zip': '4761bc43dde44fb4d58aa640e6a1bf7e300596488b9bd9091497b4b4597dff3f',
    'discord-rpc-linux.zip': 'dac1f5dc6bedaeab1cc3c2c7fd4261e00838c81619c3ee325f3723c3d55ee03a',
    'discord-rpc-osx.zip': 'acc96d5f3ed66b0c8bb7b767e4d16ec839c167d7c502b1912324bf08f7f3e6c5',
}
DISCORD_URL = 'https://github.com/discord/discord-rpc/releases/download/v3.4.0/'
# The jar's path of each system's library, and the release zip's.
NATIVES = {
    'win-x86/discord-rpc.dll': 'discord-rpc/win32-dynamic/bin/discord-rpc.dll',
    'win-x64/discord-rpc.dll': 'discord-rpc/win64-dynamic/bin/discord-rpc.dll',
    'linux/libdiscord-rpc.so': 'discord-rpc/linux-dynamic/lib/libdiscord-rpc.so',
    'darwin/libdiscord-rpc.dylib': 'discord-rpc/osx-dynamic/lib/libdiscord-rpc.dylib',
}
VATUU = ('https://github.com/Vatuu/discord-rpc.git', '0293d579e74e67d3e118b52c64e9eb392f96c01f')
JDKS = {
    11: ('https://github.com/adoptium/temurin11-binaries/releases/download/jdk-11.0.30%2B7/'
         'OpenJDK11U-jdk_x64_linux_hotspot_11.0.30_7.tar.gz',
         '1911fa4010d59985d4cba9f4295c704ae64d08dfc3c2d5747bbc18655b1e911a'),
    8: ('https://github.com/adoptium/temurin8-binaries/releases/download/jdk8u492-b09/'
        'OpenJDK8U-jdk_x64_linux_hotspot_8u492b09.tar.gz',
        'da257f161d7f8c6ca5b0e5d9e4090f65ac28c5e398072e68b8ae87988b1d1a2e'),
}
POM = 'META-INF/maven/net.arikia.dev/discord-rpc/pom.xml'
STAMPS = {'META-INF/MANIFEST.MF', 'META-INF/maven/net.arikia.dev/discord-rpc/pom.properties',
          'META-INF/maven/net.arikia.dev/drpc-releases/pom.properties',
          'META-INF/maven/net.arikia.dev/drpc-releases/pom.xml'}


def fail(msg):
    sys.exit(f'discord-rpc: {msg}')


def sha(data, algo='sha256'):
    return hashlib.new(algo, data).hexdigest()


def fetch(url, path):
    subprocess.run(['curl', '-fsSL', '--retry', '5', '--retry-all-errors', '-o', path, url], check=True)
    with open(path, 'rb') as f:
        return f.read()


def pinned(url, want, path):
    data = fetch(url, path)
    if sha(data) != want:
        fail(f'{url} is {sha(data)}, pinned {want}')
    return data


def entries(path):
    with zipfile.ZipFile(path) as z:
        return {i.filename: z.read(i) for i in z.infolist() if not i.is_dir()}


def gpg_verify(tmp, key, sig, data_path):
    home = tempfile.mkdtemp(dir=tmp)
    subprocess.run(['gpg', '--batch', '--quiet', '--homedir', home, '--import', key], check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    r = subprocess.run(['gpg', '--batch', '--homedir', home, '--status-fd', '1', '--verify', sig, data_path],
                       capture_output=True, text=True)
    good = [l.split()[2] for l in r.stdout.splitlines() if l.startswith('[GNUPG:] VALIDSIG ')]
    return r.returncode == 0 and good


def compiled(tmp, source, jdk):
    url, want = JDKS[jdk]
    tgz = os.path.join(tmp, f'jdk{jdk}.tar.gz')
    pinned(url, want, tgz)
    published = fetch(url + '.sha256.txt', tgz + '.sha256.txt').decode().split()[0]
    if published != want:
        fail(f"Temurin {jdk}: Adoptium's .sha256.txt says {published}, pinned {want}")
    home = os.path.join(tmp, f'jdk{jdk}')
    os.makedirs(home)
    subprocess.run(['tar', '-xzf', tgz, '-C', home, '--strip-components=1'], check=True)
    out = os.path.join(tmp, f'classes{jdk}')
    os.makedirs(out)
    srcs = [os.path.join(d, f) for d, _, fs in os.walk(os.path.join(source, 'src', 'main', 'java'))
            for f in fs if f.endswith('.java')]
    subprocess.run([os.path.join(home, 'bin', 'javac'), '-nowarn', '-g', '-source', '8', '-target', '8',
                    '-encoding', 'UTF-8', '-cp', os.path.join(tmp, 'jna.jar'), '-d', out, *srcs],
                   check=True, stderr=subprocess.DEVNULL)
    classes = {}
    for d, _, fs in os.walk(out):
        for f in fs:
            p = os.path.join(d, f)
            with open(p, 'rb') as fh:
                classes[os.path.relpath(p, out)] = fh.read()
    return classes


def check(name, jar, jna, natives, classes, pom):
    counts = {'JNA': 0, "Discord's": 0, 'Vatuu': 0, 'metadata': 0}
    for path, data in sorted(jar.items()):
        if path.startswith('com/sun/jna/'):
            if jna.get(path) != data:
                fail(f'{name}: {path} is not jna-4.5.1.jar\'s')
            counts['JNA'] += 1
        elif path in NATIVES:
            if natives[path] != data:
                fail(f"{name}: {path} is not Discord's v3.4.0 {NATIVES[path]}")
            counts["Discord's"] += 1
        elif path.startswith('net/arikia/'):
            if classes.get(path) != data:
                fail(f'{name}: {path} is not what javac makes of Vatuu/discord-rpc {VATUU[1][:12]}')
            counts['Vatuu'] += 1
        elif path == POM:
            if data != pom:
                fail(f'{name}: {path} is not the source\'s pom.xml')
            counts['metadata'] += 1
        elif path in STAMPS:
            counts['metadata'] += 1
        else:
            fail(f'{name}: {path} has no publisher')
    missing = [p for p in classes if p not in jar] + [p for p in NATIVES if p not in jar]
    if missing:
        fail(f'{name}: lacks {", ".join(missing)}')
    print(f'discord-rpc: {name}: {len(jar)} files, each its publisher\'s: '
          + ', '.join(f'{v} {k}' for k, v in counts.items()))


def main():
    with tempfile.TemporaryDirectory() as tmp:
        with open(os.path.join(ROOT, VENDORED[0]), 'rb') as f:
            vendored = f.read()
        if sha(vendored) != VENDORED[1]:
            fail(f'{VENDORED[0]} is {sha(vendored)}, pinned {VENDORED[1]}')
        pinned(JITPACK[0], JITPACK[1], os.path.join(tmp, 'jitpack.jar'))

        jna_path = os.path.join(tmp, 'jna.jar')
        jna_bytes = pinned(JNA[0], JNA[1], jna_path)
        central_sha1 = fetch(JNA[0] + '.sha1', os.path.join(tmp, 'jna.sha1')).decode().split()[0]
        if sha(jna_bytes, 'sha1') != central_sha1:
            fail("jna-4.5.1.jar is not Central's .sha1")
        fetch(JNA[0] + '.asc', os.path.join(tmp, 'jna.asc'))
        signers = gpg_verify(tmp, os.path.join(KEYS, f'jna-{JNA_KEY}.asc'), os.path.join(tmp, 'jna.asc'), jna_path)
        if signers != [JNA_KEY]:
            fail(f'jna-4.5.1.jar: no good signature by {JNA_KEY} ({signers})')
        print(f"discord-rpc: jna-4.5.1.jar: as pinned, Central's .sha1, signed by {JNA_KEY}")
        jna = entries(jna_path)

        natives = {}
        for z, want in DISCORD.items():
            p = os.path.join(tmp, z)
            pinned(DISCORD_URL + z, want, p)
            got = entries(p)
            for jar_path, zip_path in NATIVES.items():
                if zip_path in got:
                    natives[jar_path] = got[zip_path]
        print("discord-rpc: Discord's v3.4.0 release zips: as pinned")

        source = os.path.join(tmp, 'vatuu')
        subprocess.run(['git', 'init', '-q', source], check=True)
        subprocess.run(['git', '-C', source, 'fetch', '-q', '--depth', '1', VATUU[0], VATUU[1]], check=True)
        subprocess.run(['git', '-C', source, '-c', 'advice.detachedHead=false', 'checkout', '-q', VATUU[1]],
                       check=True)
        with open(os.path.join(source, 'pom.xml'), 'rb') as f:
            pom = f.read()
        classes = {11: compiled(tmp, source, 11), 8: compiled(tmp, source, 8)}

        check(VENDORED[0], entries(os.path.join(ROOT, VENDORED[0])), jna, natives, classes[11], pom)
        check('IdleRSC\'s com.github.Vatuu:discord-rpc:1.6.2', entries(os.path.join(tmp, 'jitpack.jar')), jna,
              natives, classes[8], pom)


if __name__ == '__main__':
    main()
