"""gates.py: the enclosing conditions of every line of a Java source, and a three-valued evaluation of them against a
conf's flags (config().X) and an ordinary player's rank (isAdmin() and the rest false). An if whose body ends in a
return, break or continue at its own depth is an early return: the lines after it in its block run under its negation.
A header or statement after switch labels keeps its condition."""
import re

STAFF = re.compile(r"\b(isAdmin|isMod|isDev|isEvent|isSuperMod|isPlayerMod|hasElevatedPriveledges|isOwner|isDeveloper|isModerator|isStaff)\s*\(\s*\)")
FLAG = re.compile(r"^(?:[\w.]*?(?:config|getConfig)\(\)\s*\.\s*)([A-Z][A-Z0-9_]+)$")
LABELS = re.compile(r"^(?:(?:case\s+[^:]+?|default)\s*:(?!:)\s*)+")
FLAG_ANY = re.compile(r"(?:config|getConfig)\(\)\s*\.\s*([A-Z][A-Z0-9_]+)")


def strip(src):
    """Source with comments removed and string/char literal contents kept but for the characters the
    condition parser reads (each such character becomes _), line breaks kept."""
    out, i, n = [], 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            i = j
        elif src.startswith("/*", i):
            j = src.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append("".join(ch if ch == "\n" else " " for ch in src[i:j]))
            i = j
        elif c in "\"'":
            j = i + 1
            while j < n and src[j] != c:
                j += 2 if src[j] == "\\" else 1
            body = src[i + 1:min(j, n)]
            out.append(c + re.sub(r"[^A-Za-z0-9_ .,-]", "_", body) + c)
            i = j + 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def blocks(src):
    """For each 1-based line, the conditions of the blocks open at its start, as (text, kind, line, chain):
    kind 'if' (text its condition), 'else' (text the condition it is the else of), 'guard' (text the condition
    of an early return before it in its block, which must be false here), 'method' or 'other'."""
    s = strip(src)
    lines_at = {1: []}
    stack = []      # (text, kind, line, chain, body_start)
    guards = {}     # depth -> [conditions of early returns met so far in that block]
    last_if = {}    # depth -> chain condition of the last if (or else-if) closed at that depth
    line, i, n, seg_start = 1, 0, len(s), 0

    def snapshot():
        out = [h[:4] for h in stack]
        for d in range(len(stack) + 1):
            for g in guards.get(d, []):
                out.append((g, "guard", 0, None))
        return out

    while i < n:
        c = s[i]
        if c == "\n":
            line += 1
            lines_at[line] = snapshot()
        elif c == "{":
            raw = s[seg_start:i].strip()
            header = LABELS.sub("", raw.replace("\n", " "))
            depth = len(stack)
            if LABELS.match(raw):
                guards.pop(depth, None)
                last_if.pop(depth, None)
            m = re.match(r"^(else\s+)?if\s*\((.*)\)\s*$", header, re.S)
            if m:
                cond = m.group(2)
                if m.group(1):
                    prev = last_if.get(depth)
                    stack.append((f"({cond}) && !({prev})" if prev else cond, "if", line,
                                  f"({prev}) || ({cond})" if prev else cond, i + 1))
                else:
                    stack.append((cond, "if", line, cond, i + 1))
            elif re.match(r"^else$", header):
                stack.append((last_if.get(depth) or "", "else", line, None, i + 1))
            elif (re.search(r"\b\w+\s*\(.*\)\s*(throws [\w., ]+)?$", header)
                  and not re.match(r"^(for|while|switch|catch|synchronized|try|do|new)\b", header)
                  and not re.search(r"(->|=|\bnew\b)", header)):
                stack.append((header, "method", line, None, i + 1))
            else:
                stack.append((header, "other", line, None, i + 1))
            seg_start = i + 1
        elif c == "}":
            if stack:
                h = stack.pop()
                depth = len(stack)
                guards.pop(depth + 1, None)
                if h[1] == "if":
                    last_if[depth] = h[3]
                    body = s[h[4]:i].strip()
                    if "{" not in body and re.search(r"(?:^|;)\s*(return\b[^;{}]*|break|continue);$", body):
                        guards.setdefault(depth, []).append(h[0])
                    else:
                        # An if whose body holds blocks of its own and still ends in a return at its own depth is a
                        # guard too.
                        m = re.search(r"(?:^|[;{}])\s*(return\b[^;{}]*|break|continue);$", body)
                        if m and body[:m.start() + 1].count("{") == body[:m.start() + 1].count("}"):
                            guards.setdefault(depth, []).append(h[0])
                else:
                    last_if.pop(depth, None)
            seg_start = i + 1
        elif c == ";":
            raw = s[seg_start:i + 1].strip()
            seg = LABELS.sub("", raw.replace("\n", " "))
            if LABELS.match(raw):
                guards.pop(len(stack), None)
            m = re.match(r"^(?:\}\s*)?if\s*\((.*)\)\s*(return\b[^;]*|break|continue);$", seg, re.S)
            if m and matching(seg, seg.index("(")) == seg.index("(") + len(m.group(1)) + 1:
                guards.setdefault(len(stack), []).append(m.group(1))
            seg_start = i + 1
            last_if.pop(len(stack), None)
        i += 1
    return lines_at


def split_top(s, op):
    parts, depth, cur, i = [], 0, [], 0
    while i < len(s):
        ch = s[i]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        if depth == 0 and s.startswith(op, i):
            parts.append("".join(cur))
            cur = []
            i += len(op)
            continue
        cur.append(ch)
        i += 1
    parts.append("".join(cur))
    return parts


def matching(s, i):
    depth = 0
    for j in range(i, len(s)):
        if s[j] == "(":
            depth += 1
        elif s[j] == ")":
            depth -= 1
            if depth == 0:
                return j
    return -1


def ev(s, flags, staff):
    """Kleene value (True, False, None) of a Java condition: flags maps names to bools; staff False means an
    ordinary player (the rank tests false), None leaves them unknown."""
    s = s.strip()
    if not s:
        return None
    if "?" in s and len(split_top(s, "?")) > 1:
        return None
    ors = split_top(s, "||")
    if len(ors) > 1:
        vals = [ev(p, flags, staff) for p in ors]
        return True if True in vals else (False if all(v is False for v in vals) else None)
    ands = split_top(s, "&&")
    if len(ands) > 1:
        vals = [ev(p, flags, staff) for p in ands]
        return False if False in vals else (True if all(v is True for v in vals) else None)
    if s.startswith("!") and not s.startswith("!="):
        v = ev(s[1:], flags, staff)
        return None if v is None else not v
    if s.startswith("(") and matching(s, 0) == len(s) - 1:
        return ev(s[1:-1], flags, staff)
    m = FLAG.match(s.replace(" ", ""))
    if m:
        v = flags.get(m.group(1))
        return v if isinstance(v, bool) else None
    if staff is False and STAFF.fullmatch(re.sub(r"^[\w.()]*?\.", "", s.replace(" ", ""))) is not None:
        return False
    if staff is False and re.fullmatch(r"[\w.()]*\.(isAdmin|isMod|isDev|isEvent|isSuperMod|isPlayerMod|hasElevatedPriveledges)\(\)", s.replace(" ", "")):
        return False
    return None


def cond_of(h):
    """The condition under which a line under the header runs: an if's own; an else's or a guard's negation."""
    text, kind = h[0], h[1]
    if kind == "if":
        return text
    if kind in ("else", "guard"):
        return f"!({text})" if text else ""
    return ""
