#!/usr/bin/env python3
"""Validation non destructive des artefacts versionnés d’Islansia."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import re
import tomllib

from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parent.parent
EVIDENCE_STATUSES = {
    "logique_testee_hors_session",
    "partiellement_testee_hors_session",
    "partiellement_testee_en_session_jetable",
}
NATIVE_VALIDATIONS = {"not_run", "partial_nested_session"}


def test_defined(source: str, relative: str, name: str) -> bool:
    if relative.endswith(".sh"):
        return re.search(rf"^{re.escape(name)}\(\) \{{", source, re.MULTILINE) is not None
    return re.search(rf"\bfn {re.escape(name)}\(", source) is not None


def load_json(relative: str):
    return json.loads((ROOT / relative).read_text(encoding="utf-8"))


def main() -> None:
    schema = load_json("schemas/config-v1.schema.json")
    default = load_json("config/default.json")
    validator = Draft202012Validator(schema)
    validator.check_schema(schema)
    validator.validate(default)

    for outputs in (
        {"mode": "primary"},
        {"mode": "all"},
        {"mode": "named", "outputs": "DP-1"},
        {"mode": "selected", "outputs": ["DP-1", "HDMI-A-1"]},
    ):
        candidate = json.loads(json.dumps(default))
        candidate["island"]["outputs"] = outputs
        validator.validate(candidate)

    for mutation in (
        lambda value: value.update({"command": "refused"}),
        lambda value: value["island"]["spectrum"].update({"bands": 5}),
        lambda value: value["island"]["spectrum"].update({"max_frequency_hz": 120}),
        lambda value: value.update({"schema_version": 2}),
    ):
        candidate = json.loads(json.dumps(default))
        mutation(candidate)
        assert list(validator.iter_errors(candidate)), "configuration hostile acceptée"

    assert default["extensions"] == {
        "auto_update": "none",
        "plugins_enabled": False,
        "mods_enabled": False,
    }
    assert default["island"]["spectrum"]["max_frequency_hz"] <= 60
    assert default["privacy"]["mask_media_on_lock"]
    assert default["privacy"]["mask_lyrics_on_lock"]
    assert default["privacy"]["mask_notifications_on_lock"]

    versions = tomllib.loads((ROOT / "versions.lock").read_text(encoding="utf-8"))
    assert versions["pleamar"]["runtime_version"] == "0.4.31"
    assert versions["pleamar"]["documentation_example_version"] == "0.4.13"
    for key, relative in (
        ("architecture_sha256", "docs/spec/architecture-pleamar.md"),
        ("audit_sha256", "docs/spec/audit.md"),
    ):
        digest = hashlib.sha256((ROOT / relative).read_bytes()).hexdigest()
        assert digest == versions["documentation"][key], relative

    risks = load_json("docs/risks.json")
    entries = risks["entries"]
    ids = [entry["id"] for entry in entries]
    assert len(entries) == 180
    assert sorted(ids) == list(range(1, 181))
    assert len(set(ids)) == 180
    linked_evidence = 0
    for entry in entries:
        evidence = entry["implementation_evidence"]
        if evidence == "not_revalidated_by_this_repository":
            continue
        assert evidence["status"] in EVIDENCE_STATUSES, entry["id"]
        assert evidence["limits"].strip(), entry["id"]
        assert evidence["verified_on"], entry["id"]
        assert evidence["tests"], entry["id"]
        for reference in evidence["tests"]:
            relative, _, name = reference.partition("::")
            source = (ROOT / relative).read_text(encoding="utf-8")
            assert test_defined(source, relative, name), (
                f"test introuvable pour le risque {entry['id']} : {reference}"
            )
        linked_evidence += 1

    matrix = load_json("docs/support-matrix.json")["entries"]
    assert len(matrix) == 16
    keys = {(entry["feature"], entry["compositor"]) for entry in matrix}
    assert len(keys) == 16
    assert not any(entry["release_claim"] for entry in matrix)
    nested_rows = 0
    for entry in matrix:
        assert entry["native_validation"] in NATIVE_VALIDATIONS, entry
        if entry["native_validation"] == "not_run":
            assert "native_evidence" not in entry, entry
            continue
        proof = entry["native_evidence"]
        for field in ("date", "compositor_version", "engine_version", "mode", "command", "limits"):
            assert str(proof.get(field, "")).strip(), (entry["feature"], entry["compositor"], field)
        assert proof["scenarios"], (entry["feature"], entry["compositor"])
        harness = (ROOT / proof["command"].split()[0]).read_text(encoding="utf-8")
        for scenario in proof["scenarios"]:
            assert re.search(rf"\b(verifier|consigner) {re.escape(scenario)} ", harness), scenario
        nested_rows += 1

    capabilities = load_json("capabilities.json")
    assert capabilities["capabilities"]["complete"] is False
    assert capabilities["evidence"]["wayland_display"] in {"present", "absent"}
    assert capabilities["evidence"]["hyprland_instance"] in {"present", "absent"}
    forbidden = {"password", "secret", "clipboard", "track_title", "lyrics", "personal_path"}
    assert forbidden.isdisjoint(capabilities)

    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    packages = {
        (package["name"], package["version"])
        for package in lock["package"]
    }
    package_names = {name for name, _ in packages}
    for package in lock["package"]:
        if package.get("source", "").startswith("registry+"):
            assert len(package.get("checksum", "")) == 64
        for dependency in package.get("dependencies", []):
            name, separator, version = dependency.rpartition(" ")
            if separator and version[:1].isdigit():
                assert (name, version) in packages, (
                    f"dépendance non fermée : {package['name']} → {dependency}"
                )
            else:
                assert dependency in package_names, (
                    f"dépendance absente : {package['name']} → {dependency}"
                )
    for name, version in (
        ("serde", "1.0.152"),
        ("serde_json", "1.0.96"),
        ("sha2", "0.10.6"),
        ("thiserror", "1.0.40"),
        ("toml", "0.5.11"),
        ("tempfile", "3.8.1"),
        ("clap", "3.2.25"),
    ):
        assert (name, version) in packages, f"verrou absent : {name} {version}"

    print(json.dumps({
        "schema": "valid",
        "output_policies": 4,
        "risk_ids": len(entries),
        "risk_evidence_linked": linked_evidence,
        "support_matrix_rows": len(matrix),
        "support_matrix_partial_nested_session": nested_rows,
        "native_release_claims": 0,
        "cargo_lock_direct_pins": "present",
        "cargo_lock_graph": "closed",
    }, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
