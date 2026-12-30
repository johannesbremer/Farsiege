"""Convert supplied pre-flattening Java Anvil maps into Farsiege terrain."""
from pathlib import Path
import struct
import sys
import zlib


class Nbt:
    def __init__(self, data):
        self.data = data
        self.offset = 0

    def read(self, length):
        start = self.offset
        self.offset += length
        return self.data[start:self.offset]

    def integer(self, size):
        return int.from_bytes(self.read(size), "big")

    def value(self, tag):
        if tag in (1, 2, 3, 4, 5, 6):
            return self.integer((1, 2, 4, 8, 4, 8)[tag - 1])
        if tag in (7, 11, 12):
            return self.read(self.integer(4) * {7: 1, 11: 4, 12: 8}[tag])
        if tag == 8:
            return self.read(self.integer(2))
        if tag == 9:
            kind = self.integer(1)
            return [self.value(kind) for _ in range(self.integer(4))]
        if tag == 10:
            result = {}
            while kind := self.integer(1):
                key = self.value(8)
                result[key] = self.value(kind)
            return result
        raise ValueError(f"Unknown NBT tag {tag}")


def blocks(folder, xmin, xmax, zmin, zmax):
    for path in sorted((folder / "region").glob("r.*.*.mca")):
        _, rx, rz, _ = path.name.split(".")
        with path.open("rb") as region:
            header = region.read(4096)
            for i, (entry,) in enumerate(struct.iter_unpack(">I", header)):
                x0 = (int(rx)*32 + i%32)*16
                z0 = (int(rz)*32 + i//32)*16
                if not entry or x0+15 < xmin or x0 > xmax or z0+15 < zmin or z0 > zmax:
                    continue
                region.seek((entry >> 8)*4096)
                length, codec = struct.unpack(">IB", region.read(5))
                if codec not in (1, 2):
                    raise ValueError(f"Unsupported compression in {path}")
                nbt = Nbt(zlib.decompress(region.read(length-1), 47))
                if nbt.integer(1) != 10:
                    raise ValueError("Expected root compound")
                nbt.value(8)
                level = nbt.value(10)[b"Level"]
                for section in level.get(b"Sections", []):
                    base = section[b"Y"]*16
                    data = section[b"Data"]
                    for n, block in enumerate(section[b"Blocks"]):
                        if not block:
                            continue
                        x, z = x0+n%16, z0+n//16%16
                        if xmin <= x <= xmax and zmin <= z <= zmax:
                            yield x, base+n//256, z, block, (data[n//2] >> (4*(n%2))) & 15


# Entry order is shared with map/imported.rs. A run occupies two bytes, with
# five bits for the material and eleven for a length minus one.
PALETTE = ("Air Basalt Stone Turf Soil Tile Beam Copper Plank Tide Flare Water "
           "Bark Leaf Bloom Lamp East West South North LadderE LadderW LadderS LadderN "
           "Iron Glass Marble Slate Patina Cedar Fluted Brick").split()
MATERIALS = {
    "Basalt": [7, 49, 112],
    "Stone": [1, 13, 82],
    "Slate": [4, 16],
    "Brick": [45, 98],
    "Glass": [20, 95, 102, 160],
    "Iron": [42],
    "Fluted": [155],
    "Marble": [43, 44, 121, 206],
    "Patina": [101, 167],
    "Turf": [2, 110],
    "Soil": [3, 88],
    "Beam": [33, 85, 107, 158, 202],
    "Copper": [11, 22, 41, 54, 58, 96, 116, 133, 152, 165, 201, 204, 205],
    "Plank": [5, 125, 126],
    "Water": [9],
    "Bark": [17],
    "Leaf": [18, 83],
    "Bloom": [39, 40, 100],
    "Lamp": [76, 89, 138, 169, 198],
    # Invisible boundaries, thin decor and game-specific mechanisms.
    "Air": [30, 31, 55, 68, 70, 106, 140, 143, 144, 166, 176],
}
BY_ID = {block: material for material, ids in MATERIALS.items() for block in ids}


def material(block, data, x):
    if block in (43, 44) and data & 7 == 5:
        return "Brick"
    if block in (5, 125, 126) and data & 7 == 0:
        return "Cedar"
    if block in (35, 159):
        if data in (11, 14):
            return "Tide" if x < 0 else "Flare"
        return "Slate" if data == 15 else "Patina"
    if block in (53, 67, 109, 134, 156, 203):
        if data & 4:
            return "Plank" if block in (53, 134) else "Brick"
        return ("South", "North", "East", "West")[data & 3]
    if block == 65:
        # Legacy ladders store the outward normal. Farsiege stores the wall.
        return ("LadderE", "LadderW", "LadderS", "LadderN")[data - 2]
    return BY_ID[block]


# World name, arena, source crop, destination half-widths, vertical offset.
WORLDS = [
    ("mushroom_gorge", "highlands", (-102, 13, -149, 145), 152, 64, 0),
    ("race_for_victory_3", "summit", (-105, 105, -195, 195), 200, 104, 2),
]


def convert(root, source, arena, box, sx, sz, dy):
    from itertools import groupby

    cells = bytearray(4*sx*sz*80)
    for x, y, z, block, data in blocks(root / source, *box):
        if arena == "highlands":
            # Spectator hut above the north edge of the central gap.
            if -103 <= x <= -90 and 48 <= y <= 59 and -9 <= z <= 3:
                continue
            x, z = z + 3, x + 44
        elif arena == "summit":
            # Detached observer deck beside the two rings.
            if 37 <= x <= 52 and 6 <= y <= 10 and -8 <= z <= 8:
                continue
            x, z = z, x
            # Clear the portal forts and floating lava rings up to the outer islands.
            if (abs(x) - 91)**2 + z*z < 39**2:
                continue
        name = material(block, data, x)
        if name == "Air":
            continue
        assert -sx <= x < sx and -sz <= z < sz and 0 <= y + dy < 80
        cells[((y+dy)*2*sz + z+sz)*2*sx + x+sx] = PALETTE.index(name)
    output = bytearray()
    for code, group in groupby(cells.rstrip(b"\0")):
        length = sum(1 for _ in group)
        while length:
            count = min(length, 2048)
            output.extend(struct.pack("<H", (count-1)*32 + code))
            length -= count
    if not output:
        raise ValueError(f"No blocks found for {source}")
    path = Path(__file__).resolve().parents[1] / "crates/arena/src/map" / (arena + ".rle")
    path.write_bytes(output)
    print(f"{arena}: {len(cells)-cells.count(0)} cells, {len(output)} bytes")


if __name__ == "__main__":
    for world in WORLDS:
        convert(Path(sys.argv[1]), *world)
