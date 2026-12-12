#!/usr/bin/env python3
"""Validation non destructive des artefacts versionnés d’Islansia."""

from __future__ import annotations

import datetime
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
# Porte de release (passe 25, action 8) : niveaux qui ne prétendent AUCUNE
# validation native — ils restent au plafond « implémenté mais non validé » et
# n'exigent pas de preuve exécutable. Toute AUTRE valeur (niveau montant ou
# inconnue) est fail-closed : elle exige une preuve exécutable datée.
NIVEAUX_SANS_PREUVE_NATIVE = {
    "implemented_unvalidated",
    "experimental_unvalidated",
    "external_systemsettings_link_only",
    "not_implemented",
    "unknown",
    "unavailable_at_pinned_commit",
}


def test_defined(source: str, relative: str, name: str) -> bool:
    if relative.endswith(".sh"):
        return re.search(rf"^{re.escape(name)}\(\) \{{", source, re.MULTILINE) is not None
    return re.search(rf"\bfn {re.escape(name)}\(", source) is not None


def load_json(relative: str):
    return json.loads((ROOT / relative).read_text(encoding="utf-8"))


def verifie_preuve_release(root: Path, ligne: dict) -> None:
    """Preuve exécutable d'une ligne prétendant un niveau au-dessus du plafond.

    Refuse une preuve absente, incomplète, indatable ou citant un test absent
    de la source (même mécanisme que les risques : `chemin::nom_de_test`).
    """
    cle = (ligne.get("feature"), ligne.get("compositor"))
    preuve = ligne.get("release_evidence")
    assert isinstance(preuve, dict), (cle, "release_evidence absente")
    for champ in ("test", "command", "date", "result"):
        assert str(preuve.get(champ, "")).strip(), (cle, f"release_evidence.{champ} vide")
    reference = str(preuve["test"])
    relative, _, name = reference.partition("::")
    assert name, (cle, f"référence de test mal formée : {reference}")
    source = (root / relative).read_text(encoding="utf-8")
    assert test_defined(source, relative, name), (
        cle, f"test cité absent de la source : {reference}"
    )
    date = str(preuve["date"])
    assert re.fullmatch(r"\d{4}-\d{2}-\d{2}", date), (cle, f"date non ISO : {date}")
    datetime.date.fromisoformat(date)  # lève si la date est impossible (13e mois, 32e jour…)


def verifie_ligne_matrice(ligne: dict, root: Path) -> None:
    """Porte de release par ligne : niveau ≤ implemented_unvalidated sans preuve,
    sinon preuve exécutable datée obligatoire ; release_claim jamais sur du non validé."""
    cle = (ligne["feature"], ligne["compositor"])
    assert ligne["native_validation"] in NATIVE_VALIDATIONS, ligne
    if ligne["native_validation"] == "not_run":
        assert "native_evidence" not in ligne, ligne
    else:
        preuve = ligne["native_evidence"]
        for champ in ("date", "compositor_version", "engine_version", "mode", "command", "limits"):
            assert str(preuve.get(champ, "")).strip(), (cle, champ)
        assert preuve["scenarios"], cle
        harness = (root / preuve["command"].split()[0]).read_text(encoding="utf-8")
        for scenario in preuve["scenarios"]:
            assert re.search(rf"\b(verifier|consigner) {re.escape(scenario)} ", harness), scenario
    au_dessus_du_plafond = ligne["support"] not in NIVEAUX_SANS_PREUVE_NATIVE
    if au_dessus_du_plafond:
        verifie_preuve_release(root, ligne)
    if ligne.get("release_claim"):
        assert au_dessus_du_plafond, (
            cle, "release_claim refusée : le niveau revendiqué n'a pas de preuve native exigée"
        )


def porte_matrice_support(matrix: list, root: Path) -> dict:
    """Porte de release de la matrice de support : refuse toute montée de niveau
    sans preuve exécutable datée, et toute déclaration de release non prouvée."""
    assert len(matrix) == 16
    cles = {(ligne["feature"], ligne["compositor"]) for ligne in matrix}
    assert len(cles) == 16
    for ligne in matrix:
        verifie_ligne_matrice(ligne, root)
    return {
        "support_matrix_rows": len(matrix),
        "support_matrix_partial_nested_session": sum(
            1 for ligne in matrix
            if ligne["native_validation"] == "partial_nested_session"
        ),
        "native_release_claims": sum(1 for ligne in matrix if ligne.get("release_claim")),
        "support_matrix_proof_gated": sum(
            1 for ligne in matrix
            if ligne["support"] not in NIVEAUX_SANS_PREUVE_NATIVE
        ),
    }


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
    stats_matrice = porte_matrice_support(matrix, ROOT)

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
        **stats_matrice,
        "cargo_lock_direct_pins": "present",
        "cargo_lock_graph": "closed",
    }, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
