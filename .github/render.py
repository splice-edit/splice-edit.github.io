import html
import json
import sys
from pathlib import Path

release = json.load(sys.stdin)
filename = f"Splice-Edit-{release['tag_name']}.exe"
if release["tag_name"] == "v0.5.6":
    filename = "Splice.exe"
asset = next(a for a in release["assets"] if a["name"] == filename and a["state"] == "uploaded")
url = html.escape(asset["browser_download_url"])
size = asset["size"]
if size <= 0:
    raise ValueError("Empty Windows release asset")
label = f"{size / 1024:.1f} KiB" if size < 1048576 else f"{size / 1048576:.1f} MiB"
version = html.escape(release["tag_name"].removeprefix("v"))
page = Path("public/index.html")
source = page.read_text(encoding="utf-8")
for marker, text in [
    ("<download-link>", f'<download-link data-url="{url}">'),
    ("data-filename>Windows x64", f"data-filename>{html.escape(filename)}"),
    ("data-version>Latest release", f"data-version>Version {version}"),
    ("data-size>Portable", f"data-size>{label}"),
    ("data-size-note>", f"data-size-note>Splice Edit is {label}. "),
]:
    if marker not in source:
        raise ValueError(f"Missing release marker {marker}")
    source = source.replace(marker, text)
page.write_text(source, encoding="utf-8")
