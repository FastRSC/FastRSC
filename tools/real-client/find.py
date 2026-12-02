"""Where a colour is in a window screenshot, for clicking moving targets (docs/real-client.md).

    python3 -I find.py <shot.png> <x0> <y0> <x1> <y1> <r>,<g>,<b> <tolerance> [scale]

Looks in the box (x0, y0)-(x1, y1), in game coordinates (the 512x346 canvas), for pixels within <tolerance> of the
colour in every channel, groups them into 8x8-pixel cells, and prints the centre of the largest 8-connected group of
cells in game coordinates, or nothing when no pixel matches.
"""
import sys

from PIL import Image


def main():
    path, x0, y0, x1, y1, rgb, tol = sys.argv[1:8]
    scale = int(sys.argv[8]) if len(sys.argv) > 8 else 2
    x0, y0, x1, y1, tol = (int(v) for v in (x0, y0, x1, y1, tol))
    want = [int(v) for v in rgb.split(',')]
    img = Image.open(path).convert('RGB')
    px = img.load()
    cells = {}
    for y in range(y0 * scale, min(y1 * scale, img.height)):
        for x in range(x0 * scale, min(x1 * scale, img.width)):
            p = px[x, y]
            if all(abs(p[i] - want[i]) <= tol for i in range(3)):
                cells.setdefault((x // 8, y // 8), []).append((x, y))
    seen = set()
    best = []
    for c in cells:
        if c in seen:
            continue
        group = []
        stack = [c]
        seen.add(c)
        while stack:
            cx, cy = stack.pop()
            group.extend(cells[(cx, cy)])
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    n = (cx + dx, cy + dy)
                    if n in cells and n not in seen:
                        seen.add(n)
                        stack.append(n)
        if len(group) > len(best):
            best = group
    if best:
        print(sum(p[0] for p in best) // len(best) // scale, sum(p[1] for p in best) // len(best) // scale, len(best))


main()
