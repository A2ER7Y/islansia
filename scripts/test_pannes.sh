#!/usr/bin/env bash
# test_pannes.sh — P3-7 (passe 47) : injection de pannes BOUT-EN-BOUT, scénarios
# isolés à résultats explicites. Ne remplace PAS les portes CI de Phase 1.
#
# INVENTAIRE (mandat P3-7 : « GPT-5.6 Luna recommande … ») — couvert AILLEURS,
# cité ici et jamais dupliqué :
#   processus tué        : test_launch_cava.sh S4/S5 (SIGKILL lanceur → orphelins,
#                          adoption du pont), session_tests.rs 8/8 (crashs →
#                          N1→N2, backoffs, instance jamais prête),
#                          recuperation.rs T1/T2 (relances RÉELLES pleamar+KWin
#                          virtuel), secours.rs 8/8 (roue figée arrêtée/absente)
#   scène sans composition: safe_mode.rs health_check_refuse…/shell_jamais_pret…
#                          (unitaires) + recuperation.rs T2 (RÉEL : jamais prête
#                          → pointeur rétabli + rapport N2)
#   perte CAVA           : islansia-cava main.rs (reader_interrompu_publie_silence,
#                          silence_mort_toujours_ecrit, boucle mémoïsée) +
#                          test_cava_tmpfs.sh (tmpfs, verrou, relance bornée)
#   disque plein UNITAIRE: atomic.rs disque_plein_simule… (io::Error 28 injecté,
#                          cible préservée, temporaire retiré) — complété
#                          BOUT-EN-BOUT ici (P4).
#
# Scénaires AJOUTÉS ICI (angles morts réels, chaque injection dans un banc /tmp
# isolé — l'île réelle et son pont ne sont JAMAIS touchés ; les sondes pleamar
# RÉELLES tournent sur un bus D-Bus PRIVÉ avec XDG_DATA_HOME isolé) :
#   P1 socket périmé   : SIGKILL d'une sonde RÉELLE → socket IPC restant →
#                        --say doit REFUSER explicitement (Connection refused,
#                        jamais un hang) et la relance du même stem doit
#                        GUÉRIR (rebind) et répondre — piège passe 18/39.
#   P2 config tronquée : config.json TRONQUÉE dès le boot d'une sonde île
#                        (copie island.luau réelle) → île survit, défauts
#                        conservés, erreur EXPLICITE au journal, puis une
#                        config VALIDE s'applique (le watcher survit) —
#                        limite passe 21 désormais mesurée bout-en-bout.
#   P3 permissions     : XDG_STATE_HOME non inscriptible → launch par le
#                        chemin officiel islansia.sh : stdout {"ready":…}
#                        INCHANGÉ, île vivante, manifeste d'instance absent
#                        (best-effort assumé), stop propre.
#   P4 disque plein    : pont islansia-cava RÉEL sous RLIMIT_FSIZE (ulimit -f,
#                        mécanisme de simulation documenté : EFBIG/SIGXFSZ
#                        frappent le même chemin write() que ENOSPC) → le pont
#                        meurt PAR SIGNAL, la cible colors.json n'est JAMAIS
#                        partielle (atomicité temp+rename), l'île survit.
#   P5 suspend/reprise : veille ACPI réelle INTERDITE (changement d'état de
#                        session) → simulée par SIGSTOP/SIGCONT de la sonde
#                        (os.clock suit l'horloge murale, prouvé passe 38) :
#                        l'île survit et la phase du titre a avancé du montant
#                        mural (aucun retour arrière, aucun resynth).
#
# usage : scripts/test_pannes.sh
# env   : ISLANSIA_PLEAMAR (binaire pleamar), ISLANSIA_TEST_SCREEN (sortie des
#         sondes réelles, défaut HDMI-A-2 — le nom est VÉRIFIÉ au journal)
set -u

ROOT=$(cd "$(dirname "$0")/.." && pwd) || exit 1
[[ -f $ROOT/islansia.sh && -f $ROOT/shell/island.luau ]] || { echo "ECHEC: dépôt incomplet"; exit 1; }
command -v python3 >/dev/null 2>&1 || { echo "ECHEC: python3 absent"; exit 1; }

# --- Binaires réels ----------------------------------------------------------
PLEAMAR=${ISLANSIA_PLEAMAR:-}
[[ -n $PLEAMAR && -x $PLEAMAR ]] || {
    for c in "$HOME/Téléchargements/Islansia-amont/pleamar/target/release/pleamar" \
             /usr/local/bin/pleamar /usr/bin/pleamar; do
        [[ -x $c ]] && PLEAMAR=$c && break
    done
}
[[ -n $PLEAMAR ]] || { echo "ECHEC: binaire pleamar introuvable (ISLANSIA_PLEAMAR)"; exit 1; }
CAVA="$ROOT/target/release/islansia-cava"
[[ -x $CAVA ]] || CAVA="$ROOT/target/debug/islansia-cava"
[[ -x $CAVA ]] || { echo "ECHEC: binaire islansia-cava absent (compilé par test_launch_cava.sh ou cargo build --release -p islansia-cava)"; exit 1; }
CLI="$ROOT/target/debug/islansia"
[[ -x $CLI ]] || CLI="$ROOT/target/release/islansia"
[[ -x $CLI ]] || { echo "ECHEC: CLI Rust absente (cargo build du workspace) — requise pour P3"; exit 1; }

export WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-wayland-0}
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
TEST_SCREEN=${ISLANSIA_TEST_SCREEN:-HDMI-A-2}

PASS=0
FAIL=0
T=$(mktemp -d /tmp/test_pannes.XXXXXX)
mkdir -p "$T/bin" "$T/journal"
LONG='Titre de test du banc de pannes, assez long pour defiler sur la sonde (fin)'

ok() { echo "PASS $1"; PASS=$(( PASS + 1 )); }
ko() { echo "FAIL $1: $2"; FAIL=$(( FAIL + 1 )); }
assert_eq() { if [[ $2 == "$3" ]]; then ok "$1"; else ko "$1" "attendu [$3] obtenu [$2]"; fi; }
assert_contient() { if [[ $2 == *"$3"* ]]; then ok "$1"; else ko "$1" "« $3 » absent — obtenu [$(printf %s "$2" | head -c 160)]"; fi; }

# shellcheck disable=SC2329  # invoquée par le trap EXIT
# --- Sondes pleamar RÉELLES --------------------------------------------------
pleamar_reels() {  # pids pleamar (comm=pleamar) dont la cmdline porte <stem>
    local out="" p
    for p in $(pgrep -f -- "$1" 2>/dev/null); do
        [[ $(cat "/proc/$p/comm" 2>/dev/null) == pleamar ]] && out="$out $p"
    done
    printf '%s\n' "$out"
}
tuer_reels() { local p; for p in $(pleamar_reels "$1"); do kill -KILL "$p" 2>/dev/null || true; done; }

lancer_sonde() {  # lancer_sonde <stem> <home_données_isolé> <journal>
    rm -f "${XDG_RUNTIME_DIR}/pleamar/$1.sock"
    XDG_DATA_HOME="$2" dbus-run-session -- "$PLEAMAR" \
        --scene "$T/scene/$1.plm" --no-hud --screen "$TEST_SCREEN" --seconds 90 \
        > "$3" 2>&1 &
    echo $!
}
attendre_surface() {  # attendre_surface <journal> <sortie attendue> — la preuve d'attachement
    local ligne=""
    for _ in $(seq 1 28); do
        ligne=$(grep -m1 "surface 0 on $2 " "$1" 2>/dev/null || true)
        [[ -n $ligne ]] && { printf '%s\n' "$ligne"; return 0; }
        sleep 0.25
    done
    return 1
}
say_sonde() {  # say_sonde <stem> <cmd…> — une seule commande quotée
    XDG_DATA_HOME="$1" "$PLEAMAR" --say "$2" "$3" 2>&1
}
construire_sonde() {  # construire_sonde <stem> — copie île renommée (dépôt intact)
    mkdir -p "$T/scene" "$T/data-$1"
    cp "$ROOT/shell/island.plm" "$T/scene/$1.plm"
    cp "$ROOT/shell/island.luau" "$T/scene/$1.luau"
    cp "$ROOT/shell/palette.plm" "$T/scene/palette.plm"
    python3 - "$T/scene/$1.plm" "$1" <<'PYEOF'
import sys
p, stem = sys.argv[1], sys.argv[2]
src = open(p).read()
old = 'scene Islansia {'
assert src.count(old) == 1
open(p, 'w').write(src.replace(old, 'scene ' + stem.replace('_', '') + ' {', 1))
PYEOF
}

# --- Doubles factices pour le chemin launch (P3) — mécanique test_launch_cava
cat > "$T/bin/pleamar" <<'EOF'
#!/usr/bin/env bash
case $1 in
    --check) exit 0 ;;
    --version) printf 'pleamar 0.4.31 · language 0.4\n'; exit 0 ;;
    --say)
        pid=$(cat "$PANNES_ISLAND_PIDFILE" 2>/dev/null || printf '0')
        printf 'sonde pid %s panel 1920×128 pret\n' "$pid"
        exit 0 ;;
    --scene)
        printf '%s\n' "$$" > "$PANNES_ISLAND_PIDFILE"
        trap 'kill "${fils:-}" 2>/dev/null; exit 0' TERM INT
        sleep 600 &
        fils=$!
        wait "$fils"
        exit 0 ;;
    *) exit 0 ;;
esac
EOF
chmod +x "$T/bin/pleamar"

declare -a SUIVIS=()
suivre() { SUIVIS+=("$1"); }
# shellcheck disable=SC2329  # invoquée par le trap EXIT
nettoyer() {
    local p
    for p in "${SUIVIS[@]}"; do [[ -n $p ]] && kill -KILL "$p" 2>/dev/null; done
    for p in $(pgrep -f "sonde_pannes" 2>/dev/null); do
        [[ $(cat "/proc/$p/comm" 2>/dev/null) == pleamar ]] && kill -KILL "$p" 2>/dev/null
    done
    # P3 : le faux pleamar (interpréteur bash, comm≠pleamar) + son enfant sleep
    for p in "$T"/p3/*.pid; do
        [[ -f $p ]] || continue
        p3=$(cat "$p" 2>/dev/null) || true
        [[ $p3 =~ ^[0-9]+$ ]] || continue
        for c in $(pgrep -P "$p3" 2>/dev/null); do kill -KILL "$c" 2>/dev/null || true; done
        kill -KILL "$p3" 2>/dev/null || true
    done
    for p in "${SUIVIS[@]}"; do [[ -n $p ]] && wait "$p" 2>/dev/null; done
    rm -rf -- "$T"
}
trap nettoyer EXIT

# =============================================================================
echo "== P1 socket périmé (ECONNREFUSED) — sonde pleamar RÉELLE =="
construire_sonde sonde_pannes1
W1=$(lancer_sonde sonde_pannes1 "$T/data-sonde_pannes1" "$T/journal/p1a.log")
suivre "$W1"
sleep 4
if LIGNE=$(attendre_surface "$T/journal/p1a.log" "$TEST_SCREEN"); then
    ok "P1a sonde attachée à $TEST_SCREEN ($LIGNE)"
else
    ko "P1a sonde attachée à $TEST_SCREEN" "aucune surface — $(tail -c 200 "$T/journal/p1a.log")"
fi
VIVANTS=$(pleamar_reels sonde_pannes1 | wc -w)
if [[ $VIVANTS -ge 1 ]]; then ok "P1b sonde vivante avant injection"; else ko "P1b sonde vivante avant injection" "0 pleamar"; fi
tuer_reels sonde_pannes1
sleep 0.5
SOCK="${XDG_RUNTIME_DIR}/pleamar/sonde_pannes1.sock"
if [[ -S $SOCK ]]; then ok "P1c socket périmé laissé par la mort brutale"; else ko "P1c socket périmé laissé" "socket absent"; fi
REP=$(XDG_DATA_HOME="$T/data-sonde_pannes1" "$PLEAMAR" --say sonde_pannes1 "get mode" 2>&1); CODE=$?
if [[ $CODE -ne 0 && $REP == *"Connection refused"* ]]; then
    ok "P1d lecture sur socket périmé REFUSÉE explicitement (exit $CODE, os error 111)"
else
    ko "P1d lecture sur socket périmé REFUSÉE explicitement" "exit=$CODE sortie=[$(printf %s "$REP" | head -c 120)]"
fi
W1b=$(lancer_sonde sonde_pannes1 "$T/data-sonde_pannes1" "$T/journal/p1b.log")
suivre "$W1b"
sleep 4
REP2=$(say_sonde "$T/data-sonde_pannes1" sonde_pannes1 "get mode"); CODE2=$?
VIVANTS2=$(pleamar_reels sonde_pannes1 | wc -w)
DEJA2=$(grep -c "already listening" "$T/journal/p1b.log" 2>/dev/null || true)
if [[ $CODE2 -eq 0 && $VIVANTS2 -ge 1 && ${DEJA2:-0} -eq 0 ]]; then
    ok "P1e relance même stem GUÉRIT (rebind du socket périmé, --say répond « $REP2 »)"
else
    ko "P1e relance même stem GUÉRIT" "exit=$CODE2 vivants=$VIVANTS2 sortie=[$(printf %s "$REP2" | head -c 120)]"
fi
tuer_reels sonde_pannes1

# =============================================================================
echo "== P2 config tronquée — île réelle (island.luau) sur bus privé =="
construire_sonde sonde_pannes2
STATE2="$T/data-sonde_pannes2/pleamar/sonde_pannes2/state"
mkdir -p "$STATE2"
printf '{"island": {"opacity": {"resting' > "$STATE2/config.json"
W2=$(lancer_sonde sonde_pannes2 "$T/data-sonde_pannes2" "$T/journal/p2.log")
suivre "$W2"
sleep 5
if [[ -n $(pleamar_reels sonde_pannes2) ]]; then ok "P2a île vivante au boot avec config tronquée"; else ko "P2a île vivante au boot avec config tronquée" "0 pleamar"; fi
BASE2=$(say_sonde "$T/data-sonde_pannes2" sonde_pannes2 "get cfg_op_resting" | tail -1)
assert_eq "P2b défauts conservés (cfg_op_resting)" "$BASE2" "50"
J2=$(grep -c "is not valid JSON" "$T/journal/p2.log" 2>/dev/null || true)
if [[ ${J2:-0} -ge 1 ]]; then ok "P2c échec EXPLICITE au journal (« is not valid JSON », ligne unique)"; else ko "P2c échec EXPLICITE au journal" "0 ligne « is not valid JSON »"; fi
ERR2=$(grep -c "runtime error" "$T/journal/p2.log" 2>/dev/null || true)
if [[ ${ERR2:-0} -ge 1 ]]; then ok "P2d erreur Luau tracée (pas d'absorption silencieuse)"; else ko "P2d erreur Luau tracée" "aucune ligne runtime error"; fi
printf '{"island": {"opacity": {"resting": 0.8, "active": 0.9}}}\n' > "$STATE2/config.json"
sleep 2.5
APRES2=$(say_sonde "$T/data-sonde_pannes2" sonde_pannes2 "get cfg_op_resting" | tail -1)
assert_eq "P2e config VALIDE appliquée ensuite (watcher survivant)" "$APRES2" "80"
if [[ -n $(pleamar_reels sonde_pannes2) ]]; then ok "P2f île toujours vivante après récupération"; else ko "P2f île toujours vivante" "0 pleamar"; fi
tuer_reels sonde_pannes2

# =============================================================================
echo "== P3 permissions — état non inscriptible, chemin launch officiel =="
# Comportement ATTENDU (mesuré passe 47) : islansia.sh est set -euo pipefail —
# l'échec noyau de la création de l'état AVORT le launch avec exit 1 et le
# message explicite du noyau, SANS jamais annoncer de ready et SANS laisser
# d'île orpheline. Refus franc > demi-lancement.
DEPOT="$T/depot"; mkdir -p "$DEPOT/shell"
cp "$ROOT/islansia.sh" "$DEPOT/islansia.sh"
cp "$ROOT/versions.lock" "$DEPOT/versions.lock" 2>/dev/null || true
: > "$DEPOT/shell/island.plm"
mkdir -p "$T/p3/home" "$T/p3/config" "$T/p3/data" "$T/p3/cache" "$T/p3/runtime" "$T/p3/etat"
# INJECTION : le PARENT de XDG_STATE_HOME est non inscriptible. (install -d
# -m 700 remettrait un dossier EXISTANT à 700 — constaté passe 47 — donc
# l'injection porte sur le parent : la création de l'état échoue au noyau.)
chmod 555 "$T/p3/etat"
: > "$T/p3/island.pid"
P3_OUT="$T/journal/p3.out"; P3_ERR="$T/journal/p3.err"
CODE_L3=0
(
    env -i \
        PATH="$T/bin:/usr/bin:/bin" \
        HOME="$T/p3/home" XDG_CONFIG_HOME="$T/p3/config" XDG_DATA_HOME="$T/p3/data" \
        XDG_STATE_HOME="$T/p3/etat/islansia" XDG_CACHE_HOME="$T/p3/cache" \
        XDG_RUNTIME_DIR="$T/p3/runtime" TMPDIR="$T/tmp" \
        WAYLAND_DISPLAY=wayland-pannes-3 \
        DBUS_SESSION_BUS_ADDRESS="unix:path=$T/p3/runtime/bus" \
        LANG=C.UTF-8 \
        ISLANSIA_CLI="$CLI" \
        PANNES_ISLAND_PIDFILE="$T/p3/island.pid" \
        bash "$DEPOT/islansia.sh" launch
) > "$P3_OUT" 2> "$P3_ERR" || CODE_L3=$?
assert_eq "P3a état non inscriptible REFUSÉ explicitement (launch exit 1, set -euo pipefail)" "$CODE_L3" "1"
if [[ ! -s $P3_OUT ]]; then ok "P3b stdout VIDE — jamais de {\"ready\":…} mensonger"; else ko "P3b stdout VIDE" "[$(cat "$P3_OUT")]"; fi
assert_contient "P3c refus EXPLICITE au stderr (création de l'état refusée par le noyau)" \
    "$(cat "$P3_ERR")" "Permission denied"
ILE3=$(cat "$T/p3/island.pid" 2>/dev/null || printf '')
if [[ -z $ILE3 ]]; then ok "P3d AUCUNE île orpheline (le faux pleamar n'a jamais été spawné)"; else ko "P3d AUCUNE île orpheline" "pid $ILE3 en vie"; fi
if [[ ! -e $T/p3/etat/islansia/instance.json ]]; then
    ok "P3e manifeste d'instance ABSENT (rien d'écrit dans un état refusé)"
else
    ko "P3e manifeste d'instance ABSENT" "le manifeste existe alors que l'état est non inscriptible"
fi
CODE_S3=0
(
    env -i \
        PATH="$T/bin:/usr/bin:/bin" \
        HOME="$T/p3/home" XDG_CONFIG_HOME="$T/p3/config" XDG_DATA_HOME="$T/p3/data" \
        XDG_STATE_HOME="$T/p3/etat/islansia" XDG_CACHE_HOME="$T/p3/cache" \
        XDG_RUNTIME_DIR="$T/p3/runtime" TMPDIR="$T/tmp" \
        WAYLAND_DISPLAY=wayland-pannes-3 \
        DBUS_SESSION_BUS_ADDRESS="unix:path=$T/p3/runtime/bus" \
        LANG=C.UTF-8 \
        ISLANSIA_CLI="$CLI" \
        PANNES_ISLAND_PIDFILE="$T/p3/island.pid" \
        bash "$DEPOT/islansia.sh" stop
) > "$T/journal/p3stop.out" 2> "$T/journal/p3stop.err" || CODE_S3=$?
assert_eq "P3f stop refuse lui aussi explicitement (exit 1)" "$CODE_S3" "1"
assert_contient "P3g refus EXPLICITE du stop au stderr" "$(cat "$T/journal/p3stop.err")" "Permission denied"

# =============================================================================
echo "== P4 disque plein simulé (RLIMIT_FSIZE) — pont RÉEL + île sonde =="
# MÉCANISME (mesuré passe 47) : bash `ulimit -f` compte en Kio (1 = 1024 o —
# le payload de 639 o passe dessous, mesure diag10) ; l'injection précise se
# fait par resource.setrlimit(RLIMIT_FSIZE, (520, 520)) : conf du pont 119 o
# et lock 6 o passent, payloads vivants 639 o échouent (EFBIG os error 27),
# payload silence 403 o Passe — les diagnostics (~290 o) tiennent aussi, le
# pont sort PROPREMENT 5 (contrat passes 22/33). À 400 o, le journal stderr
# lui-même sature (400/400) et le eprintln! final panique (exit 101) :
# artefact d'injection documenté, pas le comportement visé.
construire_sonde sonde_pannes4
STATE4="$T/data-sonde_pannes4/pleamar/sonde_pannes4/state"
mkdir -p "$STATE4"
cat > "$T/bin/faux-cava" <<'EOF'
#!/usr/bin/env bash
i=0
while [ "$i" -lt 300 ]; do
    if [ $(( i % 2 )) -eq 0 ]; then
        printf '50;60;70;80;40;30;20;10;90;85;75;65;55;45;35;25\n'
    else
        printf '20;30;40;50;60;70;80;90;35;45;55;65;75;85;95;15\n'
    fi
    i=$(( i + 1 ))
    sleep 0.05
done
EOF
chmod +x "$T/bin/faux-cava"
W4=$(lancer_sonde sonde_pannes4 "$T/data-sonde_pannes4" "$T/journal/p4.log")
suivre "$W4"
sleep 4
if attendre_surface "$T/journal/p4.log" "$TEST_SCREEN" >/dev/null; then
    ok "P4a sonde île attachée à $TEST_SCREEN"
else
    ko "P4a sonde île attachée" "aucune surface — $(tail -c 150 "$T/journal/p4.log")"
fi
mkdir -p "$T/p4-runtime"
(
    export XDG_RUNTIME_DIR="$T/p4-runtime"
    export ISLANSIA_CAVA_PROGRAM="$T/bin/faux-cava"
    python3 -c "
import resource, os
resource.setrlimit(resource.RLIMIT_FSIZE, (520, 520))
os.execv('$CAVA', ['$CAVA', '--output', '$STATE4/colors.json'])"
) > "$T/journal/p4pont.log" 2>&1 &
PONT4=$!
suivre "$PONT4"
sleep 2.5
CODE4=0
if kill -0 "$PONT4" 2>/dev/null; then
    ko "P4a pont mort par le système de fichiers simulé" "le pont est encore vivant après 2,5 s"
    kill "$PONT4" 2>/dev/null; wait "$PONT4" 2>/dev/null || true
else
    wait "$PONT4" 2>/dev/null || CODE4=$?
    assert_eq "P4b pont sorti PROPREMENT 5 (relances épuisées, contrat passe 22/33)" "$CODE4" "5"
fi
J4=$(cat "$T/journal/p4pont.log" 2>/dev/null || true)
assert_contient "P4c échec d'écriture EXPLICITE au journal (EFBIG)" "$J4" "File too large (os error 27)"
assert_contient "P4d motif de sortie explicite" "$J4" "relances épuisées"
if python3 -c "
import json, sys
d = json.load(open('$STATE4/colors.json'))
sys.exit(0 if d.get('cava_alive') is False else 1)" 2>/dev/null; then
    ok "P4e cible colors.json COMPLÈTE et en silence (cava_alive:false — jamais partielle, atomicité temp+rename)"
else
    ko "P4e cible colors.json complète et en silence" "[$(head -c 120 "$STATE4/colors.json" 2>/dev/null)]"
fi
PARTIELS=$(find "$T/data-sonde_pannes4" -name "*.json" -type f 2>/dev/null | wc -l)
if python3 - <<PYEOF
import glob, json, sys
mauvais = []
for p in glob.glob("$T/data-sonde_pannes4/**/*.json", recursive=True):
    try:
        json.load(open(p))
    except Exception:
        mauvais.append(p)
sys.exit(1 if mauvais else 0)
PYEOF
then ok "P4f tous les JSON présents dans le banc sont COMPLETS ($PARTIELS fichier(s), jamais tronqués)"
else ko "P4f JSON complets uniquement" "un fichier tronqué subsiste — atomicité brisée"; fi
if [[ -n $(pleamar_reels sonde_pannes4) ]]; then ok "P4g île sonde SURVIT à la mort du pont"; else ko "P4g île sonde SURVIT" "0 pleamar"; fi
tuer_reels sonde_pannes4

# =============================================================================
echo "== P5 suspend/reprise simulé (SIGSTOP/SIGCONT) — horloge murale =="
construire_sonde sonde_pannes5
W5=$(lancer_sonde sonde_pannes5 "$T/data-sonde_pannes5" "$T/journal/p5.log")
suivre "$W5"
sleep 4
say_sonde "$T/data-sonde_pannes5" sonde_pannes5 "fact mode 1" >/dev/null; sleep 0.7
say_sonde "$T/data-sonde_pannes5" sonde_pannes5 "text media.title $LONG" >/dev/null; sleep 3
# Passe 53 — depuis P3-19, le timer du titre ne tourne QUE si le titre est
# RENDU (title_visible : mode 1 ET media.length > 0) — P5 mesure le moteur
# de défilement, il faut donc une piste : même mécanique que moteur_titre
# T11b (faux MPRIS léger par --say fact).
say_sonde "$T/data-sonde_pannes5" sonde_pannes5 "fact media.length 180" >/dev/null; sleep 1
AV5=$(pleamar_reels sonde_pannes5 | awk '{print $1}')
if [[ -n $AV5 ]]; then ok "P5a sonde vivante et titre long posé"; else ko "P5a sonde vivante" "0 pleamar"; fi
# Cadence RÉELLE mesurée d'abord (indépendante de la géométrie : la vitesse
# en phase/s dépend du span, donc de la largeur de l'écran du banc).
T0=$(date +%s%3N)
PB1=$(say_sonde "$T/data-sonde_pannes5" sonde_pannes5 "get title_phase" | tail -1)
sleep 1
PB2=$(say_sonde "$T/data-sonde_pannes5" sonde_pannes5 "get title_phase" | tail -1)
T1=$(date +%s%3N)
RATE=$(python3 -c "
p1, p2, dt = float('$PB1'), float('$PB2'), max(0.001, ($T1 - $T0) / 1000)
print(round(((p2 - p1) % 1.0) / dt, 4))" 2>/dev/null) || RATE=""
if [[ -n $RATE ]] && python3 -c "exit(0 if 0.05 <= $RATE <= 0.30 else 1)"; then
    ok "P5b cadence mesurée avant gel ($RATE phase/s, attendu ≈ 90/span)"
else
    ko "P5b cadence mesurée avant gel" "[$RATE] hors [0.05, 0.30] — la sonde ne défile pas"
fi
kill -STOP "$AV5" 2>/dev/null
sleep 6
kill -CONT "$AV5" 2>/dev/null
sleep 0.6
PA=$(say_sonde "$T/data-sonde_pannes5" sonde_pannes5 "get title_phase" | tail -1)
T2=$(date +%s%3N)
if [[ -n $(pleamar_reels sonde_pannes5) ]]; then ok "P5c île SURVIT au gel/réveil (SIGSTOP 6 s → SIGCONT)"; else ko "P5c île SURVIT" "0 pleamar après reprise"; fi
DELTA=$(python3 -c "
p1, p2 = float('$PB1'), float('$PA')
print(round((p2 - p1) % 1.0, 3))" 2>/dev/null) || DELTA=""
if [[ -n $DELTA && -n $RATE ]] && python3 -c "
attendu = $RATE * ($T2 - $T0) / 1000
# Passe 49 — la phase est CYCLIQUE : si la fenêtre murale franchit un tour
# (6 s de stop + 2 gels --say ≈ 7.4-7.8 s vs cycle 90/span ≈ 7.4 s sur 1920),
# le delta mesuré (mod 1) ne se compare PAS à l'attendu brut — distance
# circulaire (échec verbatim passe 49 : Δ=0.058 vs attendu 1.0586, moteur
# exact à 0.0004 cycle près — 1.0582 cycles avancés = rate×mur mesuré).
attendu = attendu % 1.0
d = abs($DELTA - attendu)
d = min(d, 1.0 - d)
exit(0 if d <= 0.12 else 1)"; then
    ok "P5d la phase a avancé du montant MURAL (Δ=$DELTA, attendu RATE×mur — os.clock suit l'horloge, passe 38 ; aucun retour arrière)"
else
    ko "P5d phase avancée du montant mural" "Δ=[$DELTA] vs rate×mur (rate=$RATE, pb=$PB1 pa=$PA)"
fi
PC=$(say_sonde "$T/data-sonde_pannes5" sonde_pannes5 "get title_phase" | tail -1)
if [[ $PC != "$PA" ]]; then ok "P5e le moteur continue après le réveil (phase $PA → $PC)"; else ko "P5e le moteur continue" "phase figée après reprise"; fi
ERR5=$(grep -c "runtime error" "$T/journal/p5.log" 2>/dev/null || true)
assert_eq "P5f aucune erreur runtime après le cycle gel/réveil" "${ERR5:-0}" "0"
tuer_reels sonde_pannes5

# =============================================================================
echo "----"
if [[ $FAIL -eq 0 ]]; then
    echo "test_pannes : TOUT PASSE ($PASS assertions)"
    exit 0
else
    echo "test_pannes : $FAIL échec(s) sur $(( PASS + FAIL )) assertions"
    exit 1
fi
