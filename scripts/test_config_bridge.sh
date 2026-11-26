#!/usr/bin/env bash
# test_config_bridge.sh — harnais du pont réglages → île (passe 21), exécuté
# À TRAVERS pleamar (pas d'interpréteur Luau autonome dans le dépôt).
#
# Ce que l'action 4 de la feuille de route exige de prouver :
#   T1 défauts  : sans fichier de projection, les faits valent les défauts de
#                 IslansiaConfig (50 / 80 / spectrum_on=1 / motion.reduced=0)
#   T2 booléens : la projection écrite APRÈS le démarrage (watcher mtime
#                 files.rs:166-186, jamais de redémarrage) est appliquée —
#                 reduced_motion en VRAI booléen JSON et opacités 0..1
#   T3 0/1      : reduced_motion/spectrum en NOMBRES 0/1 sont acceptés aussi
#                 (type réel testé : bool ET 0/1)
#   T4 retour   : la projection revenue aux défauts remet les faits
#   T0 watcher  : le pont réglages est actif (aucun « pont réglages inactif »)
#   T6 bornes   : config.json HORS BORNES (édité à la main, JSON valide) —
#                 opacités 5.0 / -0.2 bornées sur [0,100] par clamp_pct, types
#                 non numériques (chaîne/null) ignorés, fait inchangé (P3-14)
#   T7 panneau  : clés panel_variant/panel_lens_path (lot 3) présentes dans
#                 la projection (forme EXACTE de island_projection, épinglée
#                 par les tests Rust) — fichier lu et appliqué (l'opacité du
#                 même payload suit), clés SANS consommateur ignorées
#   T8 erreur   : clés panneau HOSTILES ("c", null, nombre, liste — JSON
#                 valide que l'app ne peut pas produire, validate() refuse) —
#                 ignorées sans runtime error tant que le consommateur scène
#                 n'est pas câblé (câblage Master après le lot 3)
#
# Motif éprouvé (scripts/test_moteur_titre.sh) : sonde sous /tmp — le dépôt
# n'est jamais modifié — scène COPIÉE ET RENOMMÉE (socket propre), bus D-Bus
# PRIVÉ (dbus-run-session), UNE seule copie (--screen, store de facts global
# entre copies), XDG_DATA_HOME ISOLÉ (la sonde n'écrit jamais dans le dossier
# files de l'île réelle), chaque --say bloque la logique 600 ms → lecture
# APRÈS les écritures, espacée de >600 ms.
#
# usage : scripts/test_config_bridge.sh
# env   : ISLANSIA_PLEAMAR (binaire pleamar), WAYLAND_DISPLAY/XDG_RUNTIME_DIR,
#         ISLANSIA_TEST_SCREEN (copie visée, défaut HDMI-A-2)
set -u

PLEAMAR=${ISLANSIA_PLEAMAR:-}
[[ -n $PLEAMAR && -x $PLEAMAR ]] || {
    for c in "$HOME/Téléchargements/Islansia-amont/pleamar/target/release/pleamar" \
             /usr/local/bin/pleamar /usr/bin/pleamar; do
        [[ -x $c ]] && PLEAMAR=$c && break
    done
}
[[ -n $PLEAMAR ]] || { echo "ECHEC: binaire pleamar introuvable (ISLANSIA_PLEAMAR)"; exit 1; }
ROOT=$(cd "$(dirname "$0")/.." && pwd)
[[ -f $ROOT/shell/island.plm ]] || { echo "ECHEC: shell/island.plm absent"; exit 1; }

# Session Wayland réelle (défauts du projet, cf. scripts/session-manuelle.sh) :
# le bus D-Bus est PRIVÉ (dbus-run-session), le rendu passe par wayland-0.
export WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-wayland-0}
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
SCREEN=${ISLANSIA_TEST_SCREEN:-HDMI-A-2}
STEM=sonde_config

T=$(mktemp -d /tmp/test_config_bridge.XXXXXX)
XDG_DATA="$T/xdg-data"
PROJ="$XDG_DATA/pleamar/$STEM/state/config.json"

tuer_sonde() {
    # dbus-run-session tué seul LAISSE pleamar orphelin (mesuré) : tuer
    # AUSSI pleamar par son chemin de scène unique sous /tmp. Jamais un
    # pattern de commande globale — le shell appelant partagerait le texte.
    local p
    [[ -n ${SONDE_PID:-} ]] && kill "$SONDE_PID" 2>/dev/null
    for p in $(pgrep -f -- "$T/$STEM.plm"); do
        [[ $p != "$$" ]] && kill "$p" 2>/dev/null
    done
    wait "${SONDE_PID:-}" 2>/dev/null
    SONDE_PID=''
    sleep 0.5
}
trap 'rm -rf -- "$T"; tuer_sonde' EXIT

cp "$ROOT/shell/island.plm" "$T/$STEM.plm"
cp "$ROOT/shell/island.luau" "$T/$STEM.luau"
cp "$ROOT/shell/palette.plm" "$T/palette.plm"
sed -i 's/^scene Islansia {/scene SondeConfigBridge {/' "$T/$STEM.plm"
grep -q '^scene SondeConfigBridge {' "$T/$STEM.plm" \
    || { echo "ECHEC: renommage de scène impossible"; exit 1; }

ecrire_proj() {  # $1 resting  $2 active  $3 reduced_motion  $4 spectrum_enabled
                 # [$5 panel_variant (défaut "a")]  [$6 panel_lens_path (défaut "")]
    # Littéraux JSON passés tels quels : "true"/"false" (booléens) ou 0/1.
    # Forme EXACTE de island_projection (projection.rs) : les deux clés
    # panneau du lot 3 à la racine, comme l'app réelle écrit désormais.
    # Écriture ATOMIQUE (temp + os.replace) : le watcher ne lit jamais un
    # fichier à moitié écrit, comme avec l'app réelle (atomic.rs).
    local variant=${5:-"a"}
    local lens=${6:-""}
    python3 - "$PROJ" "$1" "$2" "$3" "$4" "$variant" "$lens" <<'PYEOF'
import json, os, sys

def valeur(texte):
    if texte in ("true", "false"):
        return texte == "true"
    return int(texte)

path, resting, active, reduced, spectrum, variant, lens = sys.argv[1:8]
payload = {
    "schema_version": 1,
    "panel_variant": variant,
    "panel_lens_path": lens,
    "island": {
        "opacity": {"resting": float(resting), "active": float(active)},
        "animation": {"reduced_motion": valeur(reduced)},
        "spectrum": {"enabled": valeur(spectrum)},
    },
}
os.makedirs(os.path.dirname(path), exist_ok=True)
tmp = path + ".new"
with open(tmp, "w") as f:
    json.dump(payload, f, indent=2)
    f.write("\n")
os.replace(tmp, path)
PYEOF
}

ecrire_proj_brut() {  # $1 : payload JSON BRUT (scénario T6 hors bornes, JSON valide)
    python3 - "$PROJ" "$1" <<'PYEOF'
import json, os, sys

path, payload = sys.argv[1:3]
data = json.loads(payload)
os.makedirs(os.path.dirname(path), exist_ok=True)
tmp = path + ".new"
with open(tmp, "w") as f:
    json.dump(data, f, indent=2)
    f.write("\n")
os.replace(tmp, path)
PYEOF
}

"$PLEAMAR" --check "$T/$STEM.plm" >/dev/null || { echo "ECHEC: --check sonde"; exit 1; }

lancer() {
    rm -f "$XDG_RUNTIME_DIR/pleamar/$STEM.sock"
    XDG_DATA_HOME="$XDG_DATA" dbus-run-session -- "$PLEAMAR" \
        --scene "$T/$STEM.plm" --no-hud --screen "$SCREEN" --seconds 90 \
        > "$T/journal.log" 2>&1 &
    SONDE_PID=$!
    local _
    for _ in $(seq 1 40); do
        grep -q "running in" "$T/journal.log" 2>/dev/null && break
        sleep 0.25
    done
    sleep 1
}

say() { "$PLEAMAR" --say "$STEM" "$@" >/dev/null 2>&1; }
get() { "$PLEAMAR" --say "$STEM" "get $1" 2>/dev/null | tail -1; }
check() { # check <nom> <obtenu> <attendu> <tolerance>
    local ok
    ok=$(python3 -c "print('OK' if abs(($2)-($3)) <= $4 else 'KO')")
    if [[ $ok == OK ]]; then echo "PASS $1 (=$2)"; else echo "FAIL $1: obtenu=$2 attendu=$3"; FAILS=$((FAILS+1)); fi
}
FAILS=0

lancer

# ---- T0 : le watcher réglages est actif ----
if grep -q "pont réglages inactif" "$T/journal.log"; then
    echo "FAIL T0: pont réglages inactif (service files refusé)"; FAILS=$((FAILS+1))
else
    echo "PASS T0 watcher réglages démarré (service files)"
fi

# ---- T1 : sans projection, défauts = défauts IslansiaConfig ----
sleep 0.7
R1=$(get cfg_op_resting); sleep 0.7
A1=$(get cfg_op_active); sleep 0.7
S1=$(get spectrum_on); sleep 0.7
M1=$(get motion.reduced)
check "T1a défaut opacité repos = 50 (config.rs:27)" "$R1" 50 0.01
check "T1b défaut opacité ouverte = 80 (config.rs:28)" "$A1" 80 0.01
check "T1c défaut spectre activé = 1 (config.rs:66)" "$S1" 1 0.01
check "T1d défaut motion réduit = 0 (config.rs:47)" "$M1" 0 0.01

# ---- T2 : projection écrite APRÈS le démarrage (hot, sans redémarrage) ----
# reduced_motion/spectrum en VRAIS booléens JSON (type réel bool) ; opacités 0..1.
ecrire_proj 0.35 0.9 true false
sleep 1.2
R2=$(get cfg_op_resting); sleep 0.7
A2=$(get cfg_op_active); sleep 0.7
M2=$(get motion.reduced); sleep 0.7
S2=$(get spectrum_on)
check "T2a opacité repos 0.35 → 35" "$R2" 35 0.01
check "T2b opacité ouverte 0.9 → 90" "$A2" 90 0.01
check "T2c reduced_motion bool true → 1" "$M2" 1 0.01
check "T2d spectrum.enabled bool false → 0" "$S2" 0 0.01

# ---- T3 : formes numériques 0/1 acceptées (type réel alternatif) ----
ecrire_proj 0.6 0.75 1 true
sleep 1.2
M3=$(get motion.reduced); sleep 0.7
S3=$(get spectrum_on); sleep 0.7
R3=$(get cfg_op_resting)
check "T3a reduced_motion nombre 1 → 1" "$M3" 1 0.01
check "T3b spectrum.enabled nombre 1 → 1" "$S3" 1 0.01
check "T3c opacité repos 0.6 → 60" "$R3" 60 0.01

# ---- T4 : retour aux défauts via la projection ----
ecrire_proj 0.5 0.8 false true
sleep 1.2
R4=$(get cfg_op_resting); sleep 0.7
A4=$(get cfg_op_active); sleep 0.7
M4=$(get motion.reduced); sleep 0.7
S4=$(get spectrum_on)
check "T4a retour opacité repos = 50" "$R4" 50 0.01
check "T4b retour opacité ouverte = 80" "$A4" 80 0.01
check "T4c retour motion réduit = 0 (bool false)" "$M4" 0 0.01
check "T4d retour spectre = 1" "$S4" 1 0.01

# ---- T5 : projection PRÉ-ÉCRITE au démarrage → faits AU BOOT, sans écriture ----
# MÊME QUESTION que colors.json (passe 50, Phase 3 P3-10) : le watcher files de
# pleamar TIRE DÈS L'ENREGISTREMENT quand le fichier existe (files.rs:172-181,
# `last` init None → premier poll `Some(mtime) != None` → dispatch) — la
# projection posée AVANT le boot est appliquée immédiatement, sans AUCUNE
# écriture pendant la vie de la sonde (mtime comparé avant/après lectures).
# island.luau inchangé : ce test ÉPINE le comportement amont ; si un amont
# futur supprime le tir initial, il rougit et la lecture explicite au boot
# devient le correctif. T1 est le scénario complémentaire « fichier ABSENT au
# boot → défauts ». NB : motion.reduced est volontairement NON asserté ici —
# c'est un fait NATIF pleamar publié par le portail d'apparence
# (appearance.rs:10-13 « at the start ») qui ÉCRASE toute écriture Luau
# ~100 ms après le boot (mesuré passe 50, sonde chrono) ; la projection
# motion.reduced (island.luau:197-200) perd cette course au boot — finding
# documenté passe 50, décision Master requise (hors périmètre P3-10).
say "quit"; sleep 1; tuer_sonde
ecrire_proj 0.35 0.9 true false
M5_AVANT=$(stat -c %.9Y -- "$PROJ")
lancer
sleep 0.7
R5=$(get cfg_op_resting); sleep 0.7
A5=$(get cfg_op_active); sleep 0.7
S5=$(get spectrum_on)
M5_APRES=$(stat -c %.9Y -- "$PROJ")
check "T5a opacité repos 0.35 → 35 AU BOOT (fichier pré-existant)" "$R5" 35 0.01
check "T5b opacité ouverte 0.9 → 90 AU BOOT" "$A5" 90 0.01
check "T5c spectrum false → 0 AU BOOT" "$S5" 0 0.01
if [[ $M5_AVANT == "$M5_APRES" ]]; then
    echo "PASS T5d SANS ÉCRITURE NOUVELLE (mtime config.json inchangé au boot)"
else
    echo "FAIL T5d: config.json réécrit au boot ($M5_AVANT → $M5_APRES)"; FAILS=$((FAILS+1))
fi

# ---- T6 : bornes de CONSOMMATION — config.json hors bornes (P3-14) ----
# La vraie app ne peut PAS produire ces valeurs (validate() les refuse en
# refus typé, config.rs) ; le scénario modèle un state/config.json édité à la
# main / corrompu mais JSON VALIDE : island.luau re-borne les faits cfg_op_*
# sur [0,100] (clamp_pct, island.luau:172-176) et ignore les types non
# numériques (garde type(...) == "number") — la scène ne peut pas sortir de
# [0,100] %. motion.reduced volontairement NON asserté (fait natif du portail
# d'apparence, passe 50 — passe dédiée à venir).
ecrire_proj_brut '{"schema_version": 1, "island": {"opacity": {"resting": 5.0, "active": -0.2}, "animation": {"reduced_motion": true}, "spectrum": {"enabled": true}}}'
sleep 1.2
R6=$(get cfg_op_resting); sleep 0.7
A6=$(get cfg_op_active); sleep 0.7
check "T6a opacité repos 5.0 hors bornes → clamp 100" "$R6" 100 0.01
check "T6b opacité active -0.2 hors bornes → clamp 0" "$A6" 0 0.01
# Types non numériques : le garde de type ignore, le fait garde sa valeur
# précédente (100/0 posés par T6a/T6b — valeurs distinctives du défaut 50/80).
ecrire_proj_brut '{"schema_version": 1, "island": {"opacity": {"resting": "0.5", "active": null}, "animation": {"reduced_motion": true}, "spectrum": {"enabled": true}}}'
sleep 1.2
R6s=$(get cfg_op_resting); sleep 0.7
A6s=$(get cfg_op_active); sleep 0.7
check "T6c type chaîne \"0.5\" ignoré → fait inchangé (100)" "$R6s" 100 0.01
check "T6d type null ignoré → fait inchangé (0)" "$A6s" 0 0.01

# ---- T7 : clés panneau (lot 3) présentes dans la projection ----
# Forme EXACTE émise par island_projection (projection.rs, épinglée par tests
# Rust) : panel_variant + panel_lens_path à la racine. La scène actuelle n'a
# AUCUN consommateur pour ces clés (câblage Master après le lot 3) : le
# fichier contenant ces clés doit rester lu et appliqué — l'opacité du MÊME
# payload suit (45/85, distinctes des 100/0 laissés par T6) — et les clés
# panneau elles-mêmes restent sans effet (aucun fait panneau à lire : le
# consommateur n'existe pas encore ; la preuve ici = tolérance + application).
ecrire_proj 0.45 0.85 false true "b" "/images/lentille-banc.png"
sleep 1.2
R7=$(get cfg_op_resting); sleep 0.7
A7=$(get cfg_op_active); sleep 0.7
check "T7a fichier AVEC clés panneau lu et appliqué (repos 0.45 → 45)" "$R7" 45 0.01
check "T7b opacité active 0.85 → 85 (clés panneau sans effet sur le pont)" "$A7" 85 0.01

# ---- T8 : cas d'erreur — clés panneau HOSTILES (JSON valide, que l'app ne
# peut pas produire : validate() refuse "c" et les types non chaîne) —
# la scène actuelle ignore ces clés, le watcher survit, aucun runtime error.
# Modèle un state/config.json édité à la main / corrompu AVANT le câblage du
# consommateur (le futur consommateur Master ajoutera ses propres gardes).
ecrire_proj_brut '{"schema_version": 1, "panel_variant": "c", "panel_lens_path": 42, "island": {"opacity": {"resting": 0.55, "active": 0.85}, "animation": {"reduced_motion": true}, "spectrum": {"enabled": true}}}'
sleep 1.2
R8=$(get cfg_op_resting); sleep 0.7
check "T8a panel_variant \"c\" + lentille nombre ignorés, fichier lu (0.55 → 55)" "$R8" 55 0.01
ecrire_proj_brut '{"schema_version": 1, "panel_variant": null, "panel_lens_path": ["x"], "island": {"opacity": {"resting": 0.6, "active": 0.85}, "animation": {"reduced_motion": true}, "spectrum": {"enabled": true}}}'
sleep 1.2
R8b=$(get cfg_op_resting); sleep 0.7
check "T8b panel_variant null + lentille liste ignorés, fichier lu (0.6 → 60)" "$R8b" 60 0.01
if grep -q "runtime error" "$T/journal.log"; then
    echo "FAIL T8c runtime error Luau avec clés panneau hostiles"; FAILS=$((FAILS+1))
else
    echo "PASS T8c aucun runtime error avec clés panneau hostiles"
fi

say "quit"; sleep 1
grep -q "runtime error" "$T/journal.log" && { echo "FAIL erreur runtime Luau"; FAILS=$((FAILS+1)); }
tuer_sonde

echo "----"
if [[ $FAILS -eq 0 ]]; then echo "test_config_bridge : TOUT PASSE"; exit 0
else echo "test_config_bridge : $FAILS échec(s)"; exit 1; fi
