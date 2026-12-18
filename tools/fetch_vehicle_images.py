#!/usr/bin/env python3
"""Downloads the GTA III: The Definitive Edition vehicle screenshots used for the menu thumbnails.

Usage:
    python tools/fetch_vehicle_images.py
    python tools/build_assets.py

The script fetches 640-pixel-wide PNG thumbnails from GTA Wiki (gta.fandom.com) through the
MediaWiki API and stores them in assets/vehicles/source/<model id>.png, together with
assets/vehicles/sources.json (file names + source pages used by build_assets.py to generate
assets/vehicles/CREDITS.md).

Notes:
  * Only vehicles with a GTA Wiki illustration are downloaded. Hearse (115) and Escape (147)
    are not illustrated on GTA Wiki; tools/build_assets.py draws stylised placeholder tiles for them.
  * Full-size screenshots are not committed to git (see .gitignore); only the cropped 256x144
    thumbnails inside crates/car-spawner-dll/assets/vehicles_atlas.png are part of the mod.
  * Requires `curl.exe` (bundled with Windows 10/11). Fandom serves the images through Cloudflare,
    so the request uses a regular browser User-Agent and Referer header.
"""
from __future__ import annotations

import json
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "vehicles" / "source"
META_PATH = ROOT / "assets" / "vehicles" / "sources.json"
API = "https://gta.fandom.com/api.php"
UA_API = "GTA3DE-CarSpawner/2.0 (open-source fan mod; asset fetch script)"
UA_BROWSER = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/126.0 Safari/537.36"
)

# Model ID -> GTA Wiki file name. Matches the order in crates/car-spawner-core/src/vehicles.rs.
WIKI_FILES = {
    101: "Infernus-GTAIII-FrontQuarter.png",
    105: "Cheetah-GTAIII-FrontQuarter.png",
    119: "Banshee-GTAIII-FrontQuarter.png",
    92: "Stinger-GTAIII-FrontQuarter.png",
    111: "Kuruma-GTAIII-FrontQuarter.png",
    102: "Blista-GTAIII-FrontQuarter.png",
    90: "Landstalker-GTAIII-FrontQuarter.png",
    91: "Idaho-GTAIII-FrontQuarter.png",
    94: "Perennial-GTAIII-FrontQuarter.png",
    95: "Sentinel-GTAIII-FrontQuarter.png",
    96: "Patriot-GTAIII-FrontQuarter.png",
    99: "Stretch-GTAIII-FrontQuarter.png",
    100: "Manana-GTAIII-FrontQuarter.png",
    108: "Moonbeam-GTAIII-FrontQuarter.png",
    109: "Esperanto-GTAIII-FrontQuarter.png",
    112: "Bobcat-GTAIII-FrontQuarter.png",
    114: "BFInjection-GTAIII-FrontQuarter.png",
    # 115 Hearse: not illustrated on GTA Wiki -> placeholder tile
    129: "Stallion-GTAIII-FrontQuarter.png",
    134: "MafiaSentinel-GTAIII-FrontQuarter.png",
    135: "YardieLobo-GTAIII-FrontQuarter.png",
    136: "YakuzaStinger-GTAIII-FrontQuarter.png",
    137: "DiabloStallion-GTAIII-FrontQuarter.png",
    138: "CartelCruiser-GTAIII-FrontQuarter.png",
    133: "MrWongs-GTAIII-FrontQuarter.png",
    132: "TriadFishVan-GTAIII-FrontQuarter.png",  # in-game "Bellyup" livery
    116: "Police-GTAIII-FrontQuarter.png",
    107: "FbiCar-GTAIII-FrontQuarter.png",
    117: "Enforcer-GTAIII-FrontQuarter.png",
    122: "Rhino-GTAIII-FrontQuarter.png",
    123: "BarracksOL-GTAIII-FrontQuarter.png",
    97: "Firetruck-GTAIII-FrontQuarter.png",
    106: "Ambulance-GTAIII-FrontQuarter.png",
    110: "Taxi-GTAIII-FrontQuarter.png",
    128: "Cabbie-GTAIII-FrontQuarter.png",
    148: "Borgnine-GTAIII-FrontQuarter.png",
    121: "Bus-GTAIII-FrontQuarter.png",
    127: "Coach-GTAIII-FrontQuarter.png",
    118: "Securicar-GTAIII-FrontQuarter.png",
    93: "Linerunner-GTAIII-FrontQuarter.png",
    98: "Trashmaster-GTAIII-FrontQuarter.png",
    103: "Pony-GTAIII-FrontQuarter.png",
    104: "Mule-GTAIII-FrontQuarter.png",
    113: "MrWhoopie-GTAIII-FrontQuarter.png",
    130: "Rumpo-GTAIII-FrontQuarter.png",
    139: "HoodsRumpoXL-GTAIII-FrontQuarter.png",
    145: "Flatbed-GTAIII-FrontQuarter.png",
    146: "Yankee-GTAIII-FrontQuarter.png",
    # 147 Escape: not illustrated on GTA Wiki -> placeholder tile
    149: "TOYZ-GTAIII-FrontQuarter.png",
    126: "Dodo-GTAIII-FrontQuarter.png",
    120: "Predator-GTAIII-FrontQuarter.png",
    142: "Speeder-GTAIII-FrontQuarter.png",
    143: "Reefer-GTAIII-FrontQuarter.png",
    144: "Panlantic-GTAIII-FrontQuarter.png",
    150: "Ghost-GTAIII-FrontQuarter.png",
}


def api(params: dict[str, str]) -> dict:
    params = {**params, "format": "json"}
    url = API + "?" + urllib.parse.urlencode(params)
    request = urllib.request.Request(url, headers={"User-Agent": UA_API})
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    meta: dict[str, dict] = {}
    failures: list[str] = []
    for model_id, file_name in WIKI_FILES.items():
        data = api(
            {
                "action": "query",
                "titles": "File:" + file_name,
                "prop": "imageinfo",
                "iiprop": "url|size|mime",
                "iiurlwidth": "640",
            }
        )
        page = next(iter(data["query"]["pages"].values()))
        if "missing" in page:
            print(f"[skip] {model_id}: {file_name} does not exist", file=sys.stderr)
            failures.append(file_name)
            continue
        info = page["imageinfo"][0]
        url = info.get("thumburl") or info["url"]
        separator = "&" if "?" in url else "?"
        download_url = url + separator + "format=original"
        target = OUT / f"{model_id}.png"
        referer = "https://gta.fandom.com/wiki/File:" + urllib.parse.quote(file_name)
        result = subprocess.run(
            [
                "curl.exe", "-s", "-L",
                "-A", UA_BROWSER,
                "-e", referer,
                "-H", "Accept: image/png,image/*;q=0.8",
                "-o", str(target),
                "-w", "%{http_code} %{size_download} %{content_type}",
                download_url,
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        status = result.stdout.strip()
        print(f"{model_id:3d} {file_name:44s} {info['width']}x{info['height']} -> {status}")
        if not status.startswith("200"):
            failures.append(file_name)
        meta[str(model_id)] = {
            "file": file_name,
            "source_page": "https://gta.fandom.com/wiki/File:" + file_name.replace(" ", "_"),
            "original_url": info["url"],
            "width": info["width"],
            "height": info["height"],
        }
        time.sleep(0.25)

    META_PATH.write_text(json.dumps(meta, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"Saved metadata for {len(meta)} images to {META_PATH}")
    if failures:
        print("Failed downloads: " + ", ".join(failures), file=sys.stderr)
        return 1
    print("Now run: python tools/build_assets.py")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
