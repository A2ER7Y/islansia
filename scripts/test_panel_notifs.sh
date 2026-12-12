#!/usr/bin/env bash
# test_panel_notifs.sh — harnais du lot 1 (tranche Vitreus) : la scène
# intégrée shell/panel-notifs.plm en banc hermétique.
#
# usage : scripts/test_panel_notifs.sh [scénario]
#   scénarios : vide rempli dismiss molette cycles regions (défaut = tous)
#
# Périmètre du harnais (strictement nécessaire au lot 1) :
#   - T0  --check de la scène du dépôt (échec franc, aucun banc à moitié) ;
#   - vide/rempli/dismiss/molette/cycles : mécanisme clip/mix + service
#     notifications réel (propriétaire du nom, dismiss/clear réels,
#     pagination molette injectée, 20 cycles sans fuite) ;
#   - regions : PLEAMAR_REGIONS (replié = île seule dans l'input region ;
#     déployé = île + panneau).
# HORS périmètre, déjà outillés ailleurs : tiers détenteur et perte du bus
# (scripts/test_notifications_owner.sh S3/S3b/S5, test_pannes.sh) ; coût par
# frame (PLEAMAR_TIMING non déterministe en gate — mesure de banc dédiée,
# dossier durable de la sonde).
#
# Banc hermétique : bus PRIVÉ à config custom (servicedir vide — aucune
# activation système, mécanique passe 51), kwin_wayland --virtual dédié,
# XDG_* + HOME sandboxés. La scène et sa logique sont COPIÉES du dépôt dans
# le banc (le dépôt n'est jamais lancé ni modifié) ; l'île réelle de
# l'utilisateur n'est jamais contactée (WAYLAND_DISPLAY et bus distincts).
# Aucun rm -rf.
set -u

ROOT=$(cd "$(dirname "$0")/.." && pwd)
SCENE_SRC=$ROOT/shell/panel-notifs.plm
LUAU_SRC=$ROOT/shell/panel-notifs.luau
[[ -f $SCENE_SRC && -f $LUAU_SRC ]] || { echo "ECHEC: sources absentes"; exit 1; }
PLEAMAR=/home/a2er7y/Téléchargements/Islansia-amont/pleamar/target/release/pleamar
[[ -x $PLEAMAR ]] || { echo "ECHEC: pleamar épinglé introuvable"; exit 1; }

SCENARIOS="vide rempli dismiss molette cycles regions"
if (( $# )); then
    for s in "$@"; do
        [[ " $SCENARIOS " == *" $s "* ]] || { echo "scénario invalide: $s"; exit 64; }
    done
    SCENARIOS="$*"
fi

command -v kwin_wayland >/dev/null 2>&1 || { echo "ECHEC: kwin_wayland absent"; exit 1; }
command -v gdbus >/dev/null 2>&1 || { echo "ECHEC: gdbus absent"; exit 1; }
command -v busctl >/dev/null 2>&1 || { echo "ECHEC: busctl absent"; exit 1; }
command -v spectacle >/dev/null 2>&1 || { echo "ECHEC: spectacle absent"; exit 1; }

# --- filet de sortie : installé AVANT le premier lancement de processus -------
# Ne termine/attend QUE les PIDs enregistrés par ce banc (BANC_PIDS) — jamais
# pkill/motif, jamais un processus réel. Idempotent (une passe, kill inutiles
# = no-op) et couvre la sortie normale comme les échecs (97) et INT/TERM ;
# le code de sortie initial est préservé (exit "$code" explicite).
declare -a BANC_PIDS=()
# shellcheck disable=SC2329  # invoquée via trap EXIT/INT/TERM
nettoyer_banc() {
    local code=$?
    trap - EXIT INT TERM                 # une seule passe
    local deadline=$(( $(date +%s%3N) + 4000 )) p
    for p in "${BANC_PIDS[@]:-}"; do
        [[ -n ${p:-} ]] || continue
        kill -TERM "$p" 2>/dev/null || true
    done
    for p in "${BANC_PIDS[@]:-}"; do     # attente bornée GLOBALE, puis KILL
        [[ -n ${p:-} ]] || continue
        while kill -0 "$p" 2>/dev/null && (( $(date +%s%3N) < deadline )); do sleep 0.1; done
        kill -KILL "$p" 2>/dev/null || true
    done
    # registre des PIDs du banc : preuve post-exécution du nettoyage
    printf '%s\n' "${BANC_PIDS[@]:-}" > "$T/pids" 2>/dev/null || true
    exit "$code"
}
trap nettoyer_banc EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

STEM=panel-notifs
T=/tmp/test_panel_notifs.$$
mkdir -p "$T/journal" "$T/runtime" "$T/home" "$T/config" "$T/data" "$T/state" \
    "$T/cache" "$T/tmp" "$T/services" "$T/captures"
chmod 700 "$T/runtime"
cp -- "$SCENE_SRC" "$T/" ; cp -- "$LUAU_SRC" "$T/"

PASS=0; FAIL=0; SKIP=0
ok()  { echo "PASS $1"; PASS=$((PASS+1)); }
ko()  { echo "FAIL $1: $2"; FAIL=$((FAIL+1)); }
assert_eq() { [[ $2 == "$3" ]] && ok "$1" || ko "$1" "attendu [$3] obtenu [$2]"; }
assert_contient() { [[ $2 == *"$3"* ]] && ok "$1" || ko "$1" "« $3 » absent — obtenu [$2]"; }
assert_absent() { [[ $2 != *"$3"* ]] && ok "$1" || ko "$1" "« $3 » présent à tort"; }
attendre() { # attendre <limite_ms> <cmd...> — réessayé à chaque tour
    local limite; limite=$(( $(date +%s%3N) + $1 )); shift
    until eval "$*"; do
        (( $(date +%s%3N) < limite )) || return 1
        sleep 0.1
    done
}

# --- T0 : --check franc (la porte syntaxique AVANT tout banc) -----------------
"$PLEAMAR" --check "$SCENE_SRC" > "$T/journal/check.out" 2>&1 \
    && ok "T0 --check de la scène intégrée" \
    || ko "T0 --check de la scène intégrée" "$(cat "$T/journal/check.out")"

# --- bus privé à config custom (mécanique passe 51) ---------------------------
cat > "$T/dbus.conf" <<EOF
<busconfig>
  <type>session</type>
  <listen>unix:path=$T/runtime/session-bus</listen>
  <servicedir>$T/services</servicedir>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow receive_sender="*" eavesdrop="true"/>
    <allow own="*"/>
    <allow user="*"/>
  </policy>
</busconfig>
EOF
dbus-daemon --nopidfile --print-address --config-file="$T/dbus.conf" \
    > "$T/journal/dbus.addr" 2> "$T/journal/dbus.err" &
DBUS_PID=$!
BANC_PIDS+=("$DBUS_PID")
attendre 8000 '[[ -s $T/journal/dbus.addr ]]' \
    || { echo "ECHEC: adresse du bus privé absente"; exit 97; }

# --- environnement du banc ------------------------------------------------------
export XDG_RUNTIME_DIR="$T/runtime" XDG_DATA_HOME="$T/data" \
       XDG_CONFIG_HOME="$T/config" XDG_STATE_HOME="$T/state" \
       XDG_CACHE_HOME="$T/cache" HOME="$T/home" TMPDIR="$T/tmp"
export WAYLAND_DISPLAY=panel-notifs
export DBUS_SESSION_BUS_ADDRESS
DBUS_SESSION_BUS_ADDRESS=$(head -n1 "$T/journal/dbus.addr")
export LANG=C.UTF-8

kwin_wayland --virtual --socket panel-notifs --width 1920 --height 1080 \
    --no-lockscreen --no-global-shortcuts --no-kactivities \
    > "$T/journal/kwin.log" 2>&1 &
KWIN_PID=$!
BANC_PIDS+=("$KWIN_PID")
attendre 15000 '[[ -S $T/runtime/panel-notifs ]]' \
    || { echo "ECHEC: socket kwin absent en 15 s"; exit 97; }

say() { "$PLEAMAR" --say "$STEM" "$1" 2>>"$T/journal/say.err"; }
val() { say "get $1" | grep -o '[0-9.]\+$'; }
proprio() {
    local out
    out=$(busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
        org.freedesktop.DBus GetConnectionUnixProcessID s \
        org.freedesktop.Notifications 2>/dev/null) || { printf ''; return 0; }
    [[ $out =~ ^u\ ([0-9]+)$ ]] || { printf ''; return 0; }
    printf '%s\n' "${BASH_REMATCH[1]}"
}
notifier() { # timeout 0 : n'expire jamais (spec freedesktop) — pas de course
    gdbus call --session --dest org.freedesktop.Notifications \
        --object-path /org/freedesktop/Notifications \
        --method org.freedesktop.Notifications.Notify \
        "Sonde" 0 "" "$1" "" "[]" "{}" 0 2>>"$T/journal/notify.err"
}
lancer_scene() {
    "$PLEAMAR" --scene "$T/$STEM.plm" --no-hud "$@" \
        > "$T/journal/scene.out" 2> "$T/journal/scene.err" &
    echo $!
}
# shellcheck disable=SC2329  # invoquée indirectement via eval dans attendre()
scene_prete() {
    [[ -S "$T/runtime/pleamar/$STEM.sock" ]] || return 1
    say "get panel_open" >/dev/null 2>&1
}
stop_scene() {
    local p=$1
    kill -TERM "$p" 2>/dev/null || return 0
    attendre 4000 "! kill -0 $p 2>/dev/null" || kill -KILL "$p" 2>/dev/null || true
}

rm -f -- "$T/runtime/pleamar/$STEM.sock" 2>/dev/null || true

for s in $SCENARIOS; do
    ILE_PID=$(lancer_scene)
    BANC_PIDS+=("$ILE_PID")
    attendre 20000 scene_prete \
        || { ko "readiness $s" "scène non prête en 20 s — $(tail -2 "$T/journal/scene.err")"; stop_scene "$ILE_PID"; continue; }
    sleep 0.8
    case $s in

    vide)
        assert_eq "V1 watch enregistré" "$(val notif_watch_ok)" "1"
        assert_eq "V2 compteur 0" "$(val notif_count)" "0"
        assert_eq "V3 panneau fermé" "$(val panel_open)" "0"
        spectacle -b -n -f -o "$T/captures/vide-replie.png" >/dev/null 2>&1 \
            && ok "V4 capture repliée" || ko "V4 capture repliée" "spectacle"
        say "press hit_island" >/dev/null; sleep 1.2
        assert_eq "V5 panneau ouvert" "$(val panel_open)" "1"
        spectacle -b -n -f -o "$T/captures/vide-deploye.png" >/dev/null 2>&1 \
            && ok "V6 capture déployée vide" || ko "V6 capture déployée vide" "spectacle"
        say "press hit_island" >/dev/null; sleep 1.2
        assert_eq "V7 retour replié" "$(val panel_open)" "0"
        assert_absent "V8 Luau sans erreur" "$(cat "$T/journal/scene.err" 2>/dev/null)" "runtime error"
        ;;

    rempli)
        assert_eq "R1 scène propriétaire du nom" "$(proprio)" "$ILE_PID"
        for n in 1 2 3; do notifier "Titre $n" >/dev/null; sleep 0.15; done
        attendre 3000 '[[ $(val notif_count) == 3 ]]' \
            && ok "R2 3 notifications reçues" || ko "R2 3 notifications reçues" "compteur=$(val notif_count)"
        spectacle -b -n -f -o "$T/captures/rempli-replie.png" >/dev/null 2>&1 \
            && ok "R3 capture repliée" || ko "R3 capture repliée" "spectacle"
        say "press hit_island" >/dev/null; sleep 1.2
        assert_eq "R4 panneau ouvert" "$(val panel_open)" "1"
        spectacle -b -n -f -o "$T/captures/rempli-deploye.png" >/dev/null 2>&1 \
            && ok "R5 capture déployée remplie" || ko "R5 capture déployée remplie" "spectacle"
        ;;

    dismiss)
        for n in 1 2 3; do notifier "Titre $n" >/dev/null; sleep 0.15; done
        attendre 3000 '[[ $(val notif_count) == 3 ]]' \
            && ok "D1 3 reçues" || ko "D1 3 reçues" "compteur=$(val notif_count)"
        say "press hit_island" >/dev/null; sleep 1.2
        say "press dismiss.0" >/dev/null
        attendre 3000 '[[ $(val notif_count) == 2 ]]' \
            && ok "D2 dismiss_0 effectif (2 restantes)" || ko "D2 dismiss_0 effectif" "compteur=$(val notif_count)"
        say "press hit_effacer" >/dev/null
        attendre 3000 '[[ $(val notif_count) == 0 ]]' \
            && ok "D3 tout effacer effectif" || ko "D3 tout effacer effectif" "compteur=$(val notif_count)"
        ;;

    molette)
        stop_scene "$ILE_PID"   # relance avec l'injection --mouse de cette série
        rm -f -- "$T/runtime/pleamar/$STEM.sock" 2>/dev/null || true
        ILE_PID=$(lancer_scene --mouse "960,22@200 click@400 960,150@2000 wheel+@2200 wheel+@2400 wheel+@2600 wheel-@2800")
        BANC_PIDS+=("$ILE_PID")
        attendre 20000 scene_prete || { ko "readiness molette" "20 s"; stop_scene "$ILE_PID"; continue; }
        for n in 1 2 3 4 5 6 7 8; do notifier "Titre $n" >/dev/null; sleep 0.1; done
        sleep 6
        attendre 2000 '[[ $(val notif_count) == 8 ]]' \
            && ok "M1 8 reçues" || ko "M1 8 reçues" "compteur=$(val notif_count)"
        assert_eq "M2 pagination bornée à 2" "$(val notif_off)" "2"
        assert_eq "M3 panneau ouvert par le clic" "$(val panel_open)" "1"
        ;;

    cycles)
        BASE_PLEAMAR=$(pgrep -x pleamar | wc -l); BASE_KWIN=$(pgrep -x kwin_wayland | wc -l)
        CYCLES_ERR=0
        for i in $(seq 1 20); do
            say "press hit_island" >/dev/null 2>&1 || { CYCLES_ERR=$((CYCLES_ERR+1)); continue; }
            sleep 0.45
            case $i in
                5)  notifier "Cycle $i" >/dev/null ;;
                8)  say "press dismiss.0" >/dev/null ;;
            esac
            say "press hit_island" >/dev/null 2>&1 || CYCLES_ERR=$((CYCLES_ERR+1))
            sleep 0.45
        done
        assert_eq "C1 40 press sans refus" "$CYCLES_ERR" "0"
        assert_eq "C2 panneau replié à la fin" "$(val panel_open)" "0"
        assert_eq "C3 notif reçue puis dismissée" "$(val notif_count)" "0"
        kill -0 "$ILE_PID" 2>/dev/null && ok "C4 même pleamar vivant" || ko "C4" "pleamar mort"
        assert_eq "C5 aucun processus en plus" "$(pgrep -x pleamar | wc -l)/$(pgrep -x kwin_wayland | wc -l)" "$BASE_PLEAMAR/$BASE_KWIN"
        assert_absent "C6 sans erreur Luau sur 20 cycles" "$(cat "$T/journal/scene.err" 2>/dev/null)" "runtime error"
        (( $(wc -l < "$T/journal/scene.err") < 120 )) \
            && ok "C7 journal borné (<120 lignes)" \
            || ko "C7 journal borné" "$(wc -l < "$T/journal/scene.err") lignes"
        assert_eq "C8 watch toujours enregistré" "$(val notif_watch_ok)" "1"
        ;;

    regions)
        export PLEAMAR_REGIONS=1
        stop_scene "$ILE_PID"   # relance avec l'instrumentation régions
        rm -f -- "$T/runtime/pleamar/$STEM.sock" 2>/dev/null || true
        ILE_PID=$(lancer_scene)
        BANC_PIDS+=("$ILE_PID")
        attendre 20000 scene_prete || { ko "readiness regions" "20 s"; stop_scene "$ILE_PID"; unset PLEAMAR_REGIONS; continue; }
        sleep 0.6
        assert_contient "RG1 replié : île seule dans l'input region" \
            "$(grep "regions · surface 0" "$T/journal/scene.err" | tail -1)" "[[861, -3, 1059, 47]]"
        say "press hit_island" >/dev/null; sleep 1.2
        assert_contient "RG2 déployé : île + panneau" \
            "$(grep "regions · surface 0" "$T/journal/scene.err" | tail -1)" "[669, 41, 1251, 303]"
        unset PLEAMAR_REGIONS
        ;;

    esac
    stop_scene "$ILE_PID"
    sleep 0.3
done

# --- rapport --------------------------------------------------------------------
echo "--- PASS=$PASS FAIL=$FAIL SKIP=$SKIP (harnais panel-notifs, banc $T)"
kill "$KWIN_PID" 2>/dev/null || true
kill "$DBUS_PID" 2>/dev/null || true
sleep 0.2
(( FAIL == 0 && SKIP == 0 )) || exit 1
exit 0
