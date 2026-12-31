import os
from pathlib import Path
import re

url = os.environ["ATTACHMENT_URL"].strip()
attachment = r"https://github\.com/user-attachments/assets/[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}"
if not re.fullmatch(attachment, url):
    raise SystemExit("Expected a GitHub video attachment URL")
readme = Path("README.md")
updated, count = re.subn(f"^{attachment}$", url, readme.read_text(), flags=re.MULTILINE)
if count != 1:
    raise SystemExit("Expected exactly one standalone attachment in README.md")
readme.write_text(updated)
