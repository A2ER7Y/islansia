#!/usr/bin/env python3
"""Tests de la porte de release de la matrice de support (validate_artifacts.py).

Passe 25 (action 8) : (a) une ligne qui monte au-dessus d'implemented_unvalidated
sans preuve exécutable échoue ; (b) avec une preuve complète (test réel présent
dans la source, date ISO, commande, résultat) elle passe ; (c) un test cité absent
de la source échoue ; (d) la matrice dégradée actuelle passe la porte entière.
"""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))

import validate_artifacts as va  # noqa: E402

RACINE_DEPOT = SCRIPTS.parent
MATRICE_REELLE = RACINE_DEPOT / "docs" / "support-matrix.json"

SOURCE_RS = "crates/islansia-core/src/capability.rs"
CONTENU_RS = "#[test]\nfn test_reference_existe() {\n    assert!(true);\n}\n"
SOURCE_SH = "scripts/harnais_fixture.sh"
CONTENU_SH = "verifier_scenario_reel() {\n    echo ok\n}\n"

PREUVE_COMPLETE = {
    "test": f"{SOURCE_RS}::test_reference_existe",
    "command": "cargo test --workspace --locked",
    "date": "2026-11-13",
    "result": "obtenu : 1 passed ; 0 failed",
}


def racine_fixtures(root: Path) -> Path:
    (root / SOURCE_RS).parent.mkdir(parents=True, exist_ok=True)
    (root / SOURCE_RS).write_text(CONTENU_RS, encoding="utf-8")
    (root / SOURCE_SH).parent.mkdir(parents=True, exist_ok=True)
    (root / SOURCE_SH).write_text(CONTENU_SH, encoding="utf-8")
    return root


def ligne_montante(**modifications) -> dict:
    ligne = {
        "feature": "layer_shell",
        "compositor": "kde_plasma",
        "engine": "pleamar",
        "support": "implemented_native_validated",
        "native_validation": "not_run",
        "release_claim": True,
    }
    ligne.update(modifications)
    return ligne


class PorteMatriceSupport(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.root = racine_fixtures(Path(self._tmp.name))

    def tearDown(self):
        self._tmp.cleanup()

    def test_a_ligne_montante_sans_preuve_echoue(self):
        with self.assertRaises(AssertionError):
            va.verifie_ligne_matrice(ligne_montante(), self.root)

    def test_b_ligne_montante_avec_preuve_complete_passe(self):
        ligne = ligne_montante(release_evidence=dict(PREUVE_COMPLETE))
        va.verifie_ligne_matrice(ligne, self.root)  # ne lève pas

    def test_c_preuve_citant_un_test_absent_echoue(self):
        preuve = dict(PREUVE_COMPLETE, test=f"{SOURCE_RS}::test_absent_de_la_source")
        ligne = ligne_montante(release_evidence=preuve)
        with self.assertRaises(AssertionError):
            va.verifie_ligne_matrice(ligne, self.root)

    def test_date_non_iso_echoue(self):
        preuve = dict(PREUVE_COMPLETE, date="13/11/2026")
        ligne = ligne_montante(release_evidence=preuve)
        with self.assertRaises(AssertionError):
            va.verifie_ligne_matrice(ligne, self.root)

    def test_date_impossible_echoue(self):
        preuve = dict(PREUVE_COMPLETE, date="2026-13-01")
        ligne = ligne_montante(release_evidence=preuve)
        with self.assertRaises(Exception):
            va.verifie_ligne_matrice(ligne, self.root)

    def test_preuve_citant_un_test_de_harnais_shell_passe(self):
        preuve = dict(PREUVE_COMPLETE, test=f"{SOURCE_SH}::verifier_scenario_reel")
        ligne = ligne_montante(release_evidence=preuve)
        va.verifie_ligne_matrice(ligne, self.root)  # ne lève pas

    def test_niveau_inconnu_est_fail_closed(self):
        ligne = ligne_montante(support="supported_promised", release_claim=False)
        with self.assertRaises(AssertionError):
            va.verifie_ligne_matrice(ligne, self.root)

    def test_release_claim_sur_niveau_non_valide_est_refusee(self):
        ligne = {
            "feature": "session_lock",
            "compositor": "hyprland",
            "support": "implemented_unvalidated",
            "native_validation": "not_run",
            "release_claim": True,
        }
        with self.assertRaises(AssertionError):
            va.verifie_ligne_matrice(ligne, self.root)

    def test_d_matrice_actuelle_degradee_passe_la_porte(self):
        matrix = json.loads(MATRICE_REELLE.read_text(encoding="utf-8"))["entries"]
        stats = va.porte_matrice_support(matrix, RACINE_DEPOT)
        self.assertEqual(stats["support_matrix_rows"], 16)
        self.assertEqual(stats["support_matrix_proof_gated"], 0)
        self.assertEqual(stats["native_release_claims"], 0)
        self.assertEqual(stats["support_matrix_partial_nested_session"], 1)

    def test_matrice_avec_niveau_montant_sans_preuve_echoue_a_la_porte(self):
        matrix = json.loads(MATRICE_REELLE.read_text(encoding="utf-8"))["entries"]
        matrix[0]["support"] = "implemented_native_validated"
        with self.assertRaises(AssertionError):
            va.porte_matrice_support(matrix, RACINE_DEPOT)

    def test_matrice_trop_courte_ou_en_double_echoue(self):
        matrix = json.loads(MATRICE_REELLE.read_text(encoding="utf-8"))["entries"]
        with self.assertRaises(AssertionError):
            va.porte_matrice_support(matrix[:-1], RACINE_DEPOT)
        matrix[1]["compositor"] = matrix[0]["compositor"]
        with self.assertRaises(AssertionError):
            va.porte_matrice_support(matrix, RACINE_DEPOT)


if __name__ == "__main__":
    unittest.main()
