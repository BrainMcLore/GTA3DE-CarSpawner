#!/usr/bin/env python3
"""Builds the embedded vehicle thumbnail atlas for CarSpawner.

Usage:
    python tools/build_assets.py

Inputs:
    assets/vehicles/source/<model id>.png   (256x144-friendly screenshots; see tools/fetch_vehicle_images.py)
Outputs:
    crates/car-spawner-dll/assets/vehicles_atlas.png   (8 x 7 grid of 256x144 cells, 2048x1008)
    assets/vehicles/CREDITS.md                         (source attribution for the thumbnails)

Vehicles without a source image (Hearse and Escape are not illustrated on GTA Wiki) get a
stylised placeholder tile with a car silhouette and their model ID.
"""
from __future__ import annotations

import json
import os
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "assets" / "vehicles" / "source"
META_PATH = ROOT / "assets" / "vehicles" / "sources.json"
OUT_PATH = ROOT / "crates" / "car-spawner-dll" / "assets" / "vehicles_atlas.png"
CREDITS_PATH = ROOT / "assets" / "vehicles" / "CREDITS.md"

COLS, ROWS = 8, 7
CELL_W, CELL_H = 256, 144
ATLAS_W, ATLAS_H = COLS * CELL_W, ROWS * CELL_H

# Must match crates/car-spawner-core/src/vehicles.rs (order = atlas cell index).
VEHICLES = [
    (101, "Infernus"), (105, "Cheetah"), (119, "Banshee"), (92, "Stinger"), (111, "Kuruma"), (102, "Blista"),
    (90, "Landstalker"), (91, "Idaho"), (94, "Perennial"), (95, "Sentinel"), (96, "Patriot"), (99, "Stretch"),
    (100, "Manana"), (108, "Moonbeam"), (109, "Esperanto"), (112, "Bobcat"), (114, "BF Injection"), (115, "Hearse"),
    (129, "Stallion"), (134, "Mafia Sentinel"), (135, "Yardie Lobo"), (136, "Yakuza Stinger"), (137, "Diablo Stallion"),
    (138, "Cartel Cruiser"), (133, "Mr Wongs"), (132, "Bellyup"),
    (116, "Police"), (107, "FBI Car"), (117, "Enforcer"), (122, "Rhino"), (123, "Barracks OL"), (97, "Firetruck"),
    (106, "Ambulance"), (110, "Taxi"), (128, "Cabbie"), (148, "Borgnine Taxi"), (121, "Bus"), (127, "Coach"),
    (118, "Securicar"),
    (93, "Linerunner"), (98, "Trashmaster"), (103, "Pony"), (104, "Mule"), (113, "Mr Whoopee"), (130, "Rumpo"),
    (139, "Hoods Rumpo XL"), (145, "Flatbed"), (146, "Yankee"), (147, "Escape"), (149, "Toyz Van"),
    (126, "Dodo"),
    (120, "Predator"), (142, "Speeder"), (143, "Reefer"), (144, "Panlantic"), (150, "Ghost"),
]


def load_font(size: int) -> ImageFont.ImageFont:
    for name in ("segoeuib.ttf", "arialbd.ttf", "DejaVuSans-Bold.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default()


def cover_16_9(image: Image.Image, width: int, height: int) -> Image.Image:
    """Center-crops to 16:9 and resizes to (width, height)."""
    image = image.convert("RGB")
    w, h = image.size
    target = width / height
    if w / h > target:
        new_w = int(round(h * target))
        left = (w - new_w) // 2
        image = image.crop((left, 0, left + new_w, h))
    else:
        new_h = int(round(w / target))
        top = (h - new_h) // 2
        image = image.crop((0, top, w, top + new_h))
    return image.resize((width, height), Image.Resampling.LANCZOS)


def placeholder(model_id: int, name: str) -> Image.Image:
    """Stylised dark tile with a car silhouette, model ID and name for vehicles without a screenshot."""
    w, h = CELL_W, CELL_H
    img = Image.new("RGB", (w, h), (12, 16, 20))
    px = img.load()
    for y in range(h):
        t = y / (h - 1)
        r = int(30 + (12 - 30) * t)
        g = int(39 + (17 - 39) * t)
        b = int(48 + (23 - 48) * t)
        for x in range(w):
            px[x, y] = (r, g, b)

    d = ImageDraw.Draw(img, "RGBA")
    # subtle diagonal texture
    for x in range(-h, w + h, 22):
        d.line([(x, h), (x + h, 0)], fill=(255, 255, 255, 7), width=1)
    # road band and yellow curb line
    d.rectangle([0, 108, w, h], fill=(8, 10, 13, 215))
    d.rectangle([0, 106, w, 108], fill=(245, 197, 24, 255))

    # car silhouette
    body = (88, 101, 114, 255)
    d.rounded_rectangle([44, 70, 212, 101], radius=8, fill=body)
    d.polygon([(78, 72), (96, 50), (160, 50), (180, 72)], fill=body)
    d.polygon([(89, 70), (100, 56), (126, 56), (126, 70)], fill=(146, 166, 184, 255))
    d.polygon([(132, 70), (132, 56), (156, 56), (169, 70)], fill=(146, 166, 184, 255))
    d.rectangle([42, 84, 214, 88], fill=(245, 197, 24, 255))
    for cx in (82, 176):
        d.ellipse([cx - 17, 86, cx + 17, 120], fill=(15, 18, 22, 255))
        d.ellipse([cx - 9, 94, cx + 9, 112], fill=(150, 160, 170, 255))
        d.ellipse([cx - 3, 100, cx + 3, 106], fill=(15, 18, 22, 255))

    font_big = load_font(17)
    font_small = load_font(12)
    d.text((12, 10), f"ID {model_id}", font=font_big, fill=(245, 197, 24, 255))
    label = name.upper()
    tw = d.textlength(label, font=font_small)
    if tw > w - 20:
        font_small = load_font(10)
        tw = d.textlength(label, font=font_small)
    d.text((w - tw - 10, 14), label, font=font_small, fill=(230, 234, 238, 235))
    return img


def main() -> None:
    meta = {}
    if META_PATH.exists():
        meta = json.loads(META_PATH.read_text(encoding="utf-8"))

    atlas = Image.new("RGBA", (ATLAS_W, ATLAS_H), (10, 12, 14, 255))
    credits = []
    for index, (model_id, name) in enumerate(VEHICLES):
        src = SOURCE / f"{model_id}.png"
        col, row = index % COLS, index // COLS
        if src.exists():
            tile = cover_16_9(Image.open(src), CELL_W, CELL_H)
            info = meta.get(str(model_id), {})
            page = info.get("source_page") or "https://gta.fandom.com/"
            credits.append((model_id, name, page, True))
        else:
            tile = placeholder(model_id, name)
            credits.append((model_id, name, "", False))
        atlas.paste(tile, (col * CELL_W, row * CELL_H))

    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    atlas.save(OUT_PATH, format="PNG", optimize=True)
    print(f"Wrote {OUT_PATH} ({atlas.size[0]}x{atlas.size[1]}, {OUT_PATH.stat().st_size / 1024:.0f} KiB)")

    with_credit = sum(1 for c in credits if c[3])
    lines = [
        "# Vehicle thumbnail credits",
        "",
        "The thumbnail atlas (`crates/car-spawner-dll/assets/vehicles_atlas.png`) contains 256×144 crops of",
        "GTA III: The Definitive Edition vehicle screenshots hosted on the [GTA Wiki](https://gta.fandom.com/).",
        "They are used here only to help players recognise vehicles in a non-commercial fan mod.",
        "All vehicle designs, screenshots and game assets remain the property of Rockstar Games / Take-Two Interactive",
        "and their respective authors; these images are **not** covered by this project's MIT licence.",
        "",
        f"Vehicles with a GTA Wiki source image: **{with_credit} / {len(VEHICLES)}**.",
        "`Hearse` (115) and `Escape` (147) are not illustrated on GTA Wiki and use stylised placeholder tiles created by",
        "`tools/build_assets.py`.",
        "",
        "| ID | Vehicle | Source |",
        "|---:|---|---|",
    ]
    for model_id, name, page, has_image in credits:
        lines.append(f"| {model_id} | {name} | {'[GTA Wiki file](' + page + ')' if has_image else 'placeholder (original artwork)'} |")
    lines.append("")
    CREDITS_PATH.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wrote {CREDITS_PATH}")


if __name__ == "__main__":
    main()
