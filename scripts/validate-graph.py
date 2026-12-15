#
#  validate-graph.py
#  Swift Graph
#
#  Created by Fayrushin Tagir on 2026-12-12.
#

"""Compare exported test graphs with the manually annotated call sites."""

from collections import defaultdict
from datetime import date
from dataclasses import dataclass, replace
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SHA = "dfec36ca8bb4656dffb16ec4ab781987478d087a"

# Transcription of fixtures/ControlFlow/README.md and docs/reference/search-open-article.md.
# ID, call site, source, target, transition, certainty, boundary. One ID may span
# several records. A declaration starts at its first attribute (L40 and A208).
FILES = {
    "S": "Scenarios.swift", "V": "ExamplesViewController.swift",
    "R": "WMFSearchResultRow.swift", "M": "WMFSearchResultsViewModel.swift",
    "F": "SearchResultsViewController+ResultsList.swift", "P": "SearchViewController.swift",
    "I": "InsertLinkViewController.swift", "L": "LinkCoordinator.swift",
    "A": "ArticleCoordinator.swift", "C": "ArticleViewController.swift",
    "D": "MWKDataStore.m", "H": "ArticleFetcher.swift",
}
HOLDOUT = "docs/reference/clear-history.md"
history = Path(ROOT, HOLDOUT).read_text()
FILES.update(re.findall(r"^- ([A-Z]) = (?:.*/)(.+[.]swift)$", history, re.M))
S2 = "\n".join(" ".join(line.strip("|").split("|")) for line in history.splitlines()
               if line.startswith("| H"))
CONTROL = """
P1.1 S39 S37 S28 call established internal
P2.1 S49 S42 S32 call possible internal
P2.2 S49 S42 S28 call possible internal
O.1 S66 S64 S59 call established internal
C.1 S102 S101 UIView.animate(withDuration:animations:completion:) call established external
C.2 S102 S101 S102 register_callback established external
C.3 S104 S101 S104 register_callback established external
C.4 S102 UIView.animate(withDuration:animations:completion:) S102 invoke_callback possible external
C.5 S104 UIView.animate(withDuration:animations:completion:) S104 invoke_callback possible external
C.6 S105 S104 S109 call established internal
A.1 V129 V117 Task.init(name:priority:operation:) call established external
A.1 V129 V117 V129 register_callback established external
A.2 V129 Task.init(name:priority:operation:) V129 async_start possible external
A.3 V130 V129 S90 call established internal
A.4 S92 S90 Task.yield() call established external
A.5 S93 S90 S96 call established internal
B.1 S71 S69 S85 call established internal
B.2 S73 S69 S86 call established internal
B.3 S75 S69 S88 call established internal
L.1 S80 S78 S87 call established internal
L.2 S81 S79/body S79/header loop_back established internal
L.3 S82 S78 S88 call established internal
E.1 V82 UIViewController.viewDidAppear V82 event_delivery possible external
E.1 V84 V82 S11 call established internal
E.2 V46 V20 V92 register_callback established external
E.2 V92 UIControl.touchUpInside V92 event_delivery possible external
E.2 V94 V92 S37 call established internal
E.3 V56 V20 V97 register_callback established external
E.3 V57 V20 UIView.addGestureRecognizer call established external
E.3 V97 UIGestureRecognizer.action V97 event_delivery possible external
E.3 V99 V97 S11 call established internal
E.4 V62 V20 V117 register_callback established external
E.4 V117 UITableViewDelegate.didSelectRowAt V117 event_delivery possible external
E.4 V141 V117 V145 call established internal
E.5 V78 V20 V102 register_callback established external
E.5 V139 V117 NotificationCenter.post call established external
E.5 V139 NotificationCenter.post NotificationCenter.ControlFlow.refreshed publish_event possible external
E.5 V102 NotificationCenter.ControlFlow.refreshed V102 event_delivery possible external
E.5 V103 V102 S11 call established internal
"""
WIKI = """
E01 R30 SwiftUI.Button R30 event_delivery possible external
E02 R31 R30 M438 call established internal
E03 M441 M438 F44 invoke_callback established internal
E04 F53 F44 F100 call established internal
E05 F106 F100 P149 invoke_callback established internal
E06 P164 P149 L40 call established internal
E07 L58 L40 A208 call established internal
E08 A220 A208 C230 call established internal
E09 C232 C230 D1028 call possible internal
E10 D1030 D1028 D995 call possible internal
E11 A231 A208 Task.init(name:priority:operation:) call established external
E11 A231 A208 A231 register_callback established external
E11 A231 Task.init(name:priority:operation:) A231 async_start possible external
E12 A232 A231 A32 call established internal
E13 A234 A231 Task.init(name:priority:operation:) call established external
E13 A234 A231 A234 register_callback established external
E13 A234 Task.init(name:priority:operation:) A234 async_start possible external
E14 A257 A234 UINavigationController.pushViewController(_:animated:) call established external
E15 C506 UIViewController.viewWillAppear C506 event_delivery possible external
E16 C510 C506 C732 call established internal
E17 C736 C732 C739 call established internal
E18 C742 C739 C1668 call established internal
E19 C1678 C1668 C742 invoke_callback established internal
E20 C744 C742 C898 call established internal
E21 C903 C898 H348 call established internal
E22 C917 C898 WKWebView.load(_:) call established external
"""


# Expected base names from the reference declarations. Lines distinguish
# overloads, implementations of open(trace:) and the two start() methods.
SYMBOLS = {
    "P604": "deleteButtonPressed", "P620": "deleteAll", "B5": "clearReadHistory",
    "B44": "removeFromReadHistoryWithoutSaving", "T24": "showError", "W149": "init",
    "W284": "deleteAllPageViewsCategoriesAndTopics", "Y91": "init", "Y933": "deletePersonalizedData",
    "S11": "record", "S28": "open", "S32": "open", "S37": "fixed", "S42": "dynamic",
    "S59": "present", "S64": "overridden", "S69": "branch", "S78": "loop",
    "S85": "accepted", "S86": "rejected", "S87": "visit", "S88": "finished",
    "S90": "asynchronous", "S96": "resumed", "S101": "run", "S109": "completed",
    "V20": "viewDidLoad", "V82": "viewDidAppear", "V92": "fixedTapped",
    "V97": "gestureTapped", "V102": "didRefresh", "V117": "tableView", "V145": "selectedItem",
    "M438": "tap", "F100": "openArticle", "L40": "start", "A208": "start",
    "A32": "trackArticleTab", "C230": "init", "C506": "viewWillAppear",
    "C732": "loadIfNecessary", "C739": "load", "C1668": "setupPageContentServiceJavaScriptInterface",
    "C898": "loadPage", "H348": "mobileHTMLRequest",
    "D1028": "fetchOrCreateArticleWithURL:", "D995": "fetchOrCreateArticleWithURL:inManagedObjectContext:",
}


def expected_node(key, events):
    if key in SYMBOLS:
        return "method", SYMBOLS[key]
    if key in {"P118", "P612", "P628", "B11", "S102", "S104", "V129", "R30", "F44", "P149", "A231", "A234", "C742"}:
        return "closure", "{}"
    if key in {"S79/header", "S79/body"}:
        return ("loop_header", "for") if key.endswith("header") else ("loop_body", "for body")
    return ("event" if key in events else "external_operation"), key


@dataclass(frozen=True)
class Edge:
    site: str
    source: str
    target: str
    kind: str
    certainty: str
    boundary: str
    evidence: str = ""
    reference: str = ""

    def describe(self):
        return f"{self.source} → {self.target} · {self.kind} · {self.certainty} · {self.boundary}"


def location(key):
    match = re.fullmatch(r"([A-Z])(\d+)", key)
    return f"{FILES[match[1]]}:{match[2]}" if match else key


def read_graph(path, root):
    rows = [json.loads(line)["payload"] for line in path.read_text().splitlines()]
    aliases = {name: key for key, name in FILES.items()}
    texts = {}

    def site(loc):
        file = loc["file"]
        if file not in texts:
            data = (root / file).read_bytes()
            if sha256(data).hexdigest() != loc["revision"]:
                raise ValueError(f"Изменилась ревизия {file}")
            texts[file] = data
        line = texts[file].count(b"\n", 0, loc["start_byte"]) + 1
        return aliases.get(Path(file).name, file + ":") + str(line)

    nodes = {}
    labels = defaultdict(set)
    for row in rows:
        if row["record"] != "node":
            continue
        key = site(row["declaration"]) if row.get("declaration") else row["name"]
        key += {"loop_body": "/body", "loop_header": "/header"}.get(row["kind"], "")
        nodes[row["id"]] = key
        labels[key].add((row["module"], row["kind"], row["name"]))

    edges = []
    for row in rows:
        if row["record"] != "execution":
            continue
        target = row["target"]
        dest = nodes[target["node"]] if "node" in target else "? " + target["reason"]
        proof = ", ".join(e["kind"] + "@" + site(e["location"]) for e in row["evidence"])
        edges.append(Edge(site(row["location"]), nodes[row["source"]], dest, row["kind"],
                          row["certainty"], "external" if row["external_implementation"] else "internal",
                          proof, target.get("reference", "")))
    return labels, edges


MISSING = "Пропуски"
FALSE = "Ложные связи"
OVER = "Завышенная определённость"
UNKNOWN = "Неразрешённые цели"
OTHER = "Другие расхождения"
CONTEXT = "Другой контекст"
MATCH = "Совпадения"
CATEGORIES = (MISSING, FALSE, OVER, UNKNOWN, OTHER, CONTEXT, MATCH)


def compare(table, edges):
    """Match by site and both endpoints before comparing certainty."""
    expected = defaultdict(list)
    for row in table.strip().splitlines():
        key, *fields = row.split()
        edge = Edge(*fields)
        expected[edge.site].append((key, edge))

    results = defaultdict(list)
    for site, group in expected.items():
        remaining = [e for e in edges if e.site == site]
        for key, want in group:
            found = next((e for e in remaining if (e.source, e.target, e.kind) ==
                          (want.source, want.target, want.kind)), None)
            if found is None:
                candidates = [e for e in remaining if e.source == want.source
                              and e.certainty == "unresolved"]
                if len(group) > 1:
                    candidates = [e for e in candidates if e.kind == want.kind]
                if len(candidates) > 1:
                    # Nested calls can share a line with a registration.
                    name = want.target.removesuffix(".init").split(".")[-1]
                    candidates = [e for e in candidates if
                                  e.reference.split("(")[0].split(".")[-1] == name]
                unresolved = next(iter(candidates), None)
                status = UNKNOWN if unresolved else MISSING
                found = unresolved
            elif (want.certainty, found.certainty) == ("possible", "established"):
                status = OVER
            elif (want.certainty, want.boundary) != (found.certainty, found.boundary):
                status = OTHER
            else:
                status = MATCH
            if found:
                remaining.remove(found)
            results[status].append((key, site, want.describe(), found))
        for extra in remaining:
            if extra.certainty == "unresolved" and site == "R30":
                # SwiftUI modifier chain starts at Button, not at delivery of its action.
                continue
            if ((site, extra.source, extra.target, extra.kind, extra.certainty) ==
                    ("F106", "F100", "I54", "invoke_callback", "possible")
                    and "receiver_binding@I47" in extra.evidence.split(", ")):
                status = CONTEXT
            else:
                status = FALSE if extra.certainty != "unresolved" else UNKNOWN
            ids = ", ".join(key for key, _ in group)
            results[status].append((ids, site, "Дополнительного ребра нет", extra))
    return results


def negative_control(edges):
    # Mutate only copies of the observed P2.1 edge. Never change analyzer or fixture.
    remote = Edge("S49", "S42", "S32", "call", "possible", "internal")
    matches = [e for e in edges if replace(e, evidence="") == remote]
    if len(matches) != 1:
        return []
    actual = matches[0]
    # Other genuine regressions must not invalidate this isolated experiment.
    edges = [actual]
    oracle = "P2.1 S49 S42 S32 call possible internal"
    without = edges.copy()
    without.remove(actual)
    cases = (
        (MISSING, without),
        (FALSE, edges + [replace(actual, target="S24")]),
        (OVER, without + [replace(actual, certainty="established")]),
    )
    checks = []
    for expected, modified in cases:
        diff = compare(oracle, modified)
        if len(diff[expected]) != 1 or diff[expected][0][1] != "S49" or any(
            diff[c] for c in CATEGORIES if c not in (MATCH, expected)
        ):
            raise ValueError(f"Контроль P2.1 не прошёл: {expected}")
        checks.append((expected, diff[expected][0]))
    return checks


def format_row(item):
    key, site, want, found = item
    actual = found.describe() if found else "нет ребра"
    proof = found.evidence if found else "—"
    return f"| {key} | {location(site)} | {want} | {actual} | {proof} |"


def table_lines(items):
    return ["| ID | Место | Ожидалось | Получено | Основания |", "|---|---|---|---|---|",
            *(format_row(item) for item in items)]


def report(run):
    wiki_log = (run / "wikipedia.log").read_text()
    if not wiki_log.startswith(SHA + " "):
        raise ValueError("Нет подтверждения SHA из check-wikipedia.py")
    lines = [f"<!--\n  report.md\n  Swift Graph\n\n  Created by Fayrushin Tagir on {date.today()}.\n-->",
             "", "# Сверка Swift Graph", "", f"Wikipedia S1 и S2 `{SHA}`",
             "", "Для каждого ID проверяются все размеченные переходы. Числа разделов относятся к рёбрам.",
             "", "Адреса обозначают файл и первую строку объявления или атрибута.",
             "Внешние узлы обозначены именем API или события.",
             "", " · ".join(f"{key} = {name}" for key, name in FILES.items())]
    issues = []
    for title, oracle, snapshot, root, reference in [
        ("ControlFlow", CONTROL, "events", "fixtures/ControlFlow", "fixtures/ControlFlow/README.md"),
        ("Wikipedia S1", WIKI, "wikipedia", "DerivedData/wikipedia-source", "docs/reference/search-open-article.md"),
        ("Wikipedia S2", S2, "wikipedia", "DerivedData/wikipedia-source", HOLDOUT),
    ]:
        ids = set(re.findall(r"^\| ([A-Z]\d*\.?\d+) \|", Path(reference).read_text(), re.M))
        if ids != {r.split()[0] for r in oracle.strip().splitlines()}:
            raise ValueError(f"Проверьте ID разметки {reference}")
        nodes, edges = read_graph(run / (snapshot + ".jsonl"), Path(root))
        results = compare(oracle, edges)
        lines.extend(["", f"## {title} · {len(ids)} ID", "", "### Узлы", "",
                      "| Место | Ожидалось | Получено | Итог |", "|---|---|---|---|"])
        rows = [row.split() for row in oracle.strip().splitlines()]
        events = {row[2] for row in rows if row[4] == "event_delivery"}
        for key in sorted({s for row in rows for s in row[2:4]}):
            kind, name = expected_node(key, events)
            actual = sorted(nodes[key])
            ok = any(k == kind and (n == name or (k == "method" and n.split("(")[0] == name))
                     for _, k, n in actual)
            label = ", ".join(" ".join(n) for n in actual) or "нет узла"
            sites = sorted({location(row[1]) for row in rows if key in row[2:4]})
            address = key if ok else f"{key} ({', '.join(sites)})"
            lines.append(f"| {address} | {kind} {name} | {label} | {'OK' if ok else 'проверить'} |")
            if not ok and oracle == CONTROL:
                issues.append(key)
        for category in (FALSE, OVER):
            if results[category]:
                issues.append(f"{title} — {category}")
        if oracle == CONTROL and any(results[c] for c in (MISSING, UNKNOWN, OTHER)):
            issues.append("Расхождение ControlFlow")
        for category in CATEGORIES:
            items = results[category]
            lines.extend(["", f"### {category} · {len(items)}", ""])
            lines.extend(table_lines(items) if items else ["Нет."])
        if oracle == CONTROL:
            controls = edges

    output = run / "report.md"
    lines += ["", "## Контроль P2.1 на изменённых копиях, вне результатов анализа", ""]
    checks = negative_control(controls)
    if not checks:
        lines.append("Контроль пропущен. Проверьте исходную P2.1 на Scenarios.swift:49 в разделе ControlFlow.")
        issues.append("P2.1 — нет единственной исходной цели possible на Scenarios.swift:49")
    for category, item in checks:
        lines.extend([f"### {category}", "", *table_lines([item]), ""])
    output.write_text("\n".join(lines).rstrip() + "\n")
    print(output, flush=True)
    if issues:
        raise SystemExit(", ".join(issues))


def main():
    os.chdir(ROOT)
    run = Path(tempfile.mkdtemp(prefix="validation.", dir="DerivedData")).resolve()
    print(run, flush=True)
    env = dict(os.environ, SWIFT_GRAPH_VALIDATION_DIR=str(run))
    failures = []
    for name, command in [
        ("events", ["sh", "scripts/check-events.sh"]),
        ("dispatch", ["sh", "scripts/check-dispatch.sh"]),
        ("wikipedia", [sys.executable, "scripts/check-wikipedia.py"]),
    ]:
        log = run / (name + ".log")
        with log.open("w") as stream:
            result = subprocess.run(command, env=env, stdout=stream, stderr=subprocess.STDOUT)
        print(name, result.returncode, log, flush=True)
        if result.returncode:
            failures.append(name)
    if all((run / file).exists() for file in ("events.jsonl", "wikipedia.jsonl")):
        report(run)
    else:
        raise SystemExit("Нет обоих снимков для сравнения. Проверьте журналы запуска.")
    if failures:
        raise SystemExit("Не прошли проверки: " + ", ".join(failures))


if __name__ == "__main__":
    main()
