"""Rebuild the native bitmap atlas and multi-resolution launcher mark from Gemini's SVG.

Requires Python with Pillow and Node.js with sharp. GLASSGROUPS_SHARP can point to
a locally installed sharp module. The checked-in outputs are used by normal builds.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET
from PIL import Image

ROOT = Path(__file__).resolve().parent
KINDS = ("folder", "document", "image", "audio", "video", "archive", "group")
NS = "http://www.w3.org/2000/svg"
ET.register_namespace("", NS)
source = ET.parse(ROOT / "icons.svg").getroot()
tag = lambda name: f"{{{NS}}}{name}"
groups = {g.get("id"): g for g in source.findall(tag("g"))}
assert set(groups) == set(KINDS)
rasterize = """
const sharp = require(process.env.GLASSGROUPS_SHARP || 'sharp');
const fs = require('node:fs'), path = require('node:path');
const [directory, names] = process.argv.slice(1);
Promise.all(JSON.parse(names).map(name =>
    sharp(path.join(directory, name + '.svg'), {density: 384})
       .resize(name === 'group' ? 256 : 128).png().toFile(path.join(directory, name + '.png'))
)).catch(e => { console.error(e); process.exitCode = 1; });
"""
with tempfile.TemporaryDirectory() as tmp:
    tmp = Path(tmp)
    for name in KINDS:
        svg = ET.Element(source.tag, source.attrib)
        svg.extend((source.find(tag("defs")), groups[name]))
        ET.ElementTree(svg).write(tmp / (name + ".svg"), encoding="utf-8")
    subprocess.run(["node", "-e", rasterize, str(tmp), json.dumps(KINDS)], check=True)
    atlas = bytearray()
    for name in KINDS:
        with Image.open(tmp / (name + ".png")) as picture:
            icon = picture.convert("RGBA")
        if name == "group":
            icon.save(ROOT.parent / "GlassGroups.ico", sizes=[(n,n) for n in (16,20,24,32,40,48,64,128,256)])
            icon = icon.resize((128, 128), Image.Resampling.LANCZOS)
        assert icon.size == (128, 128) and icon.getextrema()[3] == (0, 255)
        r, g, b, a = icon.convert("RGBa").split()
        atlas.extend(Image.merge("RGBA", (b,g,r,a)).tobytes())
    (ROOT / "icons.bgra").write_bytes(atlas)
