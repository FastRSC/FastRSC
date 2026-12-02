#!/usr/bin/env python3
"""dataroot.py <embedded jar> <out base>: a reference jar's data roots as the bot's integration tests make them
(EmbeddedServers.extractData and customData in headless-bot-java): <base>/<jar sha16> for Uranium and
<base>/<jar sha16>-custom-6fea6389 for the custom worlds, whose database schema has the custom addons appended. Prints
each root with its digest, as a recording's META holds it (DataRoots.digest: sha256 over the sorted lines
'path NUL sha256hex LF', links followed). A server's first boot adds the empty ipbans.txt and ipmutes.txt, which the
digests of recorded roots include, so they are made here too (docs/upstream-tracking.md §3.6)."""
import hashlib, os, sys, zipfile, shutil
jar, base = sys.argv[1], sys.argv[2]
sha = hashlib.sha256(open(jar, 'rb').read()).hexdigest()[:16]
plain = os.path.join(base, sha)
if not os.path.isdir(plain):
    with zipfile.ZipFile(jar) as z:
        for n in z.namelist():
            if n.endswith('/') or not n.startswith('data/'):
                continue
            out = os.path.join(plain, n[5:])
            os.makedirs(os.path.dirname(out), exist_ok=True)
            with z.open(n) as i, open(out, 'wb') as o:
                shutil.copyfileobj(i, o)
addons = ["add_auctionhouse", "add_bank_presets", "add_clans", "add_equipment_tab", "add_npc_kill_counting"]
recipe = "1:" + ",".join(addons)
custom = plain + "-custom-" + hashlib.sha256(recipe.encode()).hexdigest()[:8]
if not os.path.isdir(custom):
    os.makedirs(custom)
    for e in os.listdir(plain):
        src = os.path.join(plain, e)
        if e == "database":
            shutil.copytree(src, os.path.join(custom, e))
        else:
            os.symlink(src, os.path.join(custom, e))
    sq = os.path.join(custom, "database", "sqlite")
    s = open(os.path.join(sq, "core.sqlite"), encoding="utf-8").read()
    for a in addons:
        s += "\n" + open(os.path.join(sq, "addons", a + ".sqlite"), encoding="utf-8").read()
    open(os.path.join(sq, "core.sqlite"), "w", encoding="utf-8").write(s)
def digest(root):
    files = []
    for d, _, fs in os.walk(root, followlinks=True):
        for f in fs:
            p = os.path.join(d, f)
            if os.path.isfile(p):
                files.append(os.path.relpath(p, root).replace(os.sep, "/"))
    h = hashlib.sha256()
    for r in sorted(files):
        h.update(r.encode() + b"\0" + hashlib.sha256(open(os.path.join(root, r), "rb").read()).hexdigest().encode() + b"\n")
    return h.hexdigest()
for name in ("ipbans.txt", "ipmutes.txt"):
    for r in (plain, custom):
        open(os.path.join(r, name), "a").close()
for r in (plain, custom):
    print(r, digest(r))
