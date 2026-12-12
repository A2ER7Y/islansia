#!/usr/bin/env bash
# test_zones_clic.sh — ferme le résidu de la passe 16 : un point HORS du
# trapèze dans LES DEUX états (compact ET étendu) ne doit jamais basculer
# `expanded`, et un point DANS la forme compacte doit l'ouvrir (contrôle
# positif). Les clics hors forme doivent passer aux fenêtres en dessous —
# au niveau scène, ils ne doivent toucher AUCUNE des 5 tranches.
#
# Sonde sous /tmp (le dépôt n'est jamais modifié), scène renommée (socket
# propre), bus D-Bus PRIVÉ (dbus-run-session : le watcher notifications de
# island.luau ne doit pas prendre le nom du vrai daemon), injection --mouse
# sur UNE copie (--screen) car la souris factice ne tombe que dans une copie
# (règle projet : store de facts global entre copies, sondes sur UNE copie).
#
# Points de clic DÉRIVÉS DE LA GÉOMÉTRIE LUE (passe 48 — re-épinglage
# dynamique, même remède que moteur_titre passe 47) : l'ancien épinglage
# HDMI-A-2/1920 (680,40 / 906,42) rendait le harnais rouge SANS bug dès que
# la sortie disparaît (mesuré : DP-3/2560 seule, forme compacte
# [1152..1408] → 906 hors forme → L2/L3 rouges environnementaux). La phase G
# lit `describe json` de sa PROPRE sonde :
#   P_in  = centre de hit_milieu_2 compact  (dans la forme par construction) ;
#   P_out = (min_x des zones hit ÉTENDUES − 30, 20) — hors forme aux DEUX
#           états par construction (marge 30 px > résidu AABB 3 px).
#
# usage : scripts/test_zones_clic.sh
# env   : ISLANSIA_PLEAMAR (binaire pleamar), ISLANSIA_TEST_SCREEN (défaut
#         HDMI-A-2), WAYLAND_DISPLAY/XDG_RUNTIME_DIR (défauts du projet)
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
STEM=sonde_zones
SORTIE=0

T=$(mktemp -d /tmp/test_zones_clic.XXXXXX)
trap 'rm -rf -- "$T"; [[ -n ${SONDE_PID:-} ]] && kill "$SONDE_PID" 2>/dev/null' EXIT
cp "$ROOT/shell/island.plm" "$T/$STEM.plm"
cp "$ROOT/shell/island.luau" "$T/$STEM.luau"
cp "$ROOT/shell/palette.plm" "$T/palette.plm"
sed -i 's/^scene Islansia {/scene SondeZonesClic {/' "$T/$STEM.plm"
grep -q '^scene SondeZonesClic {' "$T/$STEM.plm" \
    || { echo "ECHEC: renommage de scène impossible"; exit 1; }

lancer() {  # $1 = timeline --mouse ; lance la sonde, mémorise son PID
    rm -f "$XDG_RUNTIME_DIR/pleamar/$STEM.sock"
    dbus-run-session -- "$PLEAMAR" --scene "$T/$STEM.plm" --no-hud \
        --screen "$SCREEN" --mouse "$1" > "$T/$2.log" 2>&1 &
    SONDE_PID=$!
    sleep 3
}

lire_fact() {  # $1 = fact ; une lecture APRÈS la fin des événements
    "$PLEAMAR" --say "$STEM" "get $1" 2>/dev/null | tail -1
}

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

# ── Phase G : géométrie LUE (compact puis étendu), aucun clic ──
lancer "" g
"$PLEAMAR" --say "$STEM" "describe json" 2>/dev/null > "$T/describe_compact.json"
"$PLEAMAR" --say "$STEM" "fact expanded true"
sleep 2.8
"$PLEAMAR" --say "$STEM" "describe json" 2>/dev/null > "$T/describe_expanded.json"
tuer_sonde
LUS=$(python3 - "$T" <<'PYEOF'
import json, sys
t = sys.argv[1]
def zones(path):
    data = json.loads(open(path).read().strip())
    out = {}
    def walk(o):
        if isinstance(o, dict):
            n, b = o.get("name"), o.get("box")
            if isinstance(n, str) and n.startswith("hit_") and isinstance(b, list) and len(b) == 4:
                out[n] = b
            for v in o.values(): walk(v)
        elif isinstance(o, list):
            for v in o: walk(v)
    walk(data)
    return out
c = zones(f"{t}/describe_compact.json")
e = zones(f"{t}/describe_expanded.json")
if "hit_milieu_2" not in c or not e:
    sys.exit("zones hit absentes du describe (compact et étendu requis)")
b = c["hit_milieu_2"]
min_x = min(bb[0] for bb in e.values())
print(f"{b[0] + b[2] / 2.0:.0f} {b[1] + b[3] / 2.0:.0f} {min_x - 30:.0f} 20")
PYEOF
) || { echo "ECHEC: $LUS"; exit 1; }
read -r PIN_X PIN_Y POUT_X POUT_Y <<<"$LUS"
echo "info  géométrie lue : P_in=($PIN_X,$PIN_Y) P_out=($POUT_X,$POUT_Y)"

# L1 — deux clics hors forme en compact : expanded doit rester false.
lancer "$POUT_X,$POUT_Y@300 click@300 click@700" l1
V=$(lire_fact expanded)
tuer_sonde
if [[ $V == false ]]; then
    echo "PASS  L1 hors forme compact ×2        -> expanded=$V"
else
    echo "ECHEC L1 hors forme compact ×2        -> expanded='$V' (attendu false)"
    tail -5 "$T/l1.log"
    SORTIE=1
fi

# L2 — contrôle positif : un clic DANS la forme compacte ouvre l'île.
lancer "$PIN_X,$PIN_Y@300 click@300" l2
V=$(lire_fact expanded)
tuer_sonde
if [[ $V == true ]]; then
    echo "PASS  L2 dans la forme compacte       -> expanded=$V"
else
    echo "ECHEC L2 dans la forme compacte       -> expanded='$V' (attendu true)"
    tail -5 "$T/l2.log"
    SORTIE=1
fi

# L3 — ouvrir, puis cliquer hors forme en étendu : expanded doit rester true
# (le point est hors forme dans LES DEUX états, cf. en-tête).
lancer "$PIN_X,$PIN_Y@300 click@300 $POUT_X,$POUT_Y@1500 click@1500" l3
V=$(lire_fact expanded)
tuer_sonde
if [[ $V == true ]]; then
    echo "PASS  L3 hors forme étendu            -> expanded=$V (ne referme pas)"
else
    echo "ECHEC L3 hors forme étendu            -> expanded='$V' (attendu true)"
    tail -5 "$T/l3.log"
    SORTIE=1
fi

if [[ $SORTIE -eq 0 ]]; then
    echo "3/3 PASS — un clic hors du trapèze ne bascule jamais l'île (passe 16, résidu clos)"
fi
exit $SORTIE
