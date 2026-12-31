"""Draws all pictures and fonts of the project from the files in `art`: python tools/art.py
Needs Chrome or Edge, and `pip install pillow numpy fonttools brotli`. The results are in the repository."""
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ART, ADDON, ICONS, UI, SITE = ROOT / "art", ROOT / "addon/GnomeDS/Art", ROOT / "desktop/src-tauri/icons", ROOT / "desktop/ui", ROOT / "site"
MARKS = {"Mark.blp": ("em", 128), "Map.blp": ("map", 128), "Round.blp": ("round", 64), "Arrow.blp": ("arrow", 64), "Grip.blp": ("grip", 64),
         "Key.blp": ("key", 64), "Pill.blp": ("pill", 64), "Upright.blp": ("upright", 128), "Wide.blp": ("wide", 128)}
FOLD = (840 / (256 / 0.61), [(81.83, 22.55, 256, 192), (81.83, 278.55, 256, 192)], 8.4)    # pixels in a unit, screens in units as in Device.lua, their corners
SINGLE = {"Upright": (1024, (2, [(34, 30, 256, 230.4)], 8.75)), "Wide": (512, (2, [(106, 26, 256, 192)], 8.75))}    # height of the picture
BROWSERS = [Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")]


def shoot(page, width, height, temp):
    """One page as an RGBA array, 0 to 1, colors multiplied by alpha"""
    name = temp / (page.replace("#", "-") + f"-{width}.png")
    file, _, part = page.partition("#")
    zoom = max(1, 512 // width) if file == "marks.html" else 1    # the browser has a smallest window
    subprocess.run([next(b for b in BROWSERS if b.exists()), "--headless=new", "--disable-gpu", f"--user-data-dir={temp / (name.stem + '-user')}", "--hide-scrollbars",
                    "--default-background-color=00000000", f"--window-size={width * zoom},{height * zoom}", f"--screenshot={name}",
                    (ART / file).as_uri() + "#" + part], check=True, capture_output=True)
    picture = np.asarray(Image.open(name).convert("RGBA"), dtype=np.float64)[: height * zoom, : width * zoom] / 255
    picture[..., :3] *= picture[..., 3:]
    if picture.shape[:2] != (height * zoom, width * zoom):
        sys.exit(f"{page} has a strange size: {picture.shape}")
    return picture.reshape(height, zoom, width, zoom, 4).mean((1, 3))


def straight(picture):
    """Colors no longer multiplied by alpha, 0 to 255"""
    out = picture.copy()
    out[..., :3] = np.where(picture[..., 3:] > 0, picture[..., :3] / np.maximum(picture[..., 3:], 1e-6), 0)
    return np.clip(np.rint(out * 255), 0, 255).astype(np.uint8)


def dxt5(picture):
    """picture: RGBA, colors multiplied by alpha"""
    height, width, _ = picture.shape
    if height < 4 or width < 4:
        picture = np.pad(picture, ((0, max(0, 4 - height)), (0, max(0, 4 - width)), (0, 0)), mode="edge")
        height, width, _ = picture.shape
    blocks = straight(picture).astype(np.float64).reshape(height // 4, 4, width // 4, 4, 4).transpose(0, 2, 1, 3, 4).reshape(-1, 16, 4)
    alpha, color = blocks[..., 3], blocks[..., :3]
    a0, a1 = alpha.max(1), alpha.min(1)
    steps = np.stack([a0, a1] + [((7 - i) * a0 + i * a1) / 7 for i in range(1, 7)], 1)    # a0 > a1; if equal, index 0 is right anyway
    index = np.abs(alpha[:, :, None] - steps[:, None, :]).argmin(2).astype(np.uint64)
    bits = sum(index[:, i] << np.uint64(3 * i) for i in range(16))
    # Colors: the two ends lie on the line through what can be seen in the block.
    weight = alpha + 1e-3
    middle = (color * weight[..., None]).sum(1) / weight.sum(1)[:, None]
    off = color - middle[:, None]
    spread = np.einsum("bi,bij,bik->bjk", weight, off, off)
    line = np.linalg.eigh(spread)[1][:, :, 2]
    along = np.einsum("bij,bj->bi", off, line)
    seen = alpha > 8
    high = np.where(seen, along, -1e9).max(1)
    low = np.where(seen, along, 1e9).min(1)
    high, low = np.where(seen.any(1), high, 0), np.where(seen.any(1), low, 0)

    def pack(c):
        c = np.clip(c, 0, 255)
        r, g, b = np.rint(c[:, 0] / 255 * 31), np.rint(c[:, 1] / 255 * 63), np.rint(c[:, 2] / 255 * 31)
        return (r.astype(np.uint32) << 11) | (g.astype(np.uint32) << 5) | b.astype(np.uint32)

    def unpack(c):
        return np.stack([(c >> 11) / 31 * 255, (c >> 5 & 63) / 63 * 255, (c & 31) / 31 * 255], 1)

    c0, c1 = pack(middle + line * high[:, None]), pack(middle + line * low[:, None])
    c0, c1 = np.maximum(c0, c1), np.minimum(c0, c1)
    u0, u1 = unpack(c0), unpack(c1)
    colors = np.stack([u0, u1, (2 * u0 + u1) / 3, (u0 + 2 * u1) / 3], 1)
    pick = ((color[:, :, None] - colors[:, None]) ** 2).sum(3).argmin(2).astype(np.uint32)
    picks = sum(pick[:, i] << np.uint32(2 * i) for i in range(16))
    out = np.zeros(len(blocks), dtype=[("a0", "u1"), ("a1", "u1"), ("ai", "u1", 6), ("c0", "<u2"), ("c1", "<u2"), ("ci", "<u4")])
    out["a0"], out["a1"], out["c0"], out["c1"], out["ci"] = np.rint(a0), np.rint(a1), c0, c1, picks
    for i in range(6):
        out["ai"][:, i] = (bits >> np.uint64(8 * i)) & np.uint64(255)
    return out.tobytes()


def blp(picture, name):
    """The picture format of the game, with smaller copies for small sizes"""
    height, width, _ = picture.shape
    levels, level = [], picture
    while True:
        levels.append(dxt5(level))
        h, w, _ = level.shape
        if h == 1 and w == 1:
            break
        level = level.reshape(max(1, h // 2), min(h, 2), max(1, w // 2), min(w, 2), 4).mean((1, 3))
    at, places = 148 + 1024, []
    for data in levels:
        places.append(at)
        at += len(data)
    fill = [0] * (16 - len(levels))
    head = struct.pack("<4sI4B2I16I16I", b"BLP2", 1, 2, 8, 7, 1, width, height, *places, *fill, *map(len, levels), *fill)
    (ADDON / name).write_bytes(head + bytes(1024) + b"".join(levels))


def device(white, black, unit, screens, corner):
    """Splits the device into the part that gets the color of the case and the rest, which lies over it."""
    size = white.shape[0]
    hole = Image.new("L", (1024 * 4, size * 4), 255)
    for left, top, width, height in screens:
        box = [round(v * unit * 4) for v in (left, top, left + width, top + height)]
        ImageDraw.Draw(hole).rounded_rectangle([box[0], box[1], box[2] - 1, box[3] - 1], 0.8 * corner * 4, fill=0)
    hole = np.asarray(hole, dtype=np.float64).reshape(size, 4, 1024, 4).mean((1, 3))[..., None] / 255
    white, black = white * hole, black * hole
    case = np.clip((white - black)[..., :3].mean(2), 0, 1)
    over = black.copy()
    over[..., 3] = np.clip(black[..., 3] - case, 0, 1)
    under = np.ones_like(over) * np.clip(case / np.maximum(1 - over[..., 3], 1e-6), 0, 1)[..., None]
    return under, over


def fonts():
    keep = subset.Options()
    keep.layout_features = ["*"]
    letters = [*range(0x20, 0x17F), *range(0x2010, 0x2027), 0x20AC, 0x2122, 0x2212]
    for name, weight, width in (("Text.ttf", 550, 100), ("Head.ttf", 650, 112)):
        font = instantiateVariableFont(TTFont(ART / "Archivo.ttf"), {"wght": weight, "wdth": width})
        cut = subset.Subsetter(keep)
        cut.populate(unicodes=letters)
        cut.subset(font)
        font.save(ADDON / name)
    font = TTFont(ART / "Archivo.ttf")
    cut = subset.Subsetter(keep)
    cut.populate(unicodes=letters)
    cut.subset(font)
    font.flavor = "woff2"
    for place in (UI, SITE):
        font.save(place / "archivo.woff2")
    for place in (ADDON, SITE):
        (place / "OFL.txt").write_bytes((ART / "OFL.txt").read_bytes())


def main():
    for place in (ADDON, SITE):
        place.mkdir(parents=True, exist_ok=True)
    pages = [("device.html#white", 1024, 1024), ("device.html#black", 1024, 1024), *[(f"marks.html#{name}", size, size) for name, size in MARKS.values()], ("device.html#lid", 1024, 512)]
    pages += [(f"single.html#{name.lower()}-{color}", 1024, height) for name, (height, _) in SINGLE.items() for color in ("white", "black")]
    sizes = [16, 20, 24, 32, 40, 48, 64, 256, 512]
    pages += [(f"marks.html#{'tiny' if size < 32 else 'em'}", size, size) for size in sizes]
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temp, ThreadPoolExecutor(4) as pool:
        shots = list(pool.map(lambda page: shoot(*page, Path(temp)), pages))
    under, over = device(*shots[:2], *FOLD)
    singles = shots[3 + len(MARKS):][:2 * len(SINGLE)]
    looks = {"Case": (under, over)}
    for i, (name, (_, places)) in enumerate(SINGLE.items()):
        looks[name] = device(*singles[2 * i:2 * i + 2], *places)
        blp(looks[name][0], f"{name}Case.blp")
        blp(looks[name][1], f"{name}Device.blp")
    for name, picture in [("Case.blp", under), ("Device.blp", over), *zip((*MARKS, "Lid.blp"), shots[2:])]:
        blp(picture, name)
    icons = {size: Image.fromarray(straight(shot)) for size, shot in zip(sizes, shots[3 + len(MARKS) + len(singles):])}
    icons[512].save(ICONS / "icon.png")
    icons[256].save(ICONS / "128x128@2x.png")
    icons[256].resize((128, 128), Image.LANCZOS).save(ICONS / "128x128.png")
    icons[32].save(ICONS / "32x32.png")
    icons[256].save(ICONS / "icon.ico", sizes=[(s, s) for s in sizes if s <= 256], append_images=[icons[s] for s in sizes if s < 256])
    fonts()
    if "--look" in sys.argv:    # the device in all colors, to look at
        look = Image.new("RGB", (5 * 430, 510), "#5a6b52")
        for i, color in enumerate(("e0142a", "5b35d5", "00a9b8", "8fcf2b", "d5e2ea")):
            rgb = np.array([int(color[k:k + 2], 16) / 255 for k in (0, 2, 4)])
            both = under.copy()
            both[..., :3] *= rgb
            both = over + both * (1 - over[..., 3:])
            layer = Image.fromarray(straight(both)).resize((512, 512), Image.LANCZOS)
            look.paste(layer, (5 + i * 430, 5), layer)
        look.save(sys.argv[sys.argv.index("--look") + 1])


main()
