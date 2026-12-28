#!/usr/bin/env python3
"""Compare two films of one page, frame by frame.

    python3 tools/film_diff.py <three.js film dir> <three-rs film dir>

The directories hold frame_NNNN.png, as tools/film.mjs and `viewer --film`
write them. Prints one tab-separated row: frames compared, then the share of
pixels (%) whose largest channel difference is over 8 at frame 0, on average
and at the worst frame, the worst frame's index, and how much each film itself
moved between its first and last frame, which shows a page frozen on one side.

Needs numpy and Pillow.
"""
import os
import sys

import numpy as np
from PIL import Image


def load(path):
    return np.asarray(Image.open(path).convert("RGB")).astype(np.int16)


def diff(a, b):
    if a.shape != b.shape:
        return float("nan")
    return float((np.abs(a - b).max(axis=2) > 8).mean() * 100)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    js, rs = sys.argv[1:]
    names = sorted(set(os.listdir(js)) & set(os.listdir(rs)))
    names = [n for n in names if n.startswith("frame_") and n.endswith(".png")]
    if not names:
        sys.exit("no frame_NNNN.png common to both directories")
    ds = np.array([diff(load(f"{js}/{n}"), load(f"{rs}/{n}")) for n in names])
    moved = [diff(load(f"{d}/{names[0]}"), load(f"{d}/{names[-1]}")) for d in (js, rs)]
    print("frames\tf0\tmean\tmax\tworst_frame\tmoved_js\tmoved_rs")
    print(
        f"{len(names)}\t{ds[0]:.2f}\t{np.nanmean(ds):.2f}\t{np.nanmax(ds):.2f}"
        f"\t{int(np.nanargmax(ds))}\t{moved[0]:.2f}\t{moved[1]:.2f}"
    )


if __name__ == "__main__":
    main()
