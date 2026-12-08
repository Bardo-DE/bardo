#!/usr/bin/env bash
# Every unit of a trusted service, and the drop-in for the portal frontend's own unit, throws away all the loader variables.
# The caller-identity library proves a service at `Full` only when its unit's `UnsetEnvironment=` holds every name of LOADER_VARIABLES (caller-identity-core
# src/facts.rs), and bardo-compositor and the portal backend (bardo-portal) require `Full` for the services they trust: a unit that lacks one
# name is refused at run time, so the screen cannot be shared, the shell is not trusted. The list is the caller-identity library's constant, read from
# its source here; nothing in this repository copies it by hand except the drop-in, which this check compares.
#
#   gate/check-loader-unset.sh [--caller-identity DIR] [--crates DIR] [--table FILE] [--pending FILE] [--dropin FILE]...
#
#   --caller-identity DIR   the caller-identity folder, holding caller-identity-core (default: $BARDO_CALLER_IDENTITY_DIR, then crates/identity of this tree). None: exit 2
#   --crates DIR   the component domain folders (crates/<domain> of this tree), where the unit files are looked for under <domain>/dist, <domain>/dbus and one folder
#                    deeper (<domain>/<group>/dist) (default: crates/ of this tree). A unit whose file is not found is noted and skipped
#   --table FILE     the table of the desktop's programs (default dist/desktop-callers.toml): its `unit` rows are the units checked,
#                    xdg-desktop-portal.service excepted (it is the distro's; its drop-in is checked instead), plus bardo-input-broker.service
#   --pending FILE   units that wait for their own repository to carry the line (default gate/loader-unset-pending.txt: `unit
#                    repository` per line). A unit there that is already complete is a fault (take it off the list); the file is
#                    a debt list and ends empty
#   --dropin FILE    another drop-in to check (e.g. the one an installer staged); session/xdg-desktop-portal.service.d/10-bardo.conf
#                    is always checked
# `UnsetEnvironment=` lines add up; an empty assignment resets the list (systemd.exec(5)); an entry NAME=value does not count.
# Exit: 0 clean, 1 a fault (each printed), 2 usage or no caller-identity library.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
usage() { sed -n '2,/^set -uo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'; }
table="$ROOT/dist/desktop-callers.toml" caller_identity="" crates_dir="$(dirname "$ROOT")/crates" pending="$HERE/loader-unset-pending.txt"
dropins=("$ROOT/session/xdg-desktop-portal.service.d/10-bardo.conf")
while [ $# -gt 0 ]; do
  case "$1" in
    --caller-identity) caller_identity=${2:?}; shift ;;
    --crates) crates_dir=${2:?}; shift ;;
    --table) table=${2:?}; shift ;;
    --pending) pending=${2:?}; shift ;;
    --dropin) dropins+=("${2:?}"); shift ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
  shift
done
command -v python3 >/dev/null || { echo "check-loader-unset: python3 is not installed" >&2; exit 2; }
if [ -z "$caller_identity" ]; then
  for d in "${BARDO_CALLER_IDENTITY_DIR:-}" "$ROOT/../crates/identity"; do
    if [ -n "$d" ] && [ -f "$d/caller-identity-core/src/facts.rs" ]; then caller_identity=$d; break; fi
  done
fi
if [ -z "$caller_identity" ] || [ ! -f "$caller_identity/caller-identity-core/src/facts.rs" ]; then
  echo "check-loader-unset: no caller-identity crate (caller-identity-core/src/facts.rs): give --caller-identity DIR or set BARDO_CALLER_IDENTITY_DIR" >&2
  exit 2
fi
exec python3 -I - "$caller_identity/caller-identity-core/src/facts.rs" "$table" "$crates_dir" "$pending" "${dropins[@]}" <<'PY'
import os
import re
import sys
import tomllib

facts, table, crates_dir, pending_file, *dropins = sys.argv[1:]
src = open(facts, encoding="utf-8").read()
m = re.search(r"pub const LOADER_VARIABLES: \[&str; (\d+)\] = \[(.*?)\];", src, re.S)
if not m:
    sys.exit("check-loader-unset: LOADER_VARIABLES not found in " + facts)
wanted = re.findall(r'"([^"]+)"', m.group(2))
if len(wanted) != int(m.group(1)) or not wanted:
    sys.exit("check-loader-unset: could not read the list from " + facts)


def unset_of(path):
    names = set()
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if line.startswith("UnsetEnvironment="):
            rest = line[len("UnsetEnvironment="):].strip()
            if not rest:
                names = set()
            names.update(rest.split())
    return names


def missing_of(path):
    have = unset_of(path)
    return [n for n in wanted if n not in have]


faults, notes = [], []
pending = {}
if os.path.exists(pending_file):
    for line in open(pending_file, encoding="utf-8"):
        line = line.split("#")[0].split()
        if line:
            pending[line[0]] = line[1] if len(line) > 1 else "?"

units = []
with open(table, "rb") as f:
    for peer in tomllib.load(f).get("peer", []):
        u = peer.get("unit")
        if u and u != "xdg-desktop-portal.service" and u not in units:
            units.append(u)
if "bardo-input-broker.service" not in units:
    units.append("bardo-input-broker.service")  # the input service is not a table row but root runs it and bardo-mouse-gestures trusts the socket

found = {}
for repo in sorted(os.listdir(crates_dir)):
    base = os.path.join(crates_dir, repo)
    if not os.path.isdir(base):
        continue
    for top in [base] + [os.path.join(base, x) for x in sorted(os.listdir(base))]:
        for sub in ("dist", "dbus", os.path.join("dist", "systemd")):
            d = os.path.join(top, sub)
            if os.path.isdir(d):
                for name in os.listdir(d):
                    if name.endswith(".service") and os.path.isfile(os.path.join(d, name)):
                        found.setdefault(name, os.path.join(d, name))

for u in units:
    path = found.get(u)
    if path is None:
        notes.append(f"{u}: no unit file found beside this repository; skipped")
        continue
    miss = missing_of(path)
    if miss and u in pending:
        notes.append(f"{u}: waits for {pending[u]} (still missing {len(miss)}): {path}")
    elif miss:
        faults.append(f"{u} ({path}) does not unset: {' '.join(miss)}")
    elif u in pending:
        faults.append(f"{u} is complete: take it off {pending_file}")
for u in pending:
    if u not in units:
        faults.append(f"{u} is on {pending_file} but is not a unit this check looks at")

for d in dropins:
    if not os.path.isfile(d):
        faults.append(f"{d}: no such drop-in")
        continue
    miss = missing_of(d)
    if miss:
        faults.append(f"{d} does not unset: {' '.join(miss)}")
    elif not re.search(r"^\[Service\]\s*$", open(d, encoding="utf-8").read(), re.M):
        faults.append(f"{d}: no [Service] section")

for n in notes:
    print(f"check-loader-unset: note: {n}")
for f in faults:
    print(f"check-loader-unset: {f}", file=sys.stderr)
if not faults:
    print(f"check-loader-unset: ok ({len(wanted)} variables; {len(units)} units, {len(dropins)} drop-in(s))")
sys.exit(1 if faults else 0)
PY
