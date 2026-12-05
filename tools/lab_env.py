"""The maintainers' directories for the Python tools, as tools/lab-env.sh gives them to the shell ones: each variable from
the environment, else from the checkout's ops/paths.env, which only the maintainers' repository has.

Import it with tools/ on sys.path (the tools run with -I, which leaves their own directory off it).
"""
import os
import sys

PATHS = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'ops', 'paths.env')


def get(key):
    """KEY's value, from the environment, else ops/paths.env ($HOME expanded), else None."""
    if os.environ.get(key):
        return os.environ[key]
    if os.path.isfile(PATHS):
        with open(PATHS, encoding='utf-8') as f:
            for line in f:
                k, sep, v = line.strip().partition('=')
                if sep and k == key:
                    home = os.path.expanduser('~')
                    return v.replace('${HOME}', home).replace('$HOME', home)
    return None


def need(key):
    """KEY's value, or the tool exits saying it is not set."""
    v = get(key)
    if not v:
        sys.exit(f'{os.path.basename(sys.argv[0])}: set {key} (a directory; the maintainers\' is in ops/paths.env)')
    return v
