"""Finder layout for dmgbuild's 640 by 240 arrow background."""
from pathlib import Path

app = Path(defines["app"])
files = [str(app)]
symlinks = {"Applications": "/Applications"}
icon = str(app / "Contents/Resources/Farsiege.icns")
background = "builtin-arrow"
window_rect = ((160, 160), (640, 240))
icon_locations = {"Farsiege.app": (145, 105), "Applications": (495, 105)}
icon_size = 100
