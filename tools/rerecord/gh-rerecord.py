#!/usr/bin/env python3
"""gh-rerecord.py: the steps of a re-recording on GitHub's runners (.github/workflows/rerecord.yml, tools/rerecord/gh-rerecord).

    gh-rerecord.py prepare PLAN CORPUS MANIFEST OUTROOT WORK
        Here, before a run. PLAN is a rerecord plan (one row a file: #id mode out source client sequence suffix
        overrides root zstd scenario ticks old), CORPUS the corpus directory, MANIFEST the decrypted MANIFEST of the
        recordings' full set (or - for none), OUTROOT where the new files will go. Writes WORK/plan.tsv, the runner's
        plan (each source as rec:<path in the set>, when the set holds that file with the same size, else as
        sent:<id>/<name>, each with its SHA-256 and its META's zone and locale), and WORK/sources.<n>.tar, the files to
        send: the sources the set does not hold and, for a META that carries no confs, its conf.base file under
        home/, as the boot reads it under the home directory. Refuses a plan that names an id twice, two rows that make
        one file, or a file that is already in OUTROOT.
    gh-rerecord.py roots JAR DIR
        The jar's data root and its custom root under DIR, made as the bot's ITs make them (EmbeddedServers.extractData,
        customData) when missing; prints the two paths.
    gh-rerecord.py deal PLAN SHARDS SHARD
        The runner plan's rows for one shard: by ticks, longest first, each to the shard with the fewest so far.
    gh-rerecord.py counts RES
        One line for the public log: rows, recorded, with problems, failed, and the verify's verdict counts. Exits 1
        when a row failed or had problems, or a new file did not replay CLEAN.
    gh-rerecord.py place FETCHED OUTROOT RUN
        Here, after a run: each recorded file from FETCHED/shard-<n>/files/ into OUTROOT at its path, never over a file
        that is there; each new corpus's results.jsonl (results-<RUN>.jsonl beside one that is there). Prints the
        files that failed, had problems or did not replay CLEAN, then the totals.
"""
import glob
import hashlib
import json
import os
import shutil
import struct
import sys
import tarfile
import tempfile
import zipfile

ADDONS = ['add_auctionhouse', 'add_bank_presets', 'add_clans', 'add_equipment_tab', 'add_npc_kill_counting']
RECIPE = hashlib.sha256(('1:' + ','.join(ADDONS)).encode()).hexdigest()[:8]
# The empty files a server writes into its data root at its first boot: they count in the data root's digest.
BOOT_FILES = ['ipbans.txt', 'ipmutes.txt']
# GitHub refuses a file over 100 MB; age adds little.
PART = 90 * 1024 * 1024
PLAN_HEAD = '#id\tmode\tout\tsource\tsha256\tclient\tsequence\tsuffix\toverrides\troot\tzstd\tscenario\tticks\tzone\tlocale\n'


def die(msg):
    sys.exit(f'gh-rerecord: {msg}')


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def meta(path):
    import zstandard
    with open(path, 'rb') as f:
        if f.read(4) != b'RRC\x01':
            die(f'{path}: no rrec')
        f.seek(16)
        codec, raw, stored, _ = struct.unpack('>BIII', f.read(13))
        b = f.read(stored)
        if codec == 1:
            b = zstandard.ZstdDecompressor().decompress(b, max_output_size=raw)
    return json.JSONDecoder().raw_decode(b[b.find(b'{"'):].decode('utf-8', 'replace'))[0]


def under_home(path):
    """The path the boot reads a conf.base at (Boot.underThisHome): the same path under this home directory."""
    home = os.path.expanduser('~')
    if path.startswith(home + '/'):
        return path
    parts = path.split('/')
    if len(parts) > 3 and parts[1] == 'home':
        return os.path.join(home, *parts[3:])
    return path


def rows_of(path):
    with open(path, encoding='utf-8') as f:
        return [line.rstrip('\n').split('\t') for line in f if line.strip() and not line.startswith('#')]


def prepare(plan, corpus, manifest, outroot, work):
    corpus = os.path.realpath(corpus)
    outroot = os.path.realpath(outroot)
    have = {}
    if manifest != '-':
        with open(manifest, encoding='utf-8') as f:
            for line in f:
                if line.strip() and not line.startswith('#'):
                    r = line.rstrip('\n').split('\t')
                    have[r[0]] = int(r[1])
    rows = rows_of(plan)
    if not rows:
        die(f'{plan} has no rows')
    ids, outs, bad = set(), set(), []
    for r in rows:
        if len(r) != 13:
            die(f'{plan}: a row of {len(r)} columns, not 13: {r[:3]}')
        if r[0] in ids:
            die(f'{plan} names id {r[0]} twice')
        ids.add(r[0])
        if r[2] in outs:
            die(f'{plan}: two rows make {r[2]}')
        outs.add(r[2])
        if os.path.lexists(os.path.join(outroot, r[2])):
            bad.append(r[2])
    if bad:
        die(f'{len(bad)} file(s) of the plan are in {outroot} already, never written over: {", ".join(bad[:5])}')
    os.makedirs(work, exist_ok=True)
    members, out, from_set = {}, [], 0
    for r in rows:
        rid, mode, dst, src = r[0], r[1], r[2], r[3]
        if not os.path.isfile(src):
            die(f'row {rid}: no source {src}')
        m = meta(src)
        zone, locale = m.get('zone') or '-', m.get('locale') or '-'
        real = os.path.realpath(src)
        rel = os.path.relpath(real, corpus)
        key = 'fastrsc-corpus/' + rel
        if not rel.startswith('..') and have.get(key) == os.path.getsize(real):
            where = 'rec:' + key
            from_set += 1
        else:
            name = f'{rid}/{os.path.basename(src)}'
            members['sent/' + name] = real
            where = 'sent:' + name
        if not m.get('confs'):
            base = m.get('conf', {}).get('base')
            local = under_home(base) if base else None
            if not local or not os.path.isfile(local):
                die(f'row {rid}: its META carries no confs, and its conf.base {base} is not here to send')
            members['home/' + os.path.relpath(local, os.path.expanduser('~'))] = local
        out.append([rid, mode, dst, where, sha256(real)] + r[4:12] + [zone, locale])
    with open(os.path.join(work, 'plan.tsv'), 'w', encoding='utf-8') as f:
        f.write(PLAN_HEAD)
        for r in out:
            f.write('\t'.join(r) + '\n')
    n, size, part = 0, 0, None
    for name in sorted(members):
        s = os.path.getsize(members[name])
        if s > PART:
            die(f'{members[name]} is over {PART} bytes, more than one part takes')
        if part is None or size + s > PART:
            if part:
                part.close()
            part = tarfile.open(os.path.join(work, f'sources.{n}.tar'), 'w', format=tarfile.GNU_FORMAT)
            n, size = n + 1, 0
        info = tarfile.TarInfo(name)
        info.size, info.mode = s, 0o644
        with open(members[name], 'rb') as f:
            part.addfile(info, f)
        size += s
    if part:
        part.close()
    sent = sum(1 for r in out if r[3].startswith('sent:'))
    print(f'{len(out)} rows: {from_set} sources from the full set, {sent} sent '
          f'({sum(os.path.getsize(p) for p in members.values()) // 1024} KiB in {n} part(s))')


def roots(jar, x):
    os.makedirs(x, exist_ok=True)
    with open(jar, 'rb') as f:
        h = hashlib.sha256(f.read()).hexdigest()[:16]
    d = os.path.join(x, h)
    if not os.path.isdir(d):
        tmp = tempfile.mkdtemp(prefix=h + '.', dir=x)
        with zipfile.ZipFile(jar) as z:
            for e in z.infolist():
                if e.is_dir() or not e.filename.startswith('data/'):
                    continue
                p = os.path.normpath(os.path.join(tmp, e.filename[5:]))
                if not p.startswith(tmp + os.sep):
                    die(f'{jar}: {e.filename} leaves the data root')
                os.makedirs(os.path.dirname(p), exist_ok=True)
                with z.open(e) as s, open(p, 'wb') as t:
                    shutil.copyfileobj(s, t)
        boot_files(tmp)
        os.rename(tmp, d)
    c = d + '-custom-' + RECIPE
    if not os.path.isdir(c):
        tmp = tempfile.mkdtemp(prefix=os.path.basename(c) + '.', dir=x)
        for n in os.listdir(d):
            if n in BOOT_FILES:
                continue
            if n == 'database':
                shutil.copytree(os.path.join(d, n), os.path.join(tmp, n))
            else:
                os.symlink(os.path.join(d, n), os.path.join(tmp, n))
        boot_files(tmp)
        sq = os.path.join(tmp, 'database', 'sqlite')
        schema = open(os.path.join(sq, 'core.sqlite')).read()
        for a in ADDONS:
            schema += '\n' + open(os.path.join(sq, 'addons', a + '.sqlite')).read()
        open(os.path.join(sq, 'core.sqlite'), 'w').write(schema)
        os.rename(tmp, c)
    print(d, c)


def boot_files(root):
    for n in BOOT_FILES:
        p = os.path.join(root, n)
        if not os.path.lexists(p):
            open(p, 'w').close()


def deal(plan, shards, shard):
    rows = sorted(rows_of(plan), key=lambda r: (-int(r[12]), int(r[0])))
    load = [0] * shards
    for r in rows:
        best = min(range(shards), key=lambda s: (load[s], s))
        load[best] += int(r[12]) + 50
        if best == shard:
            print('\t'.join(r))


def results(res):
    return [json.load(open(f)) for f in sorted(glob.glob(os.path.join(res, 'results', '*.json')))]


def problem(r):
    return r['exit'] != 0 or (r['mode'] == 'rerecord' and (r['result'] or {}).get('problems') != [])


def verdicts(res):
    """Each new file's verdict in the verify's reports: out path -> verdict."""
    out = {}
    for rep in glob.glob(os.path.join(res, 'verify', '*.txt')):
        for line in open(rep, errors='replace'):
            w = line.split()
            if len(w) >= 2 and w[0] in ('CLEAN', 'DIVERGED', 'FAILED', 'REFUSED', 'ERROR', 'STOPPED') \
                    and '/files/' in w[1]:
                out[w[1].split('/files/', 1)[1]] = w[0]
    return out


def counts(res):
    rs = results(res)
    v = verdicts(res)
    by = {}
    for x in v.values():
        by[x] = by.get(x, 0) + 1
    print(f'{len(rs)} rows: {sum(1 for r in rs if r["exit"] == 0)} recorded, '
          f'{sum(1 for r in rs if r["exit"] == 0 and problem(r))} with problems, {sum(1 for r in rs if r["exit"] != 0)} failed; '
          f'replayed on the jar: ' + (', '.join(f'{k} {n}' for k, n in sorted(by.items())) or 'none'))
    return 1 if any(problem(r) for r in rs) or any(x != 'CLEAN' for x in v.values()) else 0


def place(fetched, outroot, run):
    rs, v, placed, kept, new = [], {}, 0, [], {}
    for d in sorted(glob.glob(os.path.join(fetched, 'shard-*'))):
        v.update(verdicts(d))
        for r in results(d):
            rs.append(r)
            src = os.path.join(d, 'files', r['out'])
            dst = os.path.join(outroot, r['out'])
            corpus = r['out'].split('/')[0]
            if corpus not in new:
                new[corpus] = not os.path.exists(os.path.join(outroot, corpus))
            if r['exit'] == 0 and os.path.isfile(src):
                if os.path.lexists(dst):
                    kept.append(r['out'])
                    continue
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                shutil.move(src, dst)
                placed += 1
    for corpus in sorted(new):
        os.makedirs(os.path.join(outroot, corpus), exist_ok=True)
        j = os.path.join(outroot, corpus, 'results.jsonl')
        if os.path.exists(j):
            j = os.path.join(outroot, corpus, f'results-{run}.jsonl')
        with open(j, 'x', encoding='utf-8') as f:
            for r in sorted(rs, key=lambda r: int(r['id'])):
                if r['out'].split('/')[0] == corpus:
                    f.write(json.dumps(r, separators=(',', ':')) + '\n')
    bad = 0
    for r in sorted(rs, key=lambda r: int(r['id'])):
        if problem(r):
            bad += 1
            print('BAD', r['id'], r['out'], 'exit', r['exit'], 'problems', (r['result'] or {}).get('problems'))
        elif v and v.get(r['out']) != 'CLEAN':
            bad += 1
            print('NOT CLEAN', r['id'], r['out'], v.get(r['out'], 'not replayed'))
    for k in kept:
        print('KEPT', k, '(a file was there already: the new one stays in', fetched + ')')
    ticks = sum((r['result'] or {}).get('ticks', 0) for r in rs)
    clean = sum(1 for x in v.values() if x == 'CLEAN')
    print(f'{len(rs)} files, {bad} bad, {ticks} ticks; {placed} written to {outroot} '
          f'({", ".join(sorted(new))}); {clean} of {len(v)} replayed CLEAN on the jar')
    return 1 if bad or kept or not rs else 0


def main():
    a = sys.argv[1:]
    if a[:1] == ['prepare'] and len(a) == 6:
        prepare(*a[1:])
    elif a[:1] == ['roots'] and len(a) == 3:
        roots(a[1], a[2])
    elif a[:1] == ['deal'] and len(a) == 4:
        deal(a[1], int(a[2]), int(a[3]))
    elif a[:1] == ['counts'] and len(a) == 2:
        sys.exit(counts(a[1]))
    elif a[:1] == ['place'] and len(a) == 4:
        sys.exit(place(a[1], a[2], a[3]))
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main()
