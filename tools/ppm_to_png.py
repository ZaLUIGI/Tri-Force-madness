"""Convert the binary PPM screens Zakuro's boot harness saves into PNGs.

    python tools/ppm_to_png.py <file.ppm or folder> [...]
"""
import pathlib
import struct
import sys
import zlib


def read_ppm(data):
    fields, at = [], 0
    while len(fields) < 4:
        while data[at:at + 1].isspace():
            at += 1
        if data[at:at + 1] == b"#":
            at = data.index(b"\n", at)
            continue
        end = at
        while not data[end:end + 1].isspace():
            end += 1
        fields.append(data[at:end])
        at = end
    if fields[0] != b"P6" or int(fields[3]) != 255:
        raise ValueError("not an 8-bit binary PPM")
    width, height = int(fields[1]), int(fields[2])
    return width, height, data[at + 1:at + 1 + width * height * 3]


def chunk(kind, body):
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))


def write_png(path, width, height, pixels):
    rows = b"".join(b"\0" + pixels[y * width * 3:(y + 1) * width * 3] for y in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 6)) + chunk(b"IEND", b"")
    path.write_bytes(png)


def main(paths):
    for argument in paths:
        path = pathlib.Path(argument)
        for ppm in sorted(path.glob("*.ppm")) if path.is_dir() else [path]:
            width, height, pixels = read_ppm(ppm.read_bytes())
            write_png(ppm.with_suffix(".png"), width, height, pixels)
            print(ppm.with_suffix(".png"))


if __name__ == "__main__":
    main(sys.argv[1:] or sys.exit(__doc__))
