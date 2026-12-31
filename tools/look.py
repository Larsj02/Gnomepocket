"""Shows what the addon looks like without the game: the test `look` writes down where everything is, and this draws it.
    set GNOMEPOCKET_LOOK=<folder>, cargo test -p pocket-core --test game look -- --ignored, python tools/look.py <folder>"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ART = Path(__file__).resolve().parent.parent / "addon/GnomeDS/Art"
ZOOM = 2
LAYERS = ["BACKGROUND", "BORDER", "ARTWORK", "OVERLAY", "HIGHLIGHT"]
files = {}


def load(file):
    name = file.replace("/", "\\").split("\\")[-1]
    path = ART / (name if "." in name else name + ".blp")
    if name not in files:
        files[name] = Image.open(path).convert("RGBA") if path.exists() else None
    return files[name]


def font(thing):
    face = "Head.ttf" if "Head" in thing["face"] else "Text.ttf"
    return ImageFont.truetype(str(ART / face), max(1, round(thing["size"] * ZOOM)))


def lines(thing, width):
    """The words, wrapped to this width"""
    out, face = [], font(thing)
    for part in thing["text"].replace("||", "|").split("\n"):
        line = ""
        for word in part.split(" "):
            longer = (line + " " + word).strip()
            if width and thing["wrap"] and line and face.getlength(longer) > width * ZOOM:
                out.append(line)
                line = word
            else:
                line = longer
        out.append(line)
    return out


def picture(things, game):
    known, places = {thing["id"]: thing for thing in things}, {}
    window = next(thing for thing in things if thing.get("name") == "window")

    def place(number):
        if number not in places:
            thing = known.get(number)
            places[number] = (0, 0, window["wide"], window["high"]) if thing is window or not thing else solve(thing)
        return places[number]

    def solve(thing):
        side, points = {}, thing.get("points") or {}
        for point, (other, there, x, y) in points.items():
            left, top, right, bottom = place(other)
            x += left if "LEFT" in there else right if "RIGHT" in there else (left + right) / 2
            y = (top if "TOP" in there else bottom if "BOTTOM" in there else (top + bottom) / 2) - y
            side["l" if "LEFT" in point else "r" if "RIGHT" in point else "x"] = x
            side["t" if "TOP" in point else "b" if "BOTTOM" in point else "y"] = y
        wide, high = thing.get("wide") or 0, thing.get("high") or 0
        if thing["is"] == "text" and thing.get("text"):
            room = side["r"] - side["l"] if "l" in side and "r" in side else wide
            all_lines = lines(thing, room)
            wide = room or max(font(thing).getlength(line) for line in all_lines) / ZOOM
            high = high or len(all_lines) * thing["size"] * 1.2
        left = side["l"] if "l" in side else side["r"] - wide if "r" in side else side.get("x", 0) - wide / 2
        top = side["t"] if "t" in side else side["b"] - high if "b" in side else side.get("y", 0) - high / 2
        return left, top, side.get("r", left + wide), side.get("b", top + high)

    margin = 30
    canvas = Image.new("RGBA", (round((window["wide"] + 2 * margin) * ZOOM), round((window["high"] + 2 * margin) * ZOOM)), "#5a6b52")
    def inside(thing):
        while thing and thing is not window:
            thing = known.get(thing.get("up"))
        return thing

    order = [thing for thing in things if thing["is"] != "frame" and inside(thing)]
    order.sort(key=lambda thing: (thing["level"], LAYERS.index(thing["where"]), thing["sub"], thing["is"] == "text", thing["id"]))
    for thing in order:
        if not thing.get("points"):
            continue
        box = [round((value + margin) * ZOOM) for value in place(thing["id"])]
        size = (box[2] - box[0], box[3] - box[1])
        if min(size) <= 0:
            continue
        alpha = thing.get("alpha") or 1
        if thing["is"] == "text":
            if not thing.get("text"):
                continue
            draw, y, ink = ImageDraw.Draw(canvas), box[1], tuple(round(value * 255) for value in thing.get("ink") or (1, 1, 1))
            points = thing["points"]
            side = thing.get("side") or ("LEFT" if any("LEFT" in point for point in points) and len(points) == 1 else "RIGHT" if any("RIGHT" in point for point in points) and len(points) == 1 else "CENTER")
            for line in lines(thing, size[0] / ZOOM + 1):
                x = {"LEFT": box[0], "RIGHT": box[2], "CENTER": (box[0] + box[2]) / 2}[side]
                draw.text((x, y + thing["size"] * 0.6 * ZOOM), line, font=font(thing), fill=ink, anchor={"LEFT": "lm", "RIGHT": "rm", "CENTER": "mm"}[side])
                y += thing["size"] * 1.2 * ZOOM
            continue
        if thing.get("paint"):
            part = Image.new("RGBA", size, tuple(round(value * 255) for value in thing["paint"]))
        elif thing.get("art"):
            source = game if "Art" not in thing["art"] else load(thing["art"])
            if source is None:
                continue
            cut = thing.get("cut") or [0, 1, 0, 1]
            if len(cut) == 4:
                cut = [cut[0], cut[2], cut[0], cut[3], cut[1], cut[2], cut[1], cut[3]]
            corners = [cut[i] * (source.width if i % 2 == 0 else source.height) for i in range(8)]  # upper left, lower left, upper right, lower right
            soft = "Art" in thing["art"]
            if soft and [round(value) for value in corners] == [0, 0, 0, source.height, source.width, 0, source.width, source.height]:
                part = source.resize(size, Image.LANCZOS)
            else:
                part = source.transform(size, Image.QUAD, corners[0:2] + corners[2:4] + corners[6:8] + corners[4:6], Image.BILINEAR if soft else Image.NEAREST)
            if thing.get("tint"):
                bands = [band.point(lambda value, by=by: round(value * by)) for band, by in zip(part.split(), thing["tint"])]
                part = Image.merge("RGBA", bands)
        else:
            continue
        if alpha < 1:
            part.putalpha(part.getchannel("A").point(lambda value: round(value * alpha)))
        canvas.alpha_composite(part, (max(0, box[0]), max(0, box[1]))) if box[0] < canvas.width and box[1] < canvas.height else None
    return canvas


def main():
    folder = Path(sys.argv[1])
    for file in sorted(folder.glob("*.json")):
        raw = folder / (file.stem + ".raw")
        game = Image.new("RGBA", (256, 512), "black")
        game.paste(Image.frombytes("RGB", (256, 448), raw.read_bytes(), "raw", "BGRX"))
        picture(json.loads(file.read_text(encoding="utf-8")), game).convert("RGB").save(file.with_suffix(".png"))
        print(file.stem)


main()
