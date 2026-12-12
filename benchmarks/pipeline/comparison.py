"""Check fixed controls and explicitly varied provenance for paired runs."""


def provenance(before, after, model_keys=(), vary=()):
    fields = {"metrics_sha256": None, "runner_sha256": None, "backend_helper_sha256": None, "engine_manifest_sha256": None,
              "platform": None, "machine": None, "python": None,
              "scoring_environment": None, "musicxml_converter": "converter", "cli_sha256": "cli"}
    fields.update({key: "model" for key in model_keys})
    issues, changes = [], []
    for key, variable in fields.items():
        a, b = before.get(key), after.get(key)
        if key == "scoring_environment" and any(
            not isinstance(value, dict) or not all(value.get(name) for name in ("platform", "machine", "python", "mido"))
            for value in (a, b)
        ):
            issues.append("scoring_environment incomplete")
            continue
        if not a or not b:
            issues.append(f"{key} missing")
        elif a != b:
            if variable in vary:
                changes.append({"field": key, "before": a, "after": b})
            else:
                issues.append(f"{key} differs")
    return issues, changes
