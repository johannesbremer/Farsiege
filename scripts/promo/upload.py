from http.client import HTTPSConnection
import json
import os
from pathlib import Path
import re
from urllib.parse import urlencode


def upload(movie, repository_id, token):
    # Use the same binary upload as gh --attach without creating a public issue.
    query = urlencode({
        "name": movie.name,
        "content_type": "video/mp4",
        "repository_id": repository_id,
    })
    connection = HTTPSConnection("uploads.github.com", timeout=180)
    try:
        with movie.open("rb") as stream:
            connection.request("POST", f"/user-attachments/assets?{query}", stream, {
                "Accept": "application/vnd.github+json",
                "Authorization": f"Bearer {token}",
                "Content-Type": "application/octet-stream",
                "Content-Length": str(movie.stat().st_size),
            })
        response = connection.getresponse()
        if response.status not in (200, 201):
            raise SystemExit(f"GitHub attachment upload failed (HTTP {response.status}). "
                             "The video remains available as a workflow artifact.")
        url = json.load(response)["url"]
        if not re.fullmatch(r"https://github\.com/user-attachments/assets/[0-9a-f-]{36}", url):
            raise SystemExit("Unexpected GitHub attachment URL")
        return url
    finally:
        connection.close()


if __name__ == "__main__":
    token = os.environ.get("PROMO_UPLOAD_TOKEN")
    if not token:
        print("::warning::PROMO_UPLOAD_TOKEN is missing. Keeping the artifact and existing README.")
    else:
        url = upload(Path("target/Farsiege-Clockwork-Olympus-1080p.mp4"),
                     os.environ["GITHUB_REPOSITORY_ID"], token)
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            print(f"url={url}", file=output)
        print(f"Uploaded promo video: {url}")
