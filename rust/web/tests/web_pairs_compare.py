#!/usr/bin/env python3
"""Compares two runs of the website's web tests, as WebFixture's recorder writes them (web/src/test's WirePairs):
`web_pairs_compare.py <java pairs dir> <rust pairs dir> [<report file>]`.

Each test class's file holds its exchanges with the site in order, `### <test> #<n>`, `> <request>`, `< <response>`,
bytes escaped as WebWireRecorder.escape escapes them, and a `## skipped <test>` line for each test the site skipped.
The exchanges of each test method are compared in order, byte for byte but for
what is a time or random in either run, masked alike on both sides:

- a `Last-Modified` at or after the class's first `Date` less a minute (a file the test wrote; one the build wrote
  before the run is compared);
- any other time from two days before the class's first `Date` to 40 days after (a session's or a cookie's end): the
  `Date` header, a cookie's `Expires`, an ISO instant, epoch milliseconds or seconds, a `Retry-After`, and a cookie's
  `Max-Age` of a day or more (a session's end less now; the times a test fixes, a bake's `2026-01-01`, are compared);
- the realm cards' frame of now (`RealmCard3d.frame`, the wall clock's 5 s), in a path, `?v=` or a `"frame"`, and a
  `card.jpg` asked for without `?v=` (the frame of now's): an exchange that differs and has one is counted apart, as
  `frame of now`, as what the frame shows is the clock's;
- a random value: a launcher user code (a `"userCode"`'s value, `ABCD-EFGH` and the test's spacings of it), and, where
  the other run's test method never sent it (one both runs sent is compared), a user's handle (8 of the base32 the
  database draws them from, V21__public_handles.sql) or a token (16 or more of letters, digits, `-` and `_`, with a
  digit and a letter or both cases among them). Each run's are numbered
  in the order the test method first met them, so a value that comes back where it was given must come back in the
  other run too;
- a loopback port, numbered alike (the site's, the proxy's and the fake provider's differ from run to run);
- `Content-Length` where it is the body's length, and chunk sizes, each then its chunk's data's: the bodies compare.

Java's `Map.of` and `Set.of` iterate in an order drawn at each JVM's start, in the site's answers and in the test's own
requests alike, so two Java runs differ in it too. An exchange that differs only in the order of a JSON object's
members (a body, or a page's boot block) is counted apart, as `key order`; a test method whose exchanges match only
when taken out of order (its requests made in a `Map.of`'s order) is counted as `reordered`.

A test method one run skipped, or with exchanges in one run alone, is listed, not compared. Prints a line a class
and, per differing exchange, the first lines that differ; with a report file, every differing exchange whole, masked.
"""

import json
import re
import sys
from collections import OrderedDict
from datetime import datetime, timezone
from email.utils import parsedate_to_datetime
from pathlib import Path


def unescape(s):
    out = bytearray()
    i = 0
    n = len(s)
    while i < n:
        c = s[i]
        if c != "\\":
            out.append(ord(c))
            i += 1
            continue
        e = s[i + 1]
        if e == "r":
            out.append(13)
        elif e == "n":
            out.append(10)
        elif e == "t":
            out.append(9)
        elif e == "\\":
            out.append(92)
        elif e == "x":
            out.append(int(s[i + 2 : i + 4], 16))
            i += 2
        i += 2
    return bytes(out)


def read(path):
    """The file's exchanges by test method, in order, and the tests it skipped: ({test: [(request, response)]}, set)."""
    tests = OrderedDict()
    skipped = set()
    if not path.exists():
        return tests, skipped
    lines = path.read_text(encoding="utf-8").split("\n")
    i = 0
    while i < len(lines):
        line = lines[i]
        if line.startswith("## skipped "):
            skipped.add(line[len("## skipped ") :])
        if not line.startswith("### "):
            i += 1
            continue
        test = line[4 : line.rindex(" #")]
        req = unescape(lines[i + 1][2:]) if i + 1 < len(lines) and lines[i + 1].startswith("> ") else b""
        res = unescape(lines[i + 2][2:]) if i + 2 < len(lines) and lines[i + 2].startswith("< ") else b""
        tests.setdefault(test, []).append((req, res))
        i += 3
    return tests, skipped


HTTP_DATE = re.compile(r"(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun), \d\d[ -][A-Z][a-z]{2}[ -]\d{4} \d\d:\d\d:\d\d GMT")
ISO = re.compile(r"\d{4}-\d\d-\d\d[T ]\d\d:\d\d:\d\d(?:\.\d{1,9})?(?:Z|[+-]\d\d:?\d\d)?")
EPOCH_MS = re.compile(r"(?<![\w.])1[789]\d{11}(?![\w.])")
EPOCH_S = re.compile(r"(?<![\w.])1[789]\d{8}(?![\w.])")
TOKEN = re.compile(r"(?<![A-Za-z0-9_-])(?:(?=[A-Za-z0-9_-]*\d)(?=[A-Za-z0-9_-]*[A-Za-z])|(?=[A-Za-z0-9_-]*[a-z])"
                   r"(?=[A-Za-z0-9_-]*[A-Z]))[A-Za-z0-9_-]{16,}(?![A-Za-z0-9_-])")
HANDLE = re.compile(r"(?<![A-Za-z0-9_-])[0-9a-hjkmnp-tv-z]{8}(?![A-Za-z0-9_-])")
USER_CODE_FIELD = re.compile(r'("userCode":")([^"]*)(")')
FRAME = re.compile(r"(card3d/|card\.jpg\?v=|\"frame\":)(\d{9})(?!\d)")
NOW_CARD = re.compile(r"/card\.jpg(?= |\?(?![^ ]*\bv=))")
MAX_AGE = re.compile(r"(?<=Max-Age=)(\d{5,})")
USER_CODE = re.compile(r"(?<![A-Za-z0-9_-])(?:[A-Z]{4}-[A-Z]{4}|[a-z]{4} - [a-z]{4})(?![A-Za-z0-9_-])")
PORT = re.compile(r"(127\.0\.0\.1|localhost):(\d{2,5})")
BOOT = re.compile(r'(<script id="boot" type="application/json">)(.*?)(</script>)', re.S)
DAY = 86400


def first_date(tests):
    for pairs in tests.values():
        for _, res in pairs:
            m = re.search(rb"\r\nDate: ([^\r]*)", res)
            if m:
                return parsedate_to_datetime(m.group(1).decode()).timestamp()
    return None


def parse_time(s):
    try:
        if HTTP_DATE.fullmatch(s):
            return parsedate_to_datetime(s.replace("-", " ")).timestamp()
        t = s.replace(" ", "T")
        if t.endswith("Z"):
            t = t[:-1] + "+00:00"
        if re.search(r"[+-]\d{4}$", t):
            t = t[:-2] + ":" + t[-2:]
        frac = re.search(r"\.(\d+)", t)
        if frac and len(frac.group(1)) > 6:
            t = t.replace(frac.group(0), "." + frac.group(1)[:6])
        d = datetime.fromisoformat(t)
        if d.tzinfo is None:
            d = d.replace(tzinfo=timezone.utc)
        return d.timestamp()
    except ValueError:
        return None


class Masker:
    """One run's masking of one test method's exchanges: `others` the other run's tokens there."""

    def __init__(self, start, others):
        self.start = start
        self.others = others
        self.values = {}
        self.ports = {}

    def near(self, t):
        return t is not None and self.start is not None and self.start - 2 * DAY <= t <= self.start + 40 * DAY

    def value(self, v):
        return "<v%d>" % self.values.setdefault(v, len(self.values) + 1)

    def text(self, s):
        def date(m):
            return "<time>" if self.near(parse_time(m.group(0))) else m.group(0)

        s = HTTP_DATE.sub(date, s)
        s = ISO.sub(date, s)
        s = EPOCH_MS.sub(lambda m: "<ms>" if self.near(int(m.group(0)) / 1000) else m.group(0), s)
        s = EPOCH_S.sub(lambda m: "<s>" if self.near(int(m.group(0))) else m.group(0), s)
        s = FRAME.sub(lambda m: m.group(1) + "<frame>" if self.near(int(m.group(2)) * 5) else m.group(0), s)
        s = NOW_CARD.sub("/card.jpg<frame>", s)
        s = MAX_AGE.sub(lambda m: "<time>" if int(m.group(1)) >= DAY else m.group(1), s)
        s = USER_CODE_FIELD.sub(lambda m: m.group(1) + self.value(re.sub(r"[ -]", "", m.group(2)).upper()) + m.group(3), s)
        s = TOKEN.sub(lambda m: m.group(0) if m.group(0) in self.others else self.value(m.group(0)), s)
        s = HANDLE.sub(lambda m: m.group(0) if m.group(0) in self.others else self.value(m.group(0)), s)
        s = USER_CODE.sub(lambda m: m.group(0) if m.group(0) in self.others
                          else self.value(re.sub(r"[ -]", "", m.group(0)).upper()), s)
        return PORT.sub(lambda m: "%s:<p%d>" % (m.group(1), self.ports.setdefault(m.group(2), len(self.ports) + 1)), s)

    def message(self, b):
        """A request's or response's text, masked: its head's lines, then its body (chunk by chunk)."""
        cut = b.find(b"\r\n\r\n")
        if cut < 0:
            return self.text(b.decode("latin-1"))
        head = b[:cut].decode("latin-1").split("\r\n")
        body = b[cut + 4 :]
        chunked = any(h.lower().startswith("transfer-encoding:") and "chunked" in h.lower() for h in head)
        out = []
        for h in head:
            name, _, value = h.partition(":")
            if name.lower() == "content-length" and value.strip() == str(len(body)):
                out.append(name + ": <the body's>")
            elif name.lower() == "retry-after":
                out.append(name + ": <time>")
            elif name.lower() == "last-modified":
                t = parse_time(value.strip())
                written = t is not None and self.start is not None and t >= self.start - 60
                out.append(name + ": <written by the test>" if written else h)
            else:
                out.append(self.text(h))
        out.append("")
        if chunked:
            rest = body
            while rest:
                eol = rest.find(b"\r\n")
                if eol < 0:
                    out.append("(cut) " + self.text(rest.decode("latin-1")))
                    break
                size = int(rest[:eol].split(b";")[0], 16)
                data = rest[eol + 2 : eol + 2 + size]
                out.append("[chunk%s] %s" % ("" if size == len(data) else " %d" % size, self.text(data.decode("latin-1"))))
                rest = rest[eol + 2 + size + 2 :]
                if size == 0:
                    if rest:
                        out.append("(trailer) " + rest.decode("latin-1"))
                    break
        else:
            out.append(self.text(body.decode("latin-1")))
        return "\n".join(out)


def tokens_of(pairs):
    seen = set()
    for req, res in pairs:
        for b in (req, res):
            t = b.decode("latin-1")
            seen.update(TOKEN.findall(t))
            seen.update(USER_CODE.findall(t))
            seen.update(HANDLE.findall(t))
    return seen


def canonical_json(text):
    """`text` as JSON with every object's members sorted; a placeholder where a value was masked taken as a string."""
    try:
        return json.dumps(json.loads(re.sub(r"([:\[,])(<[a-z]+\d*>)(?=[,\]}])", r'\1"\2"', text)), sort_keys=True)
    except ValueError:
        return None


def unordered(text):
    """The masked exchange with every JSON object's members in one order: a body that is JSON, a page's boot block."""
    out = []
    for line in text.split("\n"):
        prefix = ""
        m = re.match(r"(\[chunk[^\]]*\] )(.*)$", line)
        if m:
            prefix, line = m.group(1), m.group(2)
        c = canonical_json(line)
        if c is None:
            line = BOOT.sub(lambda b: b.group(1) + (canonical_json(b.group(2)) or b.group(2)) + b.group(3), line)
        out.append(prefix + (c if c is not None else line))
    return "\n".join(out)


def first_difference(a, b):
    al, bl = a.split("\n"), b.split("\n")
    i = next((i for i in range(min(len(al), len(bl))) if al[i] != bl[i]), min(len(al), len(bl)))
    return (al[i][:300] if i < len(al) else "(end)"), (bl[i][:300] if i < len(bl) else "(end)")


def main():
    java_dir, rust_dir = Path(sys.argv[1]), Path(sys.argv[2])
    report = open(sys.argv[3], "w", encoding="utf-8") if len(sys.argv) > 3 else None
    names = sorted({p.name for p in java_dir.glob("*.pairs")} | {p.name for p in rust_dir.glob("*.pairs")})
    keys = ("identical", "key order", "reordered", "frame of now", "differing", "missing")
    total = dict.fromkeys(keys, 0)
    for name in names:
        (j, jskip), (r, rskip) = read(java_dir / name), read(rust_dir / name)
        js, rs = first_date(j), first_date(r)
        count = dict.fromkeys(keys, 0)
        notes, absent = [], []
        for test in list(j.keys()) + [t for t in r.keys() if t not in j]:
            if test in jskip or test in rskip:
                absent.append("%s: skipped on the %s site" % (test, "Java" if test in jskip else "Rust"))
                continue
            if test not in j or test not in r:
                absent.append("%s: %d exchanges in %s alone (a test the other run skipped?)" % (
                    test, len(j.get(test, r.get(test, []))), "Java" if test in j else "Rust"))
                continue
            jp, rp = j[test], r[test]
            jt, rt = tokens_of(jp), tokens_of(rp)
            jm, rm = Masker(js, rt), Masker(rs, jt)
            ja = [jm.message(q) + "\n<<<\n" + jm.message(a) for q, a in jp]
            ra = [rm.message(q) + "\n<<<\n" + rm.message(a) for q, a in rp]
            here = dict.fromkeys(keys, 0)
            found = []
            for k in range(max(len(ja), len(ra))):
                if k >= len(ja) or k >= len(ra):
                    here["missing"] += 1
                    have = (jp if k < len(jp) else rp)[k]
                    found.append("%s #%d: only %s has %s" % (test, k + 1, "Java" if k < len(jp) else "Rust",
                                                             have[0].split(b"\r\n")[0].decode("latin-1")))
                elif ja[k] == ra[k]:
                    here["identical"] += 1
                elif unordered(ja[k]) == unordered(ra[k]):
                    here["key order"] += 1
                elif "<frame>" in ja[k] or "<frame>" in ra[k]:
                    here["frame of now"] += 1
                else:
                    here["differing"] += 1
                    a, b = first_difference(ja[k], ra[k])
                    found.append("%s #%d %s\n    java: %s\n    rust: %s" % (
                        test, k + 1, jp[k][0].split(b"\r\n")[0].decode("latin-1"), a, b))
                    if report:
                        report.write("=== %s %s #%d\n--- java\n%s\n--- rust\n%s\n\n" % (name, test, k + 1, ja[k], ra[k]))
            if (here["differing"] or here["missing"]) and len(ja) == len(ra):
                # The test's requests in an order of its JVM's: matched as many, each to one of the other run's.
                # Each masked on its own, its values numbered within it.
                def alone(start, others, q, a):
                    m = Masker(start, others)
                    return unordered(m.message(q) + "\n<<<\n" + m.message(a))

                if sorted(alone(js, rt, q, a) for q, a in jp) == sorted(alone(rs, jt, q, a) for q, a in rp):
                    here = dict.fromkeys(keys, 0)
                    here["reordered"] = len(ja)
                    found = ["%s: %d exchanges, the same taken out of order" % (test, len(ja))]
            for k in keys:
                count[k] += here[k]
            notes.extend(found)
        for k in keys:
            total[k] += count[k]
        print("%-28s " % name[: -len(".pairs")] + "  ".join("%s %d" % (k, count[k]) for k in keys))
        for n in absent + notes:
            print("  " + n)
    print("all: " + ", ".join("%s %d" % (k, total[k]) for k in keys))
    if report:
        report.close()
    return 0 if total["differing"] == 0 and total["missing"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
