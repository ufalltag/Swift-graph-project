#!/usr/bin/env python3
#
#  discovery-source.py
#  Swift Graph
#
#  Created by Fayrushin Tagir on 2026-12-24.
#
"""Read-only MCP for experiment 9.4. Only regular Swift blobs in the pinned tree."""
import json
import subprocess
import sys
import tarfile
from pathlib import Path

SHA = "dfec36ca8bb4656dffb16ec4ab781987478d087a"


def sources():
    repo = Path(__file__).resolve().parents[2] / "wikipedia-ios"
    files = {}
    with subprocess.Popen(["git", "-C", str(repo), "archive", SHA, "--", "*.swift"],
                          stdout=subprocess.PIPE) as git:
        with tarfile.open(fileobj=git.stdout, mode="r|") as archive:
            for entry in archive:
                if entry.isfile() and entry.name.endswith(".swift"):
                    files[entry.name] = archive.extractfile(entry).read().decode().splitlines()
        if git.wait() or len(files) != 1688:
            raise RuntimeError("Unexpected Wikipedia archive")
    return files


def tool(name, description, **properties):
    return dict(name=name, description=description, inputSchema=dict(
        type="object", required=list(properties), additionalProperties=False,
        properties={k: dict(type=v) for k, v in properties.items()}))


TOOLS = [
    tool("grep_swift", "Case-insensitive literal substring in Swift paths and lines. "
         "Up to 50 matches, path:line. Use offset 0 first.", text="string", offset="integer"),
    tool("read_swift", "Read Swift path by inclusive 1-based line range, max 150 lines.",
         path="string", start="integer", end="integer"),
]


def query(files, name, args):
    if name == "grep_swift":
        text, offset = args["text"].casefold(), args["offset"]
        if not text or offset < 0:
            raise ValueError
        matches = []
        for path, lines in files.items():
            if text in path.casefold():
                matches.append(path)
            for n, line in enumerate(lines, 1):
                if text in line.casefold():
                    matches.append(f"{path}:{n}: {line.strip()[:300]}")
        return f"{len(matches)} matches\n" + "\n".join(matches[offset:offset+50])
    if name == "read_swift":
        lines = files[args["path"]]
        start, end = args["start"], args["end"]
        if not 1 <= start <= end:
            raise ValueError
        return "\n".join(f"{n}: {lines[n-1]}" for n in range(start, min(end, len(lines), start+149)+1))
    raise ValueError


def serve(files):
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue
        reply = dict(jsonrpc="2.0", id=request["id"])
        method, params = request["method"], request.get("params", {})
        if method == "initialize":
            reply["result"] = dict(protocolVersion=params["protocolVersion"],
                                   serverInfo=dict(name="swift-source", version="1.0.0"),
                                   capabilities=dict(tools={}))
        elif method == "tools/list":
            reply["result"] = dict(tools=TOOLS)
        elif method == "tools/call":
            try:
                text = query(files, params["name"], params["arguments"])
                failed = False
            except (ValueError, KeyError, TypeError, AttributeError):
                text, failed = "Invalid arguments or unknown Swift path", True
            reply["result"] = dict(isError=failed, content=[dict(type="text", text=text)])
        elif method == "ping":
            reply["result"] = {}
        else:
            reply["error"] = dict(code=-32601, message="Method not found")
        print(json.dumps(reply, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    serve(sources())
