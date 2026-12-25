#
#  check-action-example.py
#  Swift Graph
#
#  Created by Fayrushin Tagir on 2026-12-25.
#

"""Сверка ручного примера B и P2 из ADR 0029 с конкретным events.jsonl."""

from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
EXAMPLE = json.loads((ROOT / "docs/reference/control-flow-actions.json").read_text())
# Строка JSONL → строка Swift, цель, вид основания, строка основания.
CALLS = {
    55: (117, "n30", "api_contract", 117),
    185: (119, "n66", "syntax", 119),
    186: (122, "n84", "switch_case", 121),
    190: (133, "n98", "switch_case", 132),
    211: (71, "n107", "if_true", 70),
    212: (73, "n109", "if_false", 70),
    213: (75, "n113", "syntax", 75),
    205: (49, "n78", "receiver_binding", 45),
    206: (49, "n74", "receiver_binding", 47),
    216: (85, "n64", "syntax", 85),
    217: (86, "n64", "syntax", 86),
    219: (88, "n64", "syntax", 88),
    200: (32, "n64", "syntax", 32),
    199: (28, "n64", "syntax", 28),
}


class ControlFlowExample(unittest.TestCase):
    def line(self, location):
        source = (ROOT / "fixtures/ControlFlow" / location["file"]).read_bytes()
        self.assertEqual(sha256(source).hexdigest(), location["revision"])
        start, end = location["start_byte"], location["end_byte"]
        self.assertTrue(0 <= start < end <= len(source))
        return 1 + source.count(b"\n", 0, start)

    def test_fragment(self):
        data = snapshot.read_bytes()
        self.assertEqual(EXAMPLE["snapshot"], "jsonl:sha256:" + sha256(data).hexdigest())
        records = {i: json.loads(line)["payload"] for i, line in enumerate(data.splitlines(), 1)}
        nodes = {p["id"] for p in records.values() if p["record"] == "node"}
        steps = {s["id"]: s for s in EXAMPLE["steps"]}
        self.assertEqual(len(steps), 8)
        self.assertIn(EXAMPLE["entry"], steps[EXAMPLE["start"]]["nodes"])
        self.assertEqual(steps["select"]["operations"], [55, 185])
        self.assertEqual(records[55]["target"]["node"], records[185]["source"])
        for ref, line in [(195, 12), (197, 17)]:
            self.assertEqual(records[ref]["certainty"], "unresolved")
            self.assertEqual(self.line(records[ref]["location"]), line)
        links = {}
        for step in steps.values():
            self.assertTrue(step["nodes"] and set(step["nodes"]) <= nodes)
            for ref in step["operations"]:
                self.assertNotIn(ref, links)
                links[ref] = (step, step, None)
        for t in EXAMPLE["transitions"]:
            self.assertNotIn(t["edge"], links)
            links[t["edge"]] = (steps[t["from"]], steps[t["to"]], t)
        self.assertEqual(set(links), set(CALLS))
        self.assertEqual(len(EXAMPLE["transitions"]), 7)
        self.assertEqual(len(EXAMPLE["choices"]), 2)
        for choice in EXAMPLE["choices"]:
            at = steps[choice["at"]]
            self.assertIs(links[choice["input"]][1], at)
            self.assertIn("choice.isOn", records[choice["input"]]["evidence"][0]["detail"])
            expected = ([211, 212], 213) if choice["at"] == "branch" else ([205, 206], None)
            self.assertEqual((choice["alternatives"], choice["continuation"]), expected)
            for ref in choice["alternatives"]:
                self.assertIs(links[ref][0], at)
        for ref, (src, dst, transition) in links.items():
            with self.subTest(record=ref):
                call, target, kind, proof = CALLS[ref]
                edge = records[ref]
                self.assertEqual(edge["record"], "execution")
                self.assertEqual(edge["kind"], "event_delivery" if ref == 55 else "call")
                self.assertIn(edge["source"], src["nodes"])
                self.assertEqual(edge["target"]["node"], target)
                self.assertIn(target, dst["nodes"])
                self.assertEqual(self.line(edge["location"]), call)
                certainty = "possible" if ref in (55, 205, 206) else "established"
                self.assertEqual(edge["certainty"], certainty)
                evidence = edge["evidence"]
                if transition:
                    self.assertEqual(transition["certainty"], certainty)
                    condition = transition["condition"]
                    if ref == 213:
                        self.assertIsNone(condition)
                    else:
                        index, = condition["evidence"]
                        evidence = [evidence[index]]
                        if ref in (211, 212, 205, 206):
                            expected = "включён" if ref in (211, 205) else "выключен"
                            self.assertEqual(condition["text"], "Переключатель " + expected)
                self.assertEqual([self.line(e["location"]) for e in evidence
                                  if e["kind"] == kind], [proof])


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Укажите путь к events.jsonl")
    snapshot = Path(sys.argv.pop())
    unittest.main()
