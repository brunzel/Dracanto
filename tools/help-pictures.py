#!/usr/bin/env python3
"""Renew the pictures of the help in docs/help; needs a GPU.

Runs the scene exporters of rsing-bin in all languages of the help and puts the
numbered marks of docs/help/pictures.json on the scenes. All songs, singers and
covers in them are invented. Look at every new picture: a mark belongs to a text.

    python3 tools/help-pictures.py                    # all pictures
    python3 tools/help-pictures.py --only singing
    python3 tools/help-pictures.py --stills FOLDER    # from FOLDER/en/singing.jpg ...
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HELP = ROOT / "docs/help"
LANGUAGES = ("en", "de", "es", "fr")
SIZE = "1920x1080"


def export(picture, language, folder):
    """Run the exporter of a picture and return the scene."""
    env = dict(
        os.environ,
        RSING_SCENE_LANGUAGE=language,
        RSING_SCENE_FILTER=picture["scene"],
        RSING_SCENE_SIZES=SIZE,
    )
    env[picture["variable"]] = str(folder)
    env.update(picture.get("environment", {}))
    subprocess.run(
        ["cargo", "test", "--release", "-p", "rsing-bin", picture["exporter"],
         "--", "--ignored", "--nocapture"],
        cwd=ROOT, env=env, check=True,
    )
    return folder / picture["file"].format(language=language)


def still(picture, language, folder):
    """A picture that somebody made another way."""
    for ending in (".png", ".jpg"):
        path = folder / language / (picture["name"] + ending)
        if path.is_file():
            return path
    sys.exit(f"{folder / language / picture['name']}: no .png or .jpg")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--only", help="name of one picture")
    parser.add_argument("--language", choices=LANGUAGES, help="only export this language")
    parser.add_argument("--stills", type=Path, help="folder with finished screenshots")
    arguments = parser.parse_args()
    table = json.loads((HELP / "pictures.json").read_text(encoding="utf-8"))
    chosen = [p for p in table["pictures"] if arguments.only in (None, p["name"])]
    if not chosen:
        sys.exit(f"{arguments.only}: not in docs/help/pictures.json")

    # The game embeds every picture, so it does not build while one is missing.
    for picture in table["pictures"]:
        for language in LANGUAGES:
            goal = HELP / language / "pictures" / f"{picture['name']}.jpg"
            if not goal.is_file():
                goal.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(HELP / "en/pictures/singing.jpg", goal)

    # All scenes first: a new picture would build the game again before the next scene.
    scenes = []
    for picture in chosen:
        for language in LANGUAGES:
            if arguments.language and language != arguments.language:
                continue
            if arguments.stills:
                scene = still(picture, language, arguments.stills.resolve())
            else:
                folder = ROOT / "target/help-pictures" / language
                folder.mkdir(parents=True, exist_ok=True)
                scene = export(picture, language, folder)
            scenes.append((picture, language, scene))

    for picture, language, scene in scenes:
        goal = HELP / language / "pictures" / f"{picture['name']}.jpg"
        marks = [f"{x},{y}" for x, y in picture["marks"]]
        subprocess.run(
            ["cargo", "run", "--quiet", "-p", "rsing-render", "--example", "help_picture",
             "--", str(scene), str(goal), str(table["width"]), *marks],
            cwd=ROOT, check=True,
        )
        print(goal.relative_to(ROOT), flush=True)


if __name__ == "__main__":
    main()
