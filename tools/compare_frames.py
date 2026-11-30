"""Compare des captures MAME aux trames émulées.

Usage : python tools/compare_frames.py <dossier MAME> <dossier émulé> [--window 5]

Chaque capture f%06d.png est comparée à la trame émulée de même numéro, puis on cherche la trame la
plus proche à plus ou moins `window` trames. Les images des différences vont dans target/diff/.
"""
import argparse
import pathlib
import sys

from PIL import Image, ImageChops


def load(path):
    return Image.open(path).convert("RGB")


def percent_different(a, b):
    if a.size != b.size:
        sys.exit(f"tailles différentes : {a.size} et {b.size}")
    bands = ImageChops.difference(a, b).split()
    largest = ImageChops.lighter(ImageChops.lighter(bands[0], bands[1]), bands[2])
    same = largest.histogram()[0]
    total = a.size[0] * a.size[1]
    return 100.0 * (total - same) / total


def diff_image(a, b):
    """MAME, émulateur, différences en rouge sur fond assombri."""
    delta = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v else 0)
    marked = a.point(lambda v: v // 3)
    marked.paste((255, 0, 0), mask=delta)
    sheet = Image.new("RGB", (a.width * 3 + 8, a.height), (255, 255, 255))
    for i, image in enumerate((a, b, marked)):
        sheet.paste(image, (i * (a.width + 4), 0))
    return sheet


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("reference", type=pathlib.Path)
    parser.add_argument("emulated", type=pathlib.Path)
    parser.add_argument("--window", type=int, default=5)
    args = parser.parse_args()
    folder = args.emulated
    if not any(folder.glob("f*.png")):
        folder = folder.with_name(folder.name + "_dump")
    references = sorted(args.reference.glob("f*.png"))
    if not references:
        sys.exit(f"aucune capture dans {args.reference}")
    out = pathlib.Path("target/diff") / args.reference.name
    out.mkdir(parents=True, exist_ok=True)
    print(f"{'trame':>6} {'même numéro':>12} {'meilleure':>10} {'écart':>9}")
    for path in references:
        frame = int(path.stem[1:])
        reference = load(path)
        results = {}
        for offset in range(-args.window, args.window + 1):
            candidate = folder / f"f{frame + offset:06d}.png"
            if candidate.exists():
                results[offset] = percent_different(reference, load(candidate))
        if not results:
            print(f"{frame:>6} {'absente':>12}")
            continue
        best = min(results, key=lambda o: (results[o], abs(o)))
        same = f"{results[0]:.2f} %" if 0 in results else "absente"
        print(f"{frame:>6} {same:>12} {best:>+10d} {results[best]:>8.2f} %")
        shown = load(folder / f"f{frame + best:06d}.png")
        diff_image(reference, shown).save(out / path.name)


if __name__ == "__main__":
    main()
