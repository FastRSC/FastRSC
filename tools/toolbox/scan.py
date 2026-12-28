#!/usr/bin/env python3
"""Scans the toolbox image's unpacked file system before a push: exit 0 when clean, 1 with each finding listed.

    TOOLBOX_SCAN_NAMES=REGEX python3 -I tools/toolbox/scan.py ROOTFS

Every file is read, binaries too, for:
- private keys: a PEM private key block with its body, an age identity (AGE-SECRET-KEY-1 and its 58 characters), an
  OpenSSH key's body; a parser's bare "-----BEGIN ... PRIVATE KEY-----" constant is not one;
- tokens: GitHub's (classic, fine-grained, app and OAuth), AWS key ids, Slack's, GitLab's, Anthropic's;
- credential files by name: .ssh, .netrc, .git-credentials, .npmrc, .pypirc, gh's hosts.yml, docker's config.json, id_*,
  .env, *.age, and the walker's .lbl, .paid and .sitelist;
- the maintainers' names and paths (their hosts, data root, accounts and home), TOOLBOX_SCAN_NAMES's regular expression,
  which stays private: the workflow's from a secret of the same name, a maintainer's from their checkout (build.sh);
- anything in a home directory but Ubuntu's skeleton.
The publishers' own test keys (Go's crypto tests, age's binaries, Ubuntu's GnuTLS) are listed apart, as allowed.
"""
import os
import re
import sys

KEYS = re.compile(
    rb'-----BEGIN [A-Z ]*PRIVATE KEY( BLOCK)?-----\r?\n(?:[A-Za-z0-9+/=: -]*\r?\n)*?[A-Za-z0-9+/=]{40,}'
    rb'|AGE-SECRET-KEY-1[02-9AC-HJ-NP-Z]{58}'
    rb'|b3BlbnNzaC1rZXktdjE[A-Za-z0-9+/=]{40,}')
TOKENS = re.compile(
    rb'\bgh[pousr]_[A-Za-z0-9]{36}\b|\bgithub_pat_[A-Za-z0-9_]{60,}'
    rb'|\bAKIA(?=[A-Z2-7]*[2-7])[A-Z2-7]{16}\b'
    rb'|\bxox[abpr]-[0-9]{6,}-[0-9A-Za-z-]{10,}|\bglpat-[0-9A-Za-z_-]{20}\b|\bsk-ant-[a-z]{3,}[0-9]{2}-[0-9A-Za-z_-]{40,}')
NAMES = re.compile(r'^(\.ssh|\.netrc|\.git-credentials|\.npmrc|\.pypirc|hosts\.yml|id_(rsa|dsa|ecdsa|ed25519)(\.pub)?'
                   r'|\.env|.*\.age|.*\.lbl|.*\.paid|.*\.sitelist)$')
# Go's crypto tests' keys; age's built-in test identity in its binaries; GnuTLS's self-test key in Ubuntu's library.
PUBLISHERS = re.compile(r'^(opt/toolbox/go/src/crypto/|opt/toolbox/age/age(-keygen)?$|usr/lib/x86_64-linux-gnu/libgnutls\.so\.)')
SKELETON = {'root/.bashrc', 'root/.profile', 'home/ubuntu/.bashrc', 'home/ubuntu/.profile', 'home/ubuntu/.bash_logout'}
BLOCK = 8 << 20
OVERLAP = 4096


def search(path, rule):
    """Whether the file holds a match of the rule, read in overlapping blocks."""
    with open(path, 'rb') as f:
        tail = b''
        while True:
            block = f.read(BLOCK)
            if not block:
                return False
            if rule.search(tail + block):
                return True
            tail = block[-OVERLAP:]


def main():
    root = sys.argv[1].rstrip('/')
    pattern = os.environ.get('TOOLBOX_SCAN_NAMES', '').strip()
    if not pattern:
        print('scan: TOOLBOX_SCAN_NAMES is not set (the maintainers\' names and paths)')
        return 2
    lab = re.compile(pattern.encode())

    def shown(rel):
        """The path as printed: withheld when it names the maintainers, for the workflow's log is public."""
        return '(a path that names the maintainers)' if lab.search(rel.encode()) else rel
    findings, allowed, files = [], [], 0
    for d, dirs, names in os.walk(root):
        for n in dirs + names:
            p = os.path.join(d, n)
            rel = os.path.relpath(p, root)
            if NAMES.match(n) or (n == 'config.json' and d.endswith('/.docker')):
                findings.append(f'credential file: {shown(rel)}')
            if rel.split('/')[0] in ('root', 'home') and rel.count('/') >= 1 and rel not in SKELETON \
                    and rel != 'home/ubuntu':
                findings.append(f'in a home directory: {shown(rel)}')
        for n in names:
            p = os.path.join(d, n)
            if os.path.islink(p) or not os.path.isfile(p):
                continue
            files += 1
            rel = os.path.relpath(p, root)
            if search(p, KEYS):
                (allowed if PUBLISHERS.match(rel) else findings).append(f'private key: {shown(rel)}')
            if search(p, TOKENS):
                findings.append(f'token: {shown(rel)}')
            if search(p, lab):
                findings.append(f"the maintainers' names: {shown(rel)}")
    for a in allowed:
        print(f'allowed (a publisher\'s test key): {a}')
    for f in findings:
        print(f)
    print(f'scanned {files} files: {len(findings)} finding(s), {len(allowed)} publishers\' test keys')
    return 1 if findings else 0


if __name__ == '__main__':
    sys.exit(main())
