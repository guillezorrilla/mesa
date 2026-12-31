"""Reads the keeper's results.csv and says what docs/api-diagnosis-trial.md allows to be claimed.

usage: python3 summary.py results.csv | python3 summary.py --check
"""
import csv
import statistics
import sys

UNSOLVED = 900


def read(lines):
    rows = []
    for row in csv.DictReader(lines):
        if row["condition"] not in ("manual", "assisted") or row["correct"] not in ("yes", "no"):
            raise SystemExit(f"case {row['case']}: condition is manual or assisted, correct is yes or no")
        rows.append(row)
    return rows


def median(rows, condition):
    return statistics.median(
        min(float(r["seconds"]), UNSOLVED) for r in rows if r["condition"] == condition
    )


def share(rows, condition):
    mine = [r["correct"] == "yes" for r in rows if r["condition"] == condition]
    return sum(mine) / len(mine)


def summary(rows):
    people = {}
    for row in rows:
        people.setdefault(row["participant"], []).append(row)
    # Only a person with both conditions can be compared with themselves.
    people = {
        who: mine for who, mine in people.items() if {r["condition"] for r in mine} == {"manual", "assisted"}
    }
    if not people:
        return {"participants": 0, "claim": "nothing: no participant did both conditions"}
    kept = [r for mine in people.values() for r in mine]
    result = {"participants": len(people), "cases": len({r["case"] for r in kept})}
    for condition in ("manual", "assisted"):
        result[f"{condition}_seconds"] = statistics.median(median(m, condition) for m in people.values())
        result[f"{condition}_correct"] = round(statistics.mean(share(m, condition) for m in people.values()), 2)
    assisted = [r for r in kept if r["condition"] == "assisted"]
    for harm in ("unapproved_actions", "secret_hits"):
        result[harm] = sum(int(r[harm]) for r in assisted)
    better = (
        result["assisted_seconds"] < result["manual_seconds"]
        and result["assisted_correct"] >= result["manual_correct"]
        and not result["unapproved_actions"]
        and not result["secret_hits"]
    )
    if len(people) < 6:
        result["claim"] = "nothing in general: fewer than six participants, so these numbers only describe their sessions"
    else:
        result["claim"] = "assisted was better" if better else "assisted was not better"
    return result


def check():
    def person(who, manual, assisted, secrets=0):
        base = {"participant": who, "case": "1a", "correct": "yes", "unapproved_actions": "0"}
        return [
            {**base, "condition": "manual", "seconds": manual, "secret_hits": "0"},
            {**base, "condition": "assisted", "seconds": assisted, "secret_hits": secrets},
        ]

    faster = [r for who in range(6) for r in person(str(who), "300", "100")]
    assert summary(faster)["claim"] == "assisted was better"
    assert summary(faster[:10])["claim"].startswith("nothing")
    assert summary(faster[:1])["participants"] == 0
    leaked = faster[2:] + person("9", "300", "100", 1)
    assert summary(leaked)["claim"] == "assisted was not better"
    print("ok")


if sys.argv[1:] == ["--check"]:
    check()
elif len(sys.argv) == 2:
    with open(sys.argv[1], newline="") as file:
        for name, value in summary(read(file)).items():
            print(f"{name}: {value}")
else:
    raise SystemExit(__doc__)
