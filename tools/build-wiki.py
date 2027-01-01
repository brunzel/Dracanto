#!/usr/bin/env python3
"""Build the GitHub wiki from the pages of the help in docs/help.

    python3 tools/build-wiki.py /path/outside/the/repository/wiki

The folder gets one file for each page and language, the start page, the sidebar,
the footer and the pictures. The script deletes nothing and uploads nothing; it names
pages that are left over from an earlier run.
The order of the pages is the one of the game, from crates/rsing-ui/src/help/pages.rs.
"""
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HELP = ROOT / "docs/help"
TABLE = ROOT / "crates/rsing-ui/src/help/pages.rs"
NAMES = {"en": "English", "de": "Deutsch", "es": "Español", "fr": "Français"}
LANGUAGES = tuple(NAMES)
LINK = re.compile(r"(?<!!)\[([^\]]*)\]\(([^)\s]+)\)")
PICTURE = re.compile(r"!\[([^\]]*)\]\(pictures/([^)\s]+)\)")
HOME = {
    "en": "Help for Dracanto, the karaoke game. The same pages are in the game: press `F1`.",
    "de": "Hilfe zu Dracanto, dem Karaokespiel. Dieselben Seiten stehen im Spiel: Drücke `F1`.",
    "es": "Ayuda de Dracanto, el juego de karaoke. Pulsa `F1` en el juego para consultar estas páginas.",
    "fr": "Aide de Dracanto, le jeu de karaoké. Appuie sur `F1` dans le jeu pour consulter ces pages.",
}
FOOTER = (
    "*These pages and their pictures were made with AI. See [Made with AI]({en}#made-with-ai).* · "
    "*Diese Seiten und ihre Bilder wurden mit KI erstellt. "
    "Siehe [Mit KI erstellt]({de}#mit-ki-erstellt).* · "
    "*Estas páginas y sus imágenes se han creado con IA. Consulta [Creado con IA]({es}#creado-con-ia).* · "
    "*Ces pages et leurs images ont été créées avec l’aide de l’IA. Voir [Créé avec l’IA]({fr}#créé-avec-lia).*\n"
)


def groups():
    """[(titles by language, [page ids])] in the order of the game."""
    source = TABLE.read_text(encoding="utf-8")
    table = source.split("= groups! {", 1)[1].split("};", 1)[0]
    found = re.findall(r'((?:"[^"]+"\s*/\s*)+"[^"]+")\s*:((?:\s*"[^"]+")+)\s*;', table)
    if not found:
        sys.exit(f"{TABLE}: no table of pages")
    return [
        (dict(zip(LANGUAGES, re.findall(r'"([^"]+)"', titles), strict=True)), re.findall(r'"([^"]+)"', ids))
        for titles, ids in found
    ]


def title_of(text, path):
    first = text.split("\n", 1)[0]
    if not first.startswith("# "):
        sys.exit(f"{path}: the first line is not a title")
    return first[2:].strip()


def file_name(title, language):
    """The wiki shows the file name as the title of the page."""
    name = re.sub(r"[^\w-]+", "-", title).strip("-")
    return name if language == "en" else f"{language.upper()}-{name}"


def relink(text, page, language, names):
    """Links between files of the help become links between pages of the wiki."""

    def link(match):
        label, goal = match.groups()
        file, hash_, heading = goal.partition("#")
        if not file:
            return match.group(0)
        key = (file.removesuffix(".md"), language)
        if not file.endswith(".md") or key not in names:
            sys.exit(f"docs/help/{language}/{page}.md: dead link {goal}")
        return f"[{label}]({names[key]}{hash_}{heading})"

    text = PICTURE.sub(rf"![\1](pictures/{language}/\2)", text)
    return LINK.sub(link, text)


def main():
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    output = Path(sys.argv[1]).resolve()
    if output == ROOT or ROOT in output.parents:
        sys.exit("The wiki is a repository of its own: choose a folder outside of this one.")
    table = groups()
    pages = [page for _, ids in table for page in ids]

    texts, names, titles = {}, {}, {}
    for page in pages:
        for language in LANGUAGES:
            path = HELP / language / f"{page}.md"
            text = path.read_text(encoding="utf-8")
            titles[page, language] = title_of(text, path)
            texts[page, language] = text
            names[page, language] = file_name(titles[page, language], language)
    if len({name.casefold() for name in names.values()}) != len(names):
        sys.exit("two pages have the same name")

    output.mkdir(parents=True, exist_ok=True)
    written = set()

    def write(name, text):
        written.add(f"{name}.md")
        (output / f"{name}.md").write_text(text, encoding="utf-8", newline="\n")

    for (page, language), text in texts.items():
        # The wiki writes the title itself; the notice stands in the footer of each page.
        body = text.split("\n", 1)[1].lstrip("\n")
        body = re.sub(r"^<!-- id: .* -->\n", "", body, flags=re.M)
        body = re.sub(r"\n---\n\n\*.*\*\n*\Z", "\n", body, flags=re.S)
        change = " · ".join(
            f"[{NAMES[other]}]({names[page, other]})" for other in LANGUAGES if other != language
        ) + "\n\n"
        write(names[page, language], change + relink(body, page, language, names))
    for language in LANGUAGES:
        folder = HELP / language / "pictures"
        shutil.copytree(folder, output / "pictures" / language, dirs_exist_ok=True)

    def contents(language):
        lines = []
        for title, ids in table:
            lines.append(f"**{title[language]}**\n")
            lines += [f"- [{titles[p, language]}]({names[p, language]})" for p in ids]
            lines.append("")
        return "\n".join(lines)

    write("Home", "\n".join(
        f"## {NAMES[language]}\n\n{HOME[language]}\n\n{contents(language)}" for language in LANGUAGES
    ))
    write("_Sidebar", "[Home](Home)\n\n" + "\n".join(
        f"<details{' open' if language == 'en' else ''}><summary>{NAMES[language]}</summary>\n\n"
        f"{contents(language)}\n</details>\n" for language in LANGUAGES
    ))
    write("_Footer", FOOTER.format(**{lang: names["about", lang] for lang in LANGUAGES}))
    print(f"{len(names)} pages in {output}")
    for old in sorted({path.name for path in output.glob("*.md")} - written):
        print(f"not from this run, delete it yourself if the wiki does not need it: {old}")


if __name__ == "__main__":
    main()
