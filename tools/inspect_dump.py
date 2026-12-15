"""Print facts about a decrypted 3DS .cci/.3ds dump: partitions, IDs, encryption,
code layout, code modules in the RomFS, and networking library markers in the code.

Reads the dump without changing it and prints names, sizes and counts only.

    python tools/inspect_dump.py <dump.cci>
"""
import mmap
import re
import struct
import sys

MEDIA_UNIT = 0x200
PARTITION_NAMES = {0: "game", 1: "manual", 2: "download play child", 6: "new3ds update", 7: "system update"}
MARKERS = [b"nn::pia", b"nn::nex", b"nwm::UDS", b"NN_PIA_SESSION_MAX_SILENCE_TIME"]


def partitions(view):
    for index in range(8):
        offset, size = struct.unpack_from("<II", view, 0x120 + index * 8)
        if size:
            yield index, offset * MEDIA_UNIT, size * MEDIA_UNIT


def ncch_header(view, base):
    if view[base + 0x100:base + 0x104] != b"NCCH":
        return None
    exefs_offset = struct.unpack_from("<I", view, base + 0x1A0)[0]
    romfs_offset, romfs_size = struct.unpack_from("<II", view, base + 0x1B0)
    return {
        "program_id": struct.unpack_from("<Q", view, base + 0x118)[0],
        "product_code": view[base + 0x150:base + 0x160].split(b"\0")[0].decode("ascii", "replace"),
        # flags[7] bit 2 is NoCrypto
        "decrypted": bool(view[base + 0x18F] & 0x4),
        "exefs": base + exefs_offset * MEDIA_UNIT,
        "romfs": base + romfs_offset * MEDIA_UNIT,
        "romfs_size": romfs_size * MEDIA_UNIT,
    }


def exefs_file(view, exefs, wanted):
    for i in range(10):
        name, offset, size = struct.unpack_from("<8sII", view, exefs + i * 16)
        if name.split(b"\0")[0] == wanted:
            return exefs + 0x200 + offset, size
    return None


def romfs_files(view, romfs):
    """(name, size) for every file in an IVFC RomFS."""
    if view[romfs:romfs + 4] != b"IVFC":
        return
    master_hash_size = struct.unpack_from("<I", view, romfs + 0x8)[0]
    block = 1 << struct.unpack_from("<I", view, romfs + 0x4C)[0]
    level3 = romfs + ((0x60 + master_hash_size + block - 1) // block) * block
    header = struct.unpack_from("<10I", view, level3)
    meta, meta_end = level3 + header[7], level3 + header[7] + header[8]
    while meta < meta_end:
        _, _, _, size, _, name_length = struct.unpack_from("<IIQQII", view, meta)
        yield view[meta + 0x20:meta + 0x20 + name_length].decode("utf-16-le", "replace"), size
        meta += 0x20 + ((name_length + 3) & ~3)


def describe_game(view, info):
    print(f"  decrypted      {info['decrypted']}")
    if not info["decrypted"]:
        print("  the dump is encrypted; decrypt it before recompiling")
        return
    code = exefs_file(view, info["exefs"], b".code")
    if code:
        print(f"  .code          {code[1]:,} bytes")
    files = list(romfs_files(view, info["romfs"]))
    modules = [(name, size) for name, size in files if name.lower().endswith((".cro", ".crs", ".crr"))]
    print(f"  romfs          {info['romfs_size']:,} bytes, {len(files)} files, {len(modules)} code modules")
    for name, size in sorted(modules):
        print(f"    {name:<40} {size:,} bytes")
    if code:
        data = view[code[0]:code[0] + code[1]]
        print("  markers in .code")
        for marker in MARKERS:
            print(f"    {marker.decode():<34} {len(re.findall(re.escape(marker), data))}")


def main(path):
    with open(path, "rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as view:
        if view[0x100:0x104] != b"NCSD":
            sys.exit("not a .cci/.3ds image (no NCSD header)")
        print(f"title id         {struct.unpack_from('<Q', view, 0x108)[0]:016X}")
        for index, base, size in partitions(view):
            info = ncch_header(view, base)
            print(f"partition {index} ({PARTITION_NAMES.get(index, '?')}), {size:,} bytes")
            if not info:
                continue
            print(f"  product code   {info['product_code']}")
            if index == 0:
                describe_game(view, info)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
