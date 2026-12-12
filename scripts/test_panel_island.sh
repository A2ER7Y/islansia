#!/usr/bin/env bash
# test_panel_island.sh — harnais lot 2 : la surface panel_notifications
# intégrée à island.plm (copie du dépôt en banc), ouverte en mode 2 étendu.
#
# usage : scripts/test_panel_island.sh
#   T0 --check island.plm ; T1 fermé au boot ; T2 ouvert mode 2 étendu
#   (et fermé en mode 2 compact — expanded reset) ; T3 notifs réelles ;
#   T4 dismiss réel via la surface ; T5 pagination bornée (clamp) ;
#   T6 fermé à mode 0 ; T7 10 cycles sans fuite.
#
# Banc hermétique (bus privé custom, kwin_wayland --virtual, XDG sandboxés) ;
# l'île réelle de l'utilisateur n'est jamais contactée. Filet de sortie :
# ne termine que les PIDs du banc, code préservé. Aucun rm -rf.
set -u

ROOT=$(cd "$(dirname "$0")/.." && pwd)
PLEAMAR=/home/a2er7y/Téléchargements/Islansia-amont/pleamar/target/release/pleamar
[[ -x $PLEAMAR ]] || { echo "ECHEC: pleamar épinglé introuvable"; exit 1; }
for f in "$ROOT/shell/island.plm" "$ROOT/shell/island.luau" "$ROOT/shell/palette.plm"; do
    [[ -f $f ]] || { echo "ECHEC: $f absent"; exit 1; }
done
command -v kwin_wayland >/dev/null 2>&1 || { echo "ECHEC: kwin_wayland absent"; exit 1; }
command -v gdbus >/dev/null 2>&1 || { echo "ECHEC: gdbus absent"; exit 1; }
command -v busctl >/dev/null 2>&1 || { echo "ECHEC: busctl absent"; exit 1; }
command -v spectacle >/dev/null 2>&1 || { echo "ECHEC: spectacle absent"; exit 1; }

# filet de sortie (mécanique lot 1) — PIDs du banc SEULEMENT, code préservé
declare -a BANC_PIDS=()
nettoyer_banc() {
    local code=$?
    trap - EXIT INT TERM
    local deadline=$(( $(date +%s%3N) + 4000 )) p
    for p in "${BANC_PIDS[@]:-}"; do
        [[ -n ${p:-} ]] || continue
        kill -TERM "$p" 2>/dev/null || true
    done
    for p in "${BANC_PIDS[@]:-}"; do
        [[ -n ${p:-} ]] || continue
        while kill -0 "$p" 2>/dev/null && (( $(date +%s%3N) < deadline )); do sleep 0.1; done
        kill -KILL "$p" 2>/dev/null || true
    done
    printf '%s\n' "${BANC_PIDS[@]:-}" > "$T/pids" 2>/dev/null || true
    exit "$code"
}

STEM=island
T=/tmp/test_panel_island.$$
mkdir -p "$T"/{journal,runtime,home,config,data,state,cache,tmp,services,captures,shell}
chmod 700 "$T/runtime"
cp -- "$ROOT/shell/island.plm" "$ROOT/shell/island.luau" "$ROOT/shell/palette.plm" "$T/shell/"
trap nettoyer_banc EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

PASS=0; FAIL=0; SKIP=0
ok()  { echo "PASS $1"; PASS=$((PASS+1)); }
ko()  { echo "FAIL $1: $2"; FAIL=$((FAIL+1)); }
assert_eq() { [[ $2 == "$3" ]] && ok "$1" || ko "$1" "attendu [$3] obtenu [$2]"; }
assert_contient() { [[ $2 == *"$3"* ]] && ok "$1" || ko "$1" "« $3 » absent — obtenu [$2]"; }
assert_absent() { [[ $2 != *"$3"* ]] && ok "$1" || ko "$1" "« $3 » présent à tort"; }
attendre() {
    local limite; limite=$(( $(date +%s%3N) + $1 )); shift
    until eval "$*"; do
        (( $(date +%s%3N) < limite )) || return 1
        sleep 0.1
    done
}

# T0 : --check franc
"$PLEAMAR" --check "$ROOT/shell/island.plm" > "$T/journal/check.out" 2>&1 \
    && ok "T0 --check island.plm intégrée" \
    || ko "T0 --check island.plm intégrée" "$(cat "$T/journal/check.out")"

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

export XDG_RUNTIME_DIR="$T/runtime" XDG_DATA_HOME="$T/data" \
       XDG_CONFIG_HOME="$T/config" XDG_STATE_HOME="$T/state" \
       XDG_CACHE_HOME="$T/cache" HOME="$T/home" TMPDIR="$T/tmp"
export WAYLAND_DISPLAY=lot2-island
export DBUS_SESSION_BUS_ADDRESS
DBUS_SESSION_BUS_ADDRESS=$(head -n1 "$T/journal/dbus.addr")
export PLEAMAR_REGIONS=1 LANG=C.UTF-8

kwin_wayland --virtual --socket lot2-island --width 1920 --height 1080 \
    --no-lockscreen --no-global-shortcuts --no-kactivities \
    > "$T/journal/kwin.log" 2>&1 &
KWIN_PID=$!
BANC_PIDS+=("$KWIN_PID")
attendre 15000 '[[ -S $T/runtime/lot2-island ]]' \
    || { echo "ECHEC: socket kwin absent en 15 s"; exit 97; }

say() { "$PLEAMAR" --say "$STEM" "$1" 2>>"$T/journal/say.err"; }
val() { say "get $1" | grep -o '[0-9.]\+$'; }
notifier() {
    gdbus call --session --dest org.freedesktop.Notifications \
        --object-path /org/freedesktop/Notifications \
        --method org.freedesktop.Notifications.Notify \
        "Sonde" 0 "" "$1" "" "[]" "{}" 0 2>>"$T/journal/notify.err"
}
# état de la surface panel_notifications = DERNIÈRE ligne régions la citant :
# "[]" fermée, "[[669, ..." ouverte (le nom seul ne prouve rien).
reg_panel() { grep "panel_notifications" "$T/journal/scene.err" | tail -1 | sed 's/^.*): //'; }
# shellcheck disable=SC2120  # args optionnels : --mouse seulement pour T5
lancer_scene() {
    "$PLEAMAR" --scene "$T/shell/island.plm" --no-hud "$@" \
        > "$T/journal/scene.out" 2> "$T/journal/scene.err" &
    echo $!
}
# shellcheck disable=SC2329  # invoquée indirectement via eval dans attendre()
scene_prete() {
    [[ -S "$T/runtime/pleamar/$STEM.sock" ]] || return 1
    say "get mode" >/dev/null 2>&1
}
stop_scene() {
    local p=$1
    kill -TERM "$p" 2>/dev/null || return 0
    attendre 4000 "! kill -0 $p 2>/dev/null" || kill -KILL "$p" 2>/dev/null || true
}

rm -f -- "$T/runtime/pleamar/$STEM.sock" 2>/dev/null || true
ILE_PID=$(lancer_scene)
BANC_PIDS+=("$ILE_PID")
attendre 25000 scene_prete \
    || { echo "ECHEC readiness: $(tail -2 "$T/journal/scene.err")"; exit 97; }
sleep 1.0

# T1 : boot compact — surface panel FERMÉE (régions "[]")
assert_eq "T1 mode au boot" "$(val mode)" "0"
assert_eq "T1b surface panel fermée au boot" "$(reg_panel)" "[]"

# T2 : mode 2 étendu → ouverte ; mode 2 compact → fermée (reset expanded)
say "fact expanded 1" >/dev/null; say "fact mode 2" >/dev/null; sleep 1.5
assert_contient "T2a mode 2 étendu : surface ouverte" "$(reg_panel)" "[[669, 41, 1251, 303]"
assert_eq "T2b compteur miroir 0" "$(val notif_count)" "0"
assert_eq "T2c offset 0" "$(val notif_off)" "0"
say "fact expanded 0" >/dev/null; sleep 1.5
assert_eq "T2d mode 2 compact : surface fermée" "$(reg_panel)" "[]"
say "fact expanded 1" >/dev/null; sleep 1.5
assert_contient "T2e ré-ouverture" "$(reg_panel)" "[[669, 41, 1251, 303]"
spectacle -b -n -f -o "$T/captures/lot2-ouvert.png" >/dev/null 2>&1 \
    && ok "T2f capture" || ko "T2f capture" "spectacle"

# T3 : 3 notifications réelles → model partagé
for n in 1 2 3; do notifier "Titre $n" >/dev/null; sleep 0.15; done
attendre 3000 '[[ $(val notif_count) == 3 ]]' \
    && ok "T3 3 notifications reçues" || ko "T3 3 notifications reçues" "compteur=$(val notif_count)"

# T4 : dismiss réel via la surface panneau (indexation notif_off + k)
say "press dismiss.0" >/dev/null
attendre 3000 '[[ $(val notif_count) == 2 ]]' \
    && ok "T4 dismiss.0 effectif (2 restantes)" || ko "T4 dismiss.0 effectif" "compteur=$(val notif_count)"

# T5 : pagination RÉELLE par molette injectée (--mouse) sur panneau ouvert :
# relance fraîche (le model est par-scène), 6 notifs AVANT les crans de
# molette (t≈5,2 s), maxoff = 6-5 = 1 → deux crans + → off clampé à 1.
stop_scene "$ILE_PID"
rm -f -- "$T/runtime/pleamar/$STEM.sock" 2>/dev/null || true
ILE_PID=$(lancer_scene --mouse "960,22@200 click@400 wheel+@2400 wheel+@2800")
BANC_PIDS+=("$ILE_PID")
attendre 25000 scene_prete || { ko "T5 readiness" "25 s"; exit 97; }
say "fact mode 2" >/dev/null   # le clic --mouse a déjà posé expanded=1
for n in A B C D E F; do notifier "Titre $n" >/dev/null; done
attendre 3000 '[[ $(val notif_count) == 6 ]]' \
    && ok "T5a 6 notifications" || ko "T5a 6 notifications" "compteur=$(val notif_count)"
sleep 3.5
assert_eq "T5b deux crans sur l'île (2.4/2.8 s) clampés à maxoff=1" "$(val notif_off)" "1"

# T6 : mode 0 → surface fermée après fold
say "fact mode 0" >/dev/null; sleep 1.5
assert_eq "T6 surface fermée à mode 0" "$(reg_panel)" "[]"

# T7 : 10 cycles mode 2/0 — sans fuite, fermée au repos
for _ in $(seq 1 10); do
    say "fact mode 2" >/dev/null; sleep 0.4
    say "fact mode 0" >/dev/null; sleep 0.4
done
sleep 1.2
assert_eq "T7a fermée au repos après 10 cycles" "$(reg_panel)" "[]"
kill -0 "$ILE_PID" 2>/dev/null && ok "T7b même pleamar vivant" || ko "T7b" "pleamar mort"
assert_absent "T7c sans erreur Luau" "$(cat "$T/journal/scene.err" 2>/dev/null)" "runtime error"
(( $(wc -l < "$T/journal/scene.err") < 200 )) \
    && ok "T7d journal borné (<200 lignes)" \
    || ko "T7d journal borné" "$(wc -l < "$T/journal/scene.err") lignes"
assert_eq "T7e model notifications toujours branché (6 reçues, 1 dismissée)" "$(val notif_count)" "6"

echo "--- PASS=$PASS FAIL=$FAIL SKIP=$SKIP (harnais panel-island, banc $T)"
(( FAIL == 0 && SKIP == 0 )) || exit 1
exit 0
