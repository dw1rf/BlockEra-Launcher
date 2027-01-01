"""Generate an auditable, release-independent BlockEra online wardrobe.

Only source adapters with explicit original-art redistribution and remix grants
are supported. A failed download/license check aborts publication. The existing
bundled wardrobe is never modified. The destination is a disposable data folder.
"""
import argparse
import concurrent.futures
import importlib.util
import io
import json
import re
import tempfile
import urllib.parse
import urllib.request
from html.parser import HTMLParser
from pathlib import Path
from PIL import Image

HERE = Path(__file__).resolve().parent
BUNDLED = HERE.parent / "src/assets/skins/dress-catalog"
KINDS = ("skins", "head", "top", "pants", "shoes", "accessories")
MINT = "https://mint.gg/minecraft-skins/mint-minecraft-skins.zip"
PIXELPELT = "https://freeskineditor.com"
PIXELPELT_LICENSE = "Free to use, edit, share and sell; no credit needed."
# Hand-reviewed overlay details from PixelPelt originals. Use only the selected
# upper-layer pixels: no donor face, skin, or full costume is copied.
PIXELPELT_ACCESSORIES = {
    "black-cat": "Red Collar",
    "cowboy": "Ochre Headband",
    "desert-nomad": "Desert Face Wrap",
    "gamer-boy": "Gaming Headset",
    "glitch-figure": "Glitch Accent",
    "masked-rogue": "Rogue Mask",
    "masked-ronin": "Golden Headband",
    "motorbike-rider": "Crimson Visor",
    "neon-cyber-runner": "Cyber Visor",
    "shadow-ninja": "Scarlet Headband",
    "sunburnt-tourist": "Summer Headband",
}

MAX_PAGE = 2_000_000
MAX_PNG = 100_000
MAX_ITEMS = 2500
MAX_FEED = 4_000_000
spec = importlib.util.spec_from_file_location("wardrobe", HERE / "generate-dress-catalog.py")
wardrobe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wardrobe)

class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links = []
        self.text = []
        self.hidden = 0

    def handle_starttag(self, tag, attrs):
        if tag in ("script", "style"):
            self.hidden += 1
        if tag == "a":
            self.links.append(dict(attrs))

    def handle_endtag(self, tag):
        if tag in ("script", "style"):
            self.hidden = max(0, self.hidden - 1)

    def handle_data(self, data):
        if not self.hidden:
            self.text.append(data)

def parse(html):
    parser = Links()
    parser.feed(html)
    return parser

def fetch(url, limit):
    # No account, cookies, credentials, or arbitrary cross-host redirect.
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme != "https" or parsed.hostname not in ("mint.gg", "freeskineditor.com"):
        raise ValueError(f"Unapproved source: {url}")
    request = urllib.request.Request(url, headers={"User-Agent": "BlockEra-SkinCatalog/1.0"})
    with urllib.request.urlopen(request, timeout=25) as response:
        if urllib.parse.urlparse(response.geturl()).hostname != parsed.hostname:
            raise ValueError("Source redirected to an unapproved host")
        data = response.read(limit + 1)
        if len(data) > limit:
            raise ValueError("Source exceeded size limit")
        return data

def pixelpelt_pages(html):
    index = parse(html)
    if PIXELPELT_LICENSE not in " ".join(index.text):
        raise ValueError("PixelPelt redistribution statement missing")
    pages = sorted({
        a.get("href", "") for a in index.links
        if a.get("class") == "me-gal-main"
        and re.fullmatch(r"/minecraft-skins/[a-z0-9-]+/", a.get("href", ""))
    })
    if not 1 <= len(pages) <= 500:
        raise ValueError("Unexpected PixelPelt gallery size")
    return pages

def pixelpelt_classic(html):
    parsed = parse(html)
    if PIXELPELT_LICENSE not in " ".join(parsed.text):
        raise ValueError("Individual PixelPelt license missing")
    paths = {
        a["href"] for a in parsed.links
        if a.get("class") == "me-btn-ghost"
        and re.fullmatch(r"/skin-bases/[a-z0-9-]+-classic\.png", a.get("href", ""))
    }
    if len(paths) != 1:
        raise ValueError("Expected one classic PNG download")
    return paths.pop()

def skin_image(raw):
    with Image.open(io.BytesIO(raw)) as im:
        if im.format != "PNG" or im.size != (64, 64):
            raise ValueError("Expected a 64x64 skin PNG")
        result = im.convert("RGBA")
    if result.getchannel("A").histogram()[255] < 800:
        raise ValueError("Incomplete skin")
    return result

def pixelpelt_item(path):
    page = PIXELPELT + path
    html = fetch(page, MAX_PAGE).decode()
    png = pixelpelt_classic(html)
    image = skin_image(fetch(PIXELPELT + png, MAX_PNG))
    slug = path.strip("/").split("/")[-1]
    prefix = png.split("/")[-1].split("-")[0]
    group = {"girl":"girls","boy":"boys","anime":"fantasy","animal":"animals","animals":"animals"}.get(prefix, prefix)
    if group not in ("girls","boys","cool","cute","funny","animals","fantasy","winter","jobs","spooky"):
        group = "cool"
    attribution = {"name":"PixelPelt","url":page,"license":"PixelPelt original artwork; free to use, edit, share and sell"}
    items = []
    def add(category, texture):
        item = wardrobe.entry("pixelpelt-" + slug, group, category, texture)
        item["name"] = PIXELPELT_ACCESSORIES[slug] if category == "accessories" else wardrobe.title(slug)
        item["source"] = attribution
        items.append(item)
    add("skins", image)
    # Only human-oriented collections become garment donors. Costume/animal
    # bodies are still available as entire skins, not mislabelled as trousers.
    if prefix in ("boy", "girl", "cool", "anime"):
        for category, minimum in (("top", 100), ("pants", 50), ("shoes", 32), ("head", 25)):
            if category == "head" and not any(word in slug for word in ("hood", "mask", "hat", "cap", "helmet", "knight", "ninja", "pirate", "wizard", "crown", "witch")):
                continue
            piece = wardrobe.masked_texture(image, category, slug)
            if piece.getchannel("A").histogram()[255] >= minimum:
                add(category, piece)
    if slug in PIXELPELT_ACCESSORIES:
        piece = wardrobe.masked_texture(image, "accessories", slug)
        if piece.getchannel("A").histogram()[255] >= 12:
            add("accessories", piece)
    return items

def read_records(directory):
    records = []
    for path in sorted(directory.glob("*-*.json")):
        records.extend(json.loads(path.read_text()))
    return records

def mint_items():
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        archive = tmp / "mint.zip"
        archive.write_bytes(fetch(MINT, 12_000_000))
        wardrobe.OUT = tmp / "records"
        wardrobe.main(str(archive))
        items = read_records(wardrobe.OUT)
        if len(items) < 100:
            raise ValueError("Unexpected empty Mint collection")
        for item in items:
            item["source"] = {"name":"Mint","url":wardrobe.SOURCE,"license":"CC0-1.0"}
        return items

def make_feeds(output, baseline=None):
    bundled = read_records(BUNDLED)
    bundled_by_id = {i["id"]:i for i in bundled}
    # Keep a last-known-good state on transient errors: callers publish only
    # after this function succeeds for every source and category.
    items = mint_items()
    # Full online Mint snapshot; the launcher no longer embeds these textures.
    # Keep chunks small so only the chosen category is fetched.
    mint_dir = output / "mint"
    mint_dir.mkdir(parents=True, exist_ok=True)
    full_index = {}
    mint_counts = {}
    for kind in KINDS:
        records = [{k: v for k, v in item.items() if k != "source"} for item in items if item["category"] == kind]
        mint_counts[kind] = len(records)
        chunks = []
        for offset in range(0, len(records), 12):
            name = f"{kind}-{offset//12:02d}.json"
            (mint_dir / name).write_text(json.dumps(records[offset:offset+12], separators=(",",":"))+"\n")
            chunks.append(name)
        full_index[kind] = chunks
    (output / "full-index.json").write_text(json.dumps({"schema":2,"mint":full_index,"counts":mint_counts},indent=2)+"\n")
    html = fetch(PIXELPELT + "/minecraft-skins/", MAX_PAGE).decode()
    pages = pixelpelt_pages(html)
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        for batch in pool.map(pixelpelt_item, pages):
            items.extend(batch)
    if len(items)>MAX_ITEMS:
        raise ValueError("Catalog exceeds item limit")
    catalogs = {kind:[] for kind in KINDS}
    seen = {kind:set() for kind in KINDS}
    for item in bundled:
        seen[item["category"]].add(item["texture"])
    for item in items:
        kind = item["category"]
        local = bundled_by_id.get(item["id"])
        if local and local["texture"] == item["texture"]:
            continue
        if item["texture"] in seen[kind]:
            continue
        seen[kind].add(item["texture"])
        catalogs[kind].append(item)
    output.mkdir(parents=True,exist_ok=True)
    stats = {}
    for kind, entries in catalogs.items():
        stats[kind] = len(entries)
        payload = json.dumps({"schema":1,"kind":kind,"items":entries},separators=(",",":"),ensure_ascii=False)+"\n"
        if len(payload.encode())>MAX_FEED:
            raise ValueError(f"{kind} exceeds feed limit")
        (output / (kind+".json")).write_text(payload,encoding="utf-8")
    (output / "manifest.json").write_text(json.dumps({"schema":1,"counts":stats,"sources":[{"name":"Mint","url":wardrobe.SOURCE,"license":"CC0-1.0"},{"name":"PixelPelt","url":PIXELPELT+"/minecraft-skins/","license":PIXELPELT_LICENSE}]},indent=2)+"\n")
    print("New online entries:", stats)

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--output",type=Path,required=True)
    args=parser.parse_args()
    make_feeds(args.output)
