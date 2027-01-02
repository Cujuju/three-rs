#!/usr/bin/env python3
"""Writes the TIFF files `gen.mjs` runs three.js' TIFFLoader over.

    python3 tests/exchange/files/make_tiff.py    # Pillow, ImageMagick

Most are encoded by libtiff, through ImageMagick or Pillow. `pillow_*.tif` are
valid files UTIF misreads: `pillow.json` has their texels as Pillow reads them.
"""

import io
import json
import math
import os
import random
import struct
import subprocess
from pathlib import Path

from PIL import Image

FILES = Path(__file__).parent / 'tiff'
WIDTH, HEIGHT = 45, 37
SHORT, LONG = 3, 4
rng = random.Random(1)


def picture(mode='RGB', size=(WIDTH, HEIGHT)):
    width, height = size
    image = Image.new('RGBA', size)
    image.putdata([(int(127 + 120 * math.sin(x / 5 + y / 9)), x * 255 // width, y * 255 // height,
                    255 - (x + y) * 2) for y in range(height) for x in range(width)])
    return image.convert(mode)


def magick(name, *options, mode='RGB'):
    source = io.BytesIO()
    picture(mode).save(source, 'PNG')
    subprocess.run(['convert', 'png:-', '-strip', '+set', 'date:create', *options, f'tiff:{FILES / name}'],
                   input=source.getvalue(), check=True)


def tiff(name, tags, chunks, big_endian=False, tiled=False):
    """A TIFF of already encoded strips or tiles."""
    e = '>' if big_endian else '<'
    tags = {256: (SHORT, [WIDTH]), 257: (SHORT, [HEIGHT]), **tags}
    tags[324 if tiled else 273] = (LONG, [0] * len(chunks))
    tags[325 if tiled else 279] = (LONG, [len(chunk) for chunk in chunks])
    out = b''
    for final in (False, True):
        extra = b''
        at = 8 + 2 + 12 * len(tags) + 4
        entries = b''
        for tag, (kind, values) in sorted(tags.items()):
            code = {SHORT: 'H', LONG: 'I', 7: 'B'}[kind]
            data = struct.pack(f'{e}{len(values)}{code}', *values)
            entries += struct.pack(f'{e}HHI', tag, kind, len(values))
            if len(data) > 4:
                entries += struct.pack(f'{e}I', at + len(extra))
                extra += data + b'\0' * (len(data) % 2)
            else:
                entries += data.ljust(4, b'\0')
        offset = at + len(extra)
        offsets = []
        for chunk in chunks:
            offsets.append(offset)
            offset += len(chunk)
        tags[324 if tiled else 273] = (LONG, offsets)
        out = ((b'MM' if big_endian else b'II') + struct.pack(f'{e}HIH', 42, 8, len(tags)) + entries
               + b'\0' * 4 + extra + b''.join(chunks))
    (FILES / name).write_bytes(out)


def jpeg(image, **options):
    out = io.BytesIO()
    image.save(out, 'JPEG', quality=85, **options)
    return out.getvalue()


def described(bits, photometric, compression=1, samples=None, **more):
    samples = samples or len(bits)
    tags = {258: (SHORT, bits), 259: (SHORT, [compression]), 262: (SHORT, [photometric]), 277: (SHORT, [samples])}
    tags.update({int(tag[1:]): value for tag, value in more.items()})
    return tags


FILES.mkdir(exist_ok=True)

# What libtiff writes and UTIF reads.
magick('lzw.tif', '-compress', 'LZW')
magick('lzw_predictor.tif', '-compress', 'LZW', '-define', 'tiff:predictor=2', '-define', 'tiff:rows-per-strip=10')
magick('deflate_rgb16.tif', '-depth', '16', '-compress', 'Zip', '-define', 'tiff:predictor=2')
magick('deflate_rgb16_be.tif', '-depth', '16', '-compress', 'Zip', '-define', 'tiff:predictor=2',
       '-define', 'tiff:endian=msb')
magick('tiles_rgba.tif', '-compress', 'LZW', '-define', 'tiff:tile-geometry=16x32', mode='RGBA')
magick('packbits_palette.tif', '-colors', '9', '-type', 'Palette', '-compress', 'RLE')
magick('grey8.tif', '-colorspace', 'Gray', '-compress', 'None')
magick('grey16.tif', '-colorspace', 'Gray', '-depth', '16', '-compress', 'LZW')
magick('cmyk.tif', '-colorspace', 'CMYK', '-compress', 'LZW')
magick('float_rgb.tif', '-depth', '32', '-define', 'quantum:format=floating-point', '-compress', 'None')
magick('jpeg.tif', '-compress', 'JPEG', '-define', 'tiff:rows-per-strip=16')
bilevel = ['-colorspace', 'Gray', '-threshold', '45%', '-type', 'Bilevel']
magick('bilevel.tif', *bilevel, '-compress', 'None')
magick('fax4.tif', *bilevel, '-compress', 'Group4')
magick('fax4_lsb.tif', *bilevel, '-compress', 'Group4', '-define', 'tiff:fill-order=lsb')
magick('fax3.tif', *bilevel, '-compress', 'Fax')
for name, options in {'fax2.tif': {'compression': 'tiff_ccitt'},
                      'fax3_2d.tif': {'compression': 'group3', 'tiffinfo': {292: 1}}}.items():
    # Long runs, with codes of their own.
    image = Image.new('1', (3000, 24), 1)
    image.putdata([0 if (x + y * 9) % (70 * (y + 1)) < 31 * y else 255 for y in range(24) for x in range(3000)])
    image.save(FILES / name, **options)

# JPEG streams of kinds libtiff does not write.
strip = {'t278': (SHORT, [HEIGHT])}
for name, options, mode in [('jpeg_progressive.tif', {'progressive': True, 'subsampling': 2}, 'RGB'),
                            ('jpeg_422_restart.tif', {'subsampling': 1, 'restart_marker_blocks': 2}, 'RGB'),
                            ('jpeg_rgb.tif', {'keep_rgb': True}, 'RGB')]:
    photometric = 2 if 'keep_rgb' in options else 6
    tiff(name, described([8, 8, 8], photometric, 7, **strip), [jpeg(picture(mode), **options)])
tiff('old_jpeg.tif', described([8, 8, 8], 6, 6, **strip), [jpeg(picture())])

# Codecs with no writer here.
def thunder():
    """Random codes, but for differences that leave 4 bits, which UTIF spills."""
    value = 0
    while True:
        code = rng.randrange(256)
        fields = {1: [code >> 4 & 3, code >> 2 & 3, code & 3], 2: [code >> 3 & 7, code & 7]}.get(code >> 6, [])
        deltas = [0, 1, 0, -1] if code >> 6 == 1 else [0, 1, 2, 3, 0, -3, -2, -1]
        values = [value := value + deltas[field] for field in fields]
        if code >> 6 == 3:
            value = code & 15
        elif values and not all(0 <= v < 16 for v in values):
            value = values[0] - deltas[fields[0]]
            continue
        yield code


codes = thunder()
tiff('thunder.tif', described([4], 0, 32809, **strip), [bytes(next(codes) for _ in range(WIDTH * HEIGHT))])
rows = b''
for y in range(HEIGHT):
    logs = [14000 + (x * 40 + y * 13) % 2300 for x in range(WIDTH)]
    literal = bytes(log >> 8 for log in logs)
    rows += bytes([WIDTH]) + literal
    rows += bytes([WIDTH]) + bytes(log & 255 for log in logs)
    rows += bytes([126 + 30, 86, 126 + WIDTH - 30, 88]) + bytes([126 + WIDTH, 194])
tiff('logluv.tif', described([16, 16, 16], 32845, 34676, **strip), [rows], big_endian=True)
units = (WIDTH + 1) // 2
tiff('ycbcr_422.tif', {**described([8, 8, 8], 6, **strip), 530: (SHORT, [2, 1]), 256: (SHORT, [units * 2])},
     [bytes(rng.randrange(16, 240) for _ in range(units * 4 * HEIGHT)).ljust(units * 6 * HEIGHT, b'\0')])

# What UTIF misreads.
expected = []


def misread(name, converted=None):
    with Image.open(FILES / name) as image:
        rgba = (converted or image).convert('RGBA')
        expected.append({'file': name, 'width': rgba.width, 'height': rgba.height, 'data': rgba.tobytes().hex()})


grey = picture('L')
# `gen.mjs` decodes the strip with UTIF alone, as Pillow's texels round otherwise.
(FILES / 'grey.jpg').write_bytes(jpeg(grey))
tiff('jpeg_grey.tif', described([8], 1, 7, **strip), [jpeg(grey)])


def packed(bits, invert):
    rows = b''
    for y in range(HEIGHT):
        line = 0
        width = (WIDTH * bits + 7) // 8 * 8
        for x in range(WIDTH):
            value = grey.getpixel((x, y)) >> (8 - bits)
            line = line << bits | (value ^ ((1 << bits) - 1) if invert else value)
        rows += (line << (width - WIDTH * bits)).to_bytes(width // 8, 'big')
    return rows


tiff('pillow_grey4.tif', described([4], 1, **strip), [packed(4, False)])
misread('pillow_grey4.tif')
tiff('pillow_white2.tif', described([2], 0, **strip), [packed(2, True)])
misread('pillow_white2.tif')
tiff('pillow_grey_alpha.tif', described([8, 8], 1, t338=(SHORT, [2]), **strip), [picture('LA').tobytes()])
grey_only = picture('LA').getchannel(0)
misread('pillow_grey_alpha.tif', grey_only)
tiff('pillow_float_be.tif', described([32], 1, t339=(SHORT, [3]), **strip),
     [b''.join(struct.pack('>f', value / 255) for value in grey.tobytes())], big_endian=True)
misread('pillow_float_be.tif', grey)

(FILES / 'pillow.json').write_text(json.dumps(expected, indent='\t') + '\n')
