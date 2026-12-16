"""Draw the program's icon, three overlapping circles in red, green and blue on a
dark rounded square, into crates/tfh/assets/icon.ico at 16, 32, 48 and 256 pixels,
and into crates/tfh/assets/icon-1024.png for the picture on Discord.

    python tools/make_icon.py
"""
import pathlib
import struct
import zlib

SIZES = [16, 32, 48, 256]
OUT = pathlib.Path(__file__).resolve().parent.parent / "crates" / "tfh" / "assets" / "icon.ico"
# Discord's Rich Presence art takes 512 pixels at least, 1024 looks best
BIG = 1024
BIG_OUT = OUT.with_name(f"icon-{BIG}.png")
BACKGROUND = (32, 34, 43)
# left, right, then the middle one on top so the mark stays symmetric
CIRCLES = [(0.29, (232, 72, 80)), (0.71, (70, 136, 232)), (0.50, (76, 190, 100))]
SAMPLES = 8


def rounded_square(x, y, size):
    radius = size * 0.22
    dx = max(abs(x - size / 2) - (size / 2 - radius), 0)
    dy = max(abs(y - size / 2) - (size / 2 - radius), 0)
    return dx * dx + dy * dy <= radius * radius


def colour_at(x, y, size):
    if not rounded_square(x, y, size):
        return None
    colour = BACKGROUND
    radius = size * 0.22
    # at least a pixel of background between the circles, or the small sizes blur into one blob
    gap = max(size * 0.035, 1.0)
    for centre, fill in CIRCLES:
        distance = ((x - centre * size) ** 2 + (y - size / 2) ** 2) ** 0.5
        if distance <= radius:
            colour = fill
        elif distance <= radius + gap:
            colour = BACKGROUND
    return colour


def draw(size, samples=SAMPLES):
    pixels = bytearray()
    for py in range(size):
        for px in range(size):
            total, alpha = [0, 0, 0], 0
            for sy in range(samples):
                for sx in range(samples):
                    colour = colour_at(px + (sx + 0.5) / samples, py + (sy + 0.5) / samples, size)
                    if colour:
                        total = [t + c for t, c in zip(total, colour)]
                        alpha += 1
            if alpha:
                pixels += bytes([t // alpha for t in total]) + bytes([alpha * 255 // samples ** 2])
            else:
                pixels += b"\0\0\0\0"
    return pixels


def chunk(kind, body):
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))


def png(size, pixels):
    rows = b"".join(b"\0" + pixels[y * size * 4:(y + 1) * size * 4] for y in range(size))
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


def ico(images):
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = len(header) + 16 * len(images)
    entries, data = b"", b""
    for size, image in images:
        # a size of 256 doesn't fit the byte, ICO writes it as 0
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(image), offset + len(data))
        data += image
    return header + entries + data


def main():
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(ico([(size, png(size, draw(size))) for size in SIZES]))
    print(OUT)
    # at this size an edge pixel needs fewer samples to look smooth, and the full count takes minutes
    BIG_OUT.write_bytes(png(BIG, draw(BIG, samples=3)))
    print(BIG_OUT)


if __name__ == "__main__":
    main()
