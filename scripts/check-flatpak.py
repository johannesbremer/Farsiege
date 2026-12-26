"""Fail closed on any additional grant in flatpak info --show-permissions."""
from configparser import ConfigParser
import sys

allowed = {
    ("Context", "shared"): {"network"},
    ("Context", "sockets"): {"wayland"},
    ("Context", "devices"): {"dri"},
}
permissions = ConfigParser(interpolation=None, strict=True)
permissions.optionxform = str
permissions.read_file(sys.stdin)
grants = {
    (section, key): set(value.strip(";").split(";"))
    for section in permissions.sections()
    for key, value in permissions.items(section)
    if value
}
if grants != allowed:
    sys.exit(f"Unexpected Flatpak permissions. Expected {allowed!r}, got {grants!r}")
print("Verified network, native Wayland and DRI only.")
