#!/usr/bin/env python3
"""Impor ikon Font Awesome Free yang dipakai Recco sebagai ikon simbolik GTK.

Pemakaian: scripts/import-fa-icons.py <direktori paket @fortawesome/fontawesome-free>

Hanya atribut `viewBox` dan data `d` dari setiap <path> yang diambil (tidak ada skrip, gaya, atau elemen lain dari
berkas sumber). viewBox dibuat persegi dan isi dipusatkan, sehingga semua ikon memiliki bobot dan perataan yang sama
pada ukuran 16 px. Tidak ada atribut `fill`: GTK mewarnai ikon `*-symbolic` dengan warna teks tema (terang/gelap).
Komentar atribusi Font Awesome (CC BY 4.0) dipertahankan di setiap berkas.
"""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates/recco-ui-gtk/data/icons"
# (gaya, nama Font Awesome). Nama berkas keluaran: recco-<nama>[-regular]-symbolic.svg
ICONS = [
    ("solid", "house"),
    ("solid", "gear"),
    ("solid", "video"),
    ("solid", "volume-high"),
    ("solid", "volume-xmark"),
    ("solid", "microphone"),
    ("solid", "microphone-slash"),
    ("solid", "circle"),
    ("solid", "circle-dot"),
    ("solid", "folder"),
    ("regular", "folder-open"),
    ("solid", "circle-info"),
    ("solid", "display"),
    ("regular", "window-restore"),
    ("solid", "crop-simple"),
    ("solid", "pause"),
    ("solid", "play"),
    ("solid", "stop"),
    ("solid", "camera"),
    ("solid", "arrow-rotate-right"),
    ("solid", "rotate-left"),
    ("solid", "chevron-right"),
    ("solid", "bars"),
    ("solid", "table-columns"),
    ("regular", "file-video"),
    ("solid", "chevron-down"),
    ("solid", "arrow-pointer"),
    ("solid", "check"),
    ("regular", "keyboard"),
    ("solid", "arrow-up-right-from-square"),
    ("regular", "copy"),
    ("solid", "bug"),
]

VIEWBOX = re.compile(r'viewBox="([-\d.]+) ([-\d.]+) ([\d.]+) ([\d.]+)"')
PATH_D = re.compile(r'<path[^>]*\sd="([^"]+)"')
COMMENT = re.compile(r"<!--!(.*?)-->", re.S)
SAFE_D = re.compile(r"^[MmLlHhVvCcSsQqTtAaZz0-9eE.,\s+-]+$")


def file_name(style: str, name: str) -> str:
    suffix = "-regular" if style == "regular" else ""
    return f"recco-{name}{suffix}-symbolic.svg"


def convert(src: str) -> str:
    vb = VIEWBOX.search(src)
    paths = PATH_D.findall(src)
    comment = COMMENT.search(src)
    if not vb or not paths or not comment:
        raise ValueError("format SVG Font Awesome tidak dikenali")
    for d in paths:
        if not SAFE_D.match(d):
            raise ValueError("data path berisi karakter tak terduga")
    x, y, w, h = (float(v) for v in vb.groups())
    size = max(w, h)
    x -= (size - w) / 2
    y -= (size - h) / 2
    fmt = lambda v: f"{v:g}"  # noqa: E731
    body = "".join(f'<path d="{d}"/>' for d in paths)
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" '
        f'viewBox="{fmt(x)} {fmt(y)} {fmt(size)} {fmt(size)}">'
        f"<!--!{comment.group(1)}-->{body}</svg>\n"
    )


APP_ICON = "id.kodinus.recco.svg"
APP_ICON_SRC = f"../../../../data/linux/icons/hicolor/scalable/apps/{APP_ICON}"


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    pkg = Path(sys.argv[1])
    version = json.loads((pkg / "package.json").read_text())["version"]
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.glob("recco-*-symbolic.svg"):
        old.unlink()
    names = []
    for style, name in ICONS:
        out = file_name(style, name)
        (OUT / out).write_text(convert((pkg / "svgs" / style / f"{name}.svg").read_text()))
        names.append(out)
    files = "\n".join(
        f'    <file alias="scalable/actions/{n}">{n}</file>' for n in names
    )
    # Ikon aplikasi Recco (bukan Font Awesome): satu berkas sumber di data/linux, ikut disematkan agar jendela,
    # dialog Tentang, dan halaman Tentang memakainya tanpa pemasangan.
    files += f'\n    <file alias="scalable/apps/{APP_ICON}">{APP_ICON_SRC}</file>'
    (OUT / "icons.gresource.xml").write_text(
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        f"<!-- Dibuat oleh scripts/import-fa-icons.py dari Font Awesome Free {version}. -->\n"
        "<gresources>\n"
        '  <gresource prefix="/id/kodinus/recco/icons">\n'
        f"{files}\n"
        "  </gresource>\n"
        "</gresources>\n"
    )
    print(f"{len(names)} ikon dari Font Awesome Free {version} -> {OUT}")


if __name__ == "__main__":
    main()
