#
#  check-wikipedia.py
#  Swift Graph
#
#  Created by Fayrushin Tagir on 2026-12-12.
#

import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from urllib.parse import unquote


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def main():
    os.chdir(Path(__file__).resolve().parents[1])
    sha = "dfec36ca8bb4656dffb16ec4ab781987478d087a"
    checkout = Path(os.getenv("WIKIPEDIA_CHECKOUT", "../wikipedia-ios"))
    source = Path("DerivedData/wikipedia-source")
    store = Path("DerivedData/wikipedia-build/Index.noindex/DataStore")
    if output("git", "-C", checkout, "rev-parse", "HEAD") != sha or not store.is_dir():
        raise SystemExit("Проверьте SHA и индекс из reports/tasks/1.1.md")
    doc = Path("docs/reference/search-open-article.md").read_text()
    scenario = doc.split("## Отложенный сценарий")[0]
    refs = dict(re.findall(r"^\[([^]]+)\]: https://github.com/wikimedia/wikipedia-ios/blob/([^#]+)#", doc, re.M))
    files = {"Wikipedia/Code/InsertLinkViewController.swift"}
    for key in re.findall(r"\]\[([^]]+)\]", scenario):
        revision, path = refs[key].split("/", 1)
        if revision != sha:
            raise SystemExit(f"Неверная версия {key}")
        files.add(unquote(path))
    if re.findall(r"^\| (E\d+) \|", scenario, re.M) != [f"E{i:02}" for i in range(1, 23)]:
        raise SystemExit("Изменился набор шагов S1")
    holdout = Path("docs/reference/clear-history.md").read_text()
    extra = re.findall(r"^- [A-Z] = (.+[.]swift)$", holdout, re.M)
    if sha not in holdout or len(extra) != 6:
        raise SystemExit("Проверьте версию и файлы S2")
    files.update(extra)
    for path in files:
        blob = subprocess.check_output(["git", "-C", checkout, "show", f"{sha}:{path}"])
        if blob != (source / path).read_bytes() or blob != (checkout / path).read_bytes():
            raise SystemExit(f"Исходник отличается от {sha}: {path}")
    host = output("rustc", "-vV").split("host: ")[1].splitlines()[0]
    cli = f"app/src-tauri/binaries/swift-graph-cli-{host}"
    facts = Path(tempfile.mkdtemp(prefix="wiki-s1.", dir="DerivedData")).resolve()
    print(sha, len(files), "files verified", facts, flush=True)
    for path in sorted(files, reverse=True):
        if not path.endswith(".swift"):
            continue
        dest = facts / Path(path).name
        with dest.open("wb") as stream:
            subprocess.run([cli, "symbols", source / path, store], stdout=stream, check=True)
        modules = set()
        with dest.open() as stream:
            for row in stream:
                fact = json.loads(row)["payload"]
                if fact["record"] == "diagnostic":
                    raise SystemExit(f"{path}: {fact['message']}")
                if fact["record"] == "index":
                    modules.add(fact["module"])
        if len(modules) != 1:
            raise SystemExit(f"Ожидался один модуль для {path}, получено {modules}")
        dest.rename(facts / f"{modules.pop()}-{dest.name}.jsonl")
    subprocess.run(["cargo", "test", "--manifest-path", "app/src-tauri/Cargo.toml",
                    "--locked", "--test", "wikipedia", "--", "--ignored", "--nocapture"],
                   env=dict(os.environ, WIKI_FACTS=str(facts)), check=True)


if __name__ == "__main__":
    main()
