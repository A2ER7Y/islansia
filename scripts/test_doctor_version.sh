#!/usr/bin/env bash
# test_doctor_version.sh — P2-8 (passe 40) : `islansia.sh doctor` ne doit
# annoncer « accepted_only_after_version_verification » QUE si la version du
# binaire pleamar résolu par PATH a RÉELLEMENT été comparée à versions.lock
# (conseil l.1006 : avant la passe 40, un pleamar 0.4.99 factice recevait
# l'acceptation, exit 0 — preuve reproductible du mensonge).
#
# Faux pleamar injecté par PATH (aucun binaire amont requis : tourne partout,
# y compris CI sans Wayland) ; CLI stub via ISLANSIA_CLI (la phase `cli doctor`
# doit réussir sans Rust ni compositeur) ; dépôt COPIÉ dans /tmp (le dépôt
# n'est jamais modifié, ROOT= la copie — versions.lock présent ou absent
# selon le scénario).
#
# Scénarios :
#   T1 match          0.4.31 déclarée / lock 0.4.31 → accepted, exit 0, valeurs verbatim
#   T2 mismatch       0.4.32 déclarée / lock 0.4.31 → refused_version_mismatch, exit 2
#   T3 garbage        sortie --version non conforme  → indeterminate, exit 2
#   T4 délai          --version muet > 5 s           → indeterminate, exit 2
#   T5 absent         aucun pleamar dans PATH        → not_validated_pleamar_absent, exit 0
#                     (skip honnête si un pleamar réel traîne dans /usr/bin)
#   T6 lock absent    versions.lock manquant         → indeterminate, exit 2
#   T7 language       runtime OK, language 0.5/0.4   → refused_version_mismatch, exit 2
# Invariant transversal : JAMAIS d'« accepted » sur un exit non nul.
#
# usage : scripts/test_doctor_version.sh
set -u

ROOT=$(cd "$(dirname "$0")/.." && pwd)
ISLANSIA_SH="$ROOT/islansia.sh"
[[ -f $ISLANSIA_SH ]] || { echo "ECHEC: islansia.sh introuvable"; exit 1; }
command -v timeout >/dev/null 2>&1 || { echo "ECHEC: timeout (coreutils) absent"; exit 1; }

PASS=0
FAIL=0
T=$(mktemp -d /tmp/test_doctor_version.XXXXXX)
trap 'rm -rf -- "$T"' EXIT
mkdir -p "$T/bin" "$T/bin-vide"

# CLI stub : `cli doctor` réussit sans binaire Rust ni détection de compositeur.
printf '#!/bin/sh\nexit 0\n' > "$T/bin/islansia-stub"
chmod +x "$T/bin/islansia-stub"

# Faux pleamar : répond à --version selon le mode, accepte tout --check (exit 0).
# Mode « hang » : `exec sleep 30` remplace le shell du faux binaire — timeout(5)
# du doctor tue alors SLEEP directement (pas d'orphelin) ; ce n'est pas un « mode
# vivant » au sens instance_alive (aucune instance lancée, aucune cmdline à préserver).
faux_pleamar() {  # $1 = match|mismatch|garbage|hang|langmismatch
    cat > "$T/bin/pleamar" <<EOF
#!/bin/bash
case \$1 in
    --version)
        case '$1' in
            match)        printf 'pleamar 0.4.31 · language 0.4\\n' ;;
            mismatch)     printf 'pleamar 0.4.32 · language 0.4\\n' ;;
            langmismatch) printf 'pleamar 0.4.31 · language 0.5\\n' ;;
            garbage)      printf 'pleamar::zero\\n' ;;
            hang)         exec sleep 30 ;;
        esac
        ;;
    *) exit 0 ;;
esac
EOF
    chmod +x "$T/bin/pleamar"
}

# Dépôt isolé : islansia.sh copié (ROOT = la copie), shell/island.plm vide
# (--check est factice), versions.lock copié seulement si demandé.
preparer_depot() {  # $1 = avec_lock|sans_lock
    rm -rf -- "$T/depot"
    mkdir -p "$T/depot/shell"
    cp "$ISLANSIA_SH" "$T/depot/islansia.sh"
    : > "$T/depot/shell/island.plm"
    if [[ $1 == avec_lock ]]; then
        cp "$ROOT/versions.lock" "$T/depot/versions.lock"
    fi
}

verifier() {  # $1 = nom, $2 = exit attendu, $3 = motif requis, $4 = motif interdit,
              # $5 = avec_lock|sans_lock (défaut avec_lock)
    local nom=$1 exit_attendu=$2 requis=$3 interdit=$4 mode_lock=${5:-avec_lock}
    local sortie code=0
    preparer_depot "$mode_lock"
    sortie=$(cd "$T/depot" \
        && PATH="$T/bin:$T/bin-vide:$PATH" ISLANSIA_CLI="$T/bin/islansia-stub" \
        timeout 30 bash "$T/depot/islansia.sh" doctor 2>/dev/null) || code=$?
    if [[ $code -ne $exit_attendu ]]; then
        echo "ECHEC $nom : exit=$code attendu=$exit_attendu — sortie : $sortie"
        FAIL=$((FAIL + 1))
        return 1
    fi
    if [[ -n $requis && $sortie != *"$requis"* ]]; then
        echo "ECHEC $nom : « $requis » absent — sortie : $sortie"
        FAIL=$((FAIL + 1))
        return 1
    fi
    if [[ -n $interdit && $sortie == *"$interdit"* ]]; then
        echo "ECHEC $nom : « $interdit » interdit présent — sortie : $sortie"
        FAIL=$((FAIL + 1))
        return 1
    fi
    echo "PASS $nom (exit=$code) : $sortie"
    PASS=$((PASS + 1))
}

echo "== test_doctor_version.sh — doctor vs versions.lock (passe 40) =="

# T1 match : acceptation SEULEMENT après comparaison réussie, valeurs verbatim.
faux_pleamar match
verifier "T1 match" 0 \
    '{"scene_syntax":"accepted_only_after_version_verification","version_found":"0.4.31","version_expected":"0.4.31","language_found":"0.4","language_expected":"0.4"}' \
    refused_version_mismatch

# T2 mismatch runtime : refus + reflet verbatim des deux valeurs, jamais accepté.
faux_pleamar mismatch
verifier "T2 mismatch" 2 \
    '{"scene_syntax":"refused_version_mismatch","version_found":"0.4.32","version_expected":"0.4.31","language_found":"0.4","language_expected":"0.4"}' \
    accepted_only_after_version_verification

# T3 garbage : sortie non conforme → indéterminé, refus fail-closed.
faux_pleamar garbage
verifier "T3 garbage" 2 \
    '"scene_syntax":"version_verification_indeterminate"' \
    accepted_only_after_version_verification

# T4 délai : --version muet > 5 s → indéterminé, refus fail-closed (~5 s).
faux_pleamar hang
verifier "T4 delai" 2 \
    '"scene_syntax":"version_verification_indeterminate"' \
    accepted_only_after_version_verification

# T5 absent : constat honnête inchangé (exit 0, aucune prétention de vérification).
if PATH="/usr/bin:/bin" command -v pleamar >/dev/null 2>&1; then
    echo "SKIP T5 : un pleamar réel traîne dans /usr/bin — le scénario « absent »
n'est pas reproductible sur cette machine (skip honnête, comme le banc)."
else
    rm -f "$T/bin/pleamar"
    verifier "T5 absent" 0 \
        '{"scene_syntax":"not_validated_pleamar_absent"}' \
        accepted_only_after_version_verification
fi

# T6 lock absent : comparaison impossible → indéterminé, refus fail-closed.
rm -f "$T/bin/pleamar"
cat > "$T/bin/pleamar" <<'EOF'
#!/bin/bash
case $1 in
    --version) printf 'pleamar 0.4.31 · language 0.4\n' ;;
    *) exit 0 ;;
esac
EOF
chmod +x "$T/bin/pleamar"
verifier "T6 lock absent" 2 \
    '"reason":"versions.lock absent ou runtime_version illisible"' \
    accepted_only_after_version_verification sans_lock

# T7 language mismatch : runtime identique, language divergente → refus.
faux_pleamar langmismatch
verifier "T7 language" 2 \
    '"scene_syntax":"refused_version_mismatch","version_found":"0.4.31","version_expected":"0.4.31","language_found":"0.5","language_expected":"0.4"' \
    accepted_only_after_version_verification

echo "== $PASS pass / $FAIL échec =="
[[ $FAIL -eq 0 ]]
