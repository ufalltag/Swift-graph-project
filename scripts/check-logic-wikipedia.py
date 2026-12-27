#
#  check-logic-wikipedia.py
#  Swift Graph
#
#  Created by Fayrushin Tagir on 2026-12-27.
#

"""Check the frozen 10.5 demo against S1 before the participant session."""
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
SHA = "dfec36ca8bb4656dffb16ec4ab781987478d087a"
CHECKOUT = os.getenv("WIKIPEDIA_CHECKOUT", ROOT.parent / "wikipedia-ios")


def source(name):
    path = f"Wikipedia/Code/{name}.swift"
    data = subprocess.check_output(["git", "-C", CHECKOUT, "show", f"{SHA}:{path}"])
    if data != (ROOT / "DerivedData/wikipedia-source" / path).read_bytes():
        raise SystemExit(f"Исходник не совпадает с {SHA}: {path}")
    return data


def check(db):
    row = db.execute("SELECT body FROM explanations WHERE snapshot=1 AND entry='n1414'").fetchone()
    if not row:
        raise SystemExit("Нет объяснения S1 в снимке № 1 из 10.5")
    saved = json.loads(row[0])
    reference = json.loads((ROOT / "reports/tasks/10.3-codex.json").read_text())["n1414"]
    if saved["draft"] != reference:
        raise SystemExit("Текст или переходы отличаются от проверенного объяснения 10.3")
    results = "SearchResultsViewController+ResultsList"
    search = "SearchViewController"
    link = "LinkCoordinator"
    article = "ArticleCoordinator"
    files = {name: source(name) for name in (results, search, link, article)}
    for number, name, line, certainty in [
        (3248, results, 106, "possible"),
        (3551, search, 164, "established"),
        (3214, link, 58, "established"),
        (3549, search, 153, "unresolved"),
        (2620, article, 229, "unresolved"),
    ]:
        row = db.execute("SELECT envelope FROM records WHERE snapshot=1 AND id=?", (number,)).fetchone()
        if not row:
            raise SystemExit(f"Нет записи {number}")
        edge = json.loads(row[0])["payload"]
        location = edge["location"]
        data = files[name]
        start, end = location["start_byte"], location["end_byte"]
        transition = next(t for t in reference["transitions"] if t["edge"] == number)
        path = "unresolved" if transition["to"] is None else "possible"
        if (edge["source"] != transition["from"] or edge["target"].get("node") != transition["to"]
                or edge["certainty"] != certainty
                or saved["status"][str(number)] != {"target": certainty, "path": path}
                or location["file"] != f"Wikipedia/Code/{name}.swift"
                or hashlib.sha256(data).hexdigest() != location["revision"]
                or not 0 <= start < end <= len(data) or data[:start].count(b"\n") + 1 != line):
            raise SystemExit(f"Расхождение S1 на переходе {number}")
        print(number, name, line, path, data[start:end].decode())
    # Show the pinned branch conditions to the observer, outside the participant UI.
    for name, lines in [(results, [53, 59, 62, 106]), (search, [149, 152, 162]),
                        (link, [47, 55, 58]), (article, [232, 68, 69, 72, 74, 89, 94, 97, 98, 257])]:
        for line in lines:
            print(name, line, files[name].decode().splitlines()[line - 1].strip())


if __name__ == "__main__":
    with sqlite3.connect(Path(sys.argv[1]).resolve().as_uri() + "?mode=ro", uri=True) as connection:
        check(connection)
