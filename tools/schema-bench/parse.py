# A summary line per stream run: python3 parse.py [runs-*.txt ...], by default the scratch directory's (run.sh's SCRATCH).
import glob, os, re, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
import lab_env  # noqa: E402
runs = {}
scratch = os.environ.get('SCRATCH') or (sys.argv[1:] and '.') or lab_env.need('FASTRSC_DATA') + '/scratch/schema'
for f in sys.argv[1:] or sorted(glob.glob(scratch + '/runs-*.txt')):
    cur = None
    for line in open(f):
        line = line.rstrip('\n')
        m = re.match(r'=== (\S+) ', line)
        if m:
            cur = m.group(1); runs[cur] = {'tables': {}, 'rmgr': {}}; continue
        if cur is None: continue
        r = runs[cur]
        if m := re.match(r'saves (\d+) \(([\d.]+)/s.*transactions (\d+) \(([\d.]+) saves each', line):
            r['saves'] = int(m.group(1)); r['rate'] = float(m.group(2)); r['tx'] = int(m.group(3))
        elif m := re.match(r'save latency p50 ([\d.]+) ms, p99 ([\d.]+) ms, max ([\d.]+)', line):
            r['p50'], r['p99'], r['max'] = map(float, m.groups())
        elif m := re.match(r'transaction p50 ([\d.]+) ms, p99 ([\d.]+)', line):
            r['tp50'], r['tp99'] = map(float, m.groups())
        elif m := re.match(r'lane JVM per save: (\d+) bytes allocated, ([\d.]+) us', line):
            r['alloc'] = int(m.group(1)); r['jcpu'] = float(m.group(2))
        elif m := re.match(r'WAL (\d+) bytes \((\d+) a save, ([\d.]+) MB/s\), (\d+) records, (\d+) full-page images \(([\d.]+) a save', line):
            r['wal'] = int(m.group(1)); r['walsave'] = int(m.group(2)); r['walmbs'] = float(m.group(3)); r['fpi'] = int(m.group(5)); r['fpisave'] = float(m.group(6))
        elif m := re.match(r'pg_stat_io writes: relation (\d+) bytes \(([\d.]+) MB/s\), wal (\d+) bytes \(([\d.]+) MB/s\), wal fsyncs (\d+)', line):
            r['relw'] = int(m.group(1)); r['relmbs'] = float(m.group(2)); r['walw'] = int(m.group(3)); r['walwmbs'] = float(m.group(4)); r['fsyncs'] = int(m.group(5))
        elif m := re.match(r'Postgres CPU ([\d.]+) s \(([\d.]+) us a save, ([\d.]+) cores', line):
            r['pgcpu'] = float(m.group(1)); r['pgus'] = float(m.group(2)); r['pgcores'] = float(m.group(3))
        elif m := re.match(r'dead tuples made: (\d+) \((\d+) a minute, ([\d.]+) a save', line):
            r['dead'] = int(m.group(1)); r['deadmin'] = int(m.group(2)); r['deadsave'] = float(m.group(3))
        elif m := re.match(r'checkpoints (\d+), buffers written by them (\d+); commits (\d+)', line):
            r['ckpts'] = int(m.group(1)); r['ckbuf'] = int(m.group(2)); r['commits'] = int(m.group(3))
        else:
            f2 = line.split('\t')
            if len(f2) == 11 and f2[1].isdigit():
                r['tables'][f2[0]] = f2[1:]
            elif len(f2) == 5 and f2[1].isdigit() and not f2[0].isdigit():
                r['rmgr'][f2[0]] = list(map(int, f2[1:]))
for k, r in runs.items():
    if 'saves' not in r: continue
    nonhot = sum(int(t[4]) for t in r['tables'].values())
    fpib = sum(v[2] for v in r['rmgr'].values())
    print(f"{k}: rate {r['rate']} p50 {r['p50']} p99 {r['p99']} max {r['max']} | WAL/save {r['walsave']} fpi/save {r['fpisave']} WAL MB/s {r['walmbs']} fpi bytes {fpib/1e6:.0f}MB of {r['wal']/1e6:.0f}MB | rel {r['relmbs']} walw {r['walwmbs']} fsyncs {r['fsyncs']} | pg {r['pgus']}us {r['pgcores']}c | dead/save {r['deadsave']} /min {r['deadmin']} moved {nonhot} | jvm {r['alloc']}B {r['jcpu']}us | ckpts {r['ckpts']}")
