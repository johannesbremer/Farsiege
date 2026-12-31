import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from edit import SHOTS, frames

HERE = Path(__file__).resolve().parent
TARGET = HERE.parents[1] / "target"
OUTPUT = TARGET / "Farsiege-Clockwork-Olympus-1080p.mp4"


def render(folder):
    # Reuse a single match per arena, then put the shots back in music order.
    offsets = {}
    for arena in sorted({shot[0] for shot in SHOTS}):
        track = folder / "track"
        count = 0
        with track.open("w") as file:
            for i, shot in sorted(enumerate(SHOTS), key=lambda item: item[1][1]):
                if shot[0] == arena:
                    offsets[i] = count
                    for frame in frames(shot):
                        print(*frame, file=file)
                        count += 1
        subprocess.run(
            [TARGET / "debug/farsiege", "--play", "--map", arena, "--mute",
             "--screenshot", folder / f"{arena}.mp4"],
            env=dict(os.environ, PROMO_TRACK=str(track)), check=True,
        )
    return offsets


def encode(folder, offsets):
    def ffmpeg(*args):
        subprocess.run(["ffmpeg", "-v", "error", "-y", *args], cwd=folder, check=True)

    clips = []
    for i, (arena, _, length, *_) in enumerate(SHOTS):
        out = f"part{i}.mp4"
        clips.append(f"file '{out}'\n")
        fade = {0: "fade=in:s=0:n=14", len(SHOTS)-1: f"fade=out:s={length-48}:n=47"}
        ffmpeg("-ss", str(offsets[i]/30), "-i", f"{arena}.mp4", "-an",
               "-frames:v", str(length), "-vf", fade.get(i, "null"),
               "-c:v", "libx264", "-preset", "fast", "-b:v", "6450k",
               "-maxrate", "7850k", "-bufsize", "8400k", "-pix_fmt", "yuv420p",
               "-video_track_timescale", "30000", "-movie_timescale", "30000", out)
    (folder / "clips").write_text("".join(clips))
    movie = folder / "film.mp4"
    ffmpeg("-f", "concat", "-i", "clips", "-i", HERE / "clock.m4a",
           "-map", "0:v", "-map", "1:a", "-c", "copy", "-movflags", "+faststart", movie)
    video, audio = json.loads(subprocess.check_output(
        ["ffprobe", "-v", "error", "-show_streams", "-of", "json", movie]
    ))["streams"]
    if (int(video["nb_frames"]) != sum(s[2] for s in SHOTS)
            or abs(float(video["duration"]) - float(audio["duration"])) > 1/30
            or movie.stat().st_size >= 100_000_000):
        raise ValueError("Check frame count, soundtrack length and attachment size")
    movie.replace(OUTPUT)


if __name__ == "__main__":
    with TemporaryDirectory(dir=TARGET) as tmp:
        folder = Path(tmp)
        encode(folder, render(folder))
