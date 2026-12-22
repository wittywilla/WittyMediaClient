#!/usr/bin/env python3
"""Builds the capabilities tables of docs/PARITY.md from docs/parity/caps-*.txt and the rows' own statuses.

    python3 docs/parity/build.py          writes the tables between the markers in docs/PARITY.md
    python3 docs/parity/build.py --check  fails when a row is in no capability, in two, or the tables are stale

A capability is Done when every row it merges is Done or Yes, Not yet when none works, and Partly otherwise.
"""
import glob, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
DOC = os.path.join(HERE, "..", "PARITY.md")
START, END = "<!-- capabilities -->", "<!-- /capabilities -->"

def rows(text):
    found, section = {}, None
    for line in text.splitlines():
        if line.startswith("### "):
            section = line[4:].strip()
        match = re.match(r"\| ([A-Z0-9]{3}-\d{3}) \|", line)
        if match:
            cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
            word = cells[-1].split()[0].strip("*:,.") if cells[-1] else ""
            state = "done" if word in ("Done", "Yes") else "built" if word == "Built" else "partly" if word == "Partly" else "none" if word == "Not" else "other"
            found[match.group(1)] = (section, state)
    return found

def capabilities():
    caps, prefix = [], None
    for path in sorted(glob.glob(os.path.join(HERE, "caps-*.txt"))):
        for line in open(path, encoding="utf-8"):
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            if line.startswith("@"):
                prefix = line[1:]
                continue
            name, numbers = line.rsplit("|", 1)
            caps.append((prefix, name.strip(), [f"{prefix}-{int(n):03}" for n in numbers.split()]))
    return caps

def main():
    text = open(DOC, encoding="utf-8").read()
    known, caps, problems, seen = rows(text), capabilities(), [], {}
    for prefix, name, ids in caps:
        for row in ids:
            if row not in known:
                problems.append(f"{row} ({name}) is not a row")
            if row in seen:
                problems.append(f"{row} is in two capabilities: {seen[row]} / {name}")
            seen[row] = name
    problems += [f"{row} is in no capability" for row in known if row not in seen]
    if problems:
        sys.exit("\n".join(problems))
    sections, totals = {}, {"done": 0, "built": 0, "partly": 0, "none": 0}
    for number, (prefix, name, ids) in enumerate(caps, 1):
        states = [known[row][1] for row in ids]
        counted = [state for state in states if state != "other"] or ["none"]
        state = "done" if all(s == "done" for s in counted) else "none" if all(s == "none" for s in counted) else "built" if all(s in ("done", "built") for s in counted) else "partly"
        totals[state] += 1
        words = {"done": "Done", "built": "Built, untested", "partly": "Partly", "none": "Not yet"}[state]
        share = f"{sum(s == 'done' for s in states)} of {len(states)} rows proven"
        section = known[ids[0]][0]
        sections.setdefault(section, []).append(f"| C-{number:03} | {name} | {', '.join(ids)} | {words} ({share}) |")
    out = [START, "", f"{len(caps)} capabilities merge the {len(known)} rows: {totals['done']} done, {totals['built']} built untested, {totals['partly']} partly, {totals['none']} not yet.", ""]
    for section, lines in sections.items():
        out += [f"**{section}**", "", "| Capability | What a person can do | Rows it merges | State |", "|---|---|---|---|", *lines, ""]
    out.append(END)
    block = "\n".join(out)
    assert START in text and END in text, "PARITY.md has no capabilities markers"
    new = text[: text.index(START)] + block + text[text.index(END) + len(END):]
    if "--check" in sys.argv:
        sys.exit(0 if new == text else "The capabilities tables are stale: run docs/parity/build.py")
    open(DOC, "w", encoding="utf-8").write(new)
    print(block.splitlines()[2])

main()
