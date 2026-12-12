#!/usr/bin/env bash
# test_settings_btn.sh — P3-8 (passe 48) : le bouton Paramètres est-il
# RÉELLEMENT interactif ? Test d'interaction RÉEL (clic injecté --mouse →
# settings_launch observé), pas un `--say press`.
#
# DeepSeek V4 Flash a signalé que la déclaration `box settings_btn` (island.plm)
# « peut ne pas être une zone cliquable ». MESURE (passe 48, sonde /tmp puis
# présent harnais) : le press est VIVANT — un `box` NOMMÉ PAR UNE RÈGLE
# (`on press settings_btn …`, island.plm:998) est matérialisé en zone runtime
# par pleamar `materialize_zones` (compiler.rs:7284-7335 : « the zones are
# those some rule names, those declared with `zone` and those that carry
# `active` ») ; son AABB entre dans l'input region de la surface
# (render.rs:4146-4156 : union des AABB des zones ACTIVES, ±3 px — preuve
# verbatim `PLEAMAR_REGIONS` dans le journal du harnais). La conversion en
# `zone box` n'est DONC PAS nécessaire — ce harnais éPINGLE le comportement.
#
# Ce que le harnais prouve (3 assertions + 1 journal) :
#   T1  compact : un clic à l'adresse du bouton (invisible) NE déclenche RIEN
#       (garde `while expanded`) et ne bascule pas `expanded` ;
#   T2  interaction RÉELLE : clic d'ouverture du trapèze, puis clic au CENTRE
#       du bouton étendu → `settings_launch` OBSERVÉ trois fois :
#       fact compteur = 1, log Luau verbatim « sonde: settings_launch recu »,
#       spawn du binaire cible (stub islansia-settings au banc, PATH) ;
#   T3  négatif : 40 px à DROITE du bouton étendu (hors zone) → rien ;
#   R   le journal `PLEAMAR_REGIONS=settings_btn` montre la zone active avec
#       des bounds (input region compositor : un VRAI clic serait livré).
#
# Géométrie 100 % DÉRIVÉE LUE (règle des harnais géométriques) : la phase G
# lit `describe json` de sa PROPRE sonde (compact puis étendu) et clique les
# CENTRES des boxes lus — aucun pixel épinglé. L'autorité d'attachement est
# le journal « surface 0 on <sortie> » (kscreen-doctor peut être muet).
#
# Sonde sous /tmp (le dépôt n'est jamais modifié), scène renommée (socket
# propre), bus D-Bus PRIVÉ (dbus-run-session), instrumentation sur les COPIES :
#   - .plm : `fact settings_fired = 0` déclaré à côté de settings_open ;
#   - .luau : le handler settings_launch incrémente le compteur + log avant
#     le spawn (spawn inchangé : `spawn("islansia-settings", …)` en dur,
#     island.luau:768 — le stub au PATH du banc intercepte l'exécution).
#
# usage : scripts/test_settings_btn.sh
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

export WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-wayland-0}
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
SCREEN=${ISLANSIA_TEST_SCREEN:-HDMI-A-2}
STEM=sonde_settings_btn
SORTIE=0

# T0a — la sortie demandée existe-t-elle ? (service, pas l'autorité :
# kscreen-doctor peut être muet — passe 47, limite 4 — alors on continue et
# l'autorité reste le journal « surface 0 on », T0b.)
KS=$(kscreen-doctor -o 2>/dev/null | sed 's/\x1b\[[0-9;]*m//g')
if [[ -n $KS ]]; then
    if grep -q " ${SCREEN}[^0-9A-Za-z-]\| ${SCREEN}\$" <<<"$KS"; then
        echo "ok    T0a sortie $SCREEN vue par kscreen-doctor"
    else
        echo "ECHEC T0a: sortie '$SCREEN' absente de kscreen-doctor -o (sorties: $(grep -o 'Output: [0-9]* [A-Za-z0-9-]*' <<<"$KS" | tr '\n' ' '))"
        exit 1
    fi
else
    echo "info  T0a kscreen-doctor muet — l'attachement sera jugé au journal (T0b)"
fi

T=$(mktemp -d /tmp/test_settings_btn.XXXXXX)
trap 'rm -rf -- "$T"; [[ -n ${SONDE_PID:-} ]] && kill "$SONDE_PID" 2>/dev/null' EXIT

cp "$ROOT/shell/island.plm" "$T/$STEM.plm"
cp "$ROOT/shell/island.luau" "$T/$STEM.luau"
cp "$ROOT/shell/palette.plm" "$T/palette.plm"
sed -i 's/^scene Islansia {/scene SondeSettingsBtn {/' "$T/$STEM.plm"
grep -q '^scene SondeSettingsBtn {' "$T/$STEM.plm" \
    || { echo "ECHEC: renommage de scène impossible"; exit 1; }

# Instrumentation des COPIES (banc seulement) : fact compteur + handler.
sed -i 's/^    fact settings_open = false/    fact settings_fired = 0\n    fact settings_open = false/' "$T/$STEM.plm"
grep -q '^    fact settings_fired = 0' "$T/$STEM.plm" \
    || { echo "ECHEC: insertion du fact compteur impossible"; exit 1; }
python3 - "$T/$STEM.luau" <<'PYEOF' || { echo "ECHEC: instrumentation luau impossible"; exit 1; }
import sys
p = sys.argv[1]
s = open(p).read()
old = '''on("settings_launch", function()
    spawn("islansia-settings", {}, function() end, function() end)
end)'''
new = '''on("settings_launch", function()
    fact.settings_fired = (fact.settings_fired or 0) + 1
    log("sonde: settings_launch recu")
    spawn("islansia-settings", {}, function() end, function() end)
end)'''
assert old in s, "handler settings_launch introuvable verbatim (island.luau a-t-il changé ?)"
open(p, "w").write(s.replace(old, new))
PYEOF

# Stub islansia-settings au banc : prouve le spawn réel par un marqueur.
mkdir -p "$T/stub"
cat > "$T/stub/islansia-settings" <<EOF
#!/bin/sh
echo "SPAWN-SETTINGS pid=\$\$ args=\$*" >> "$T/spawn.log"
exit 0
EOF
chmod +x "$T/stub/islansia-settings"

lancer() {  # $1 = timeline --mouse ; $2 = nom du log ; lance la sonde
    rm -f "$XDG_RUNTIME_DIR/pleamar/$STEM.sock"
    PATH="$T/stub:$PATH" PLEAMAR_REGIONS=settings_btn \
    dbus-run-session -- "$PLEAMAR" --scene "$T/$STEM.plm" --no-hud \
        --screen "$SCREEN" --seconds 40 --mouse "$1" > "$T/$2.log" 2>&1 &
    SONDE_PID=$!
    sleep 3
}

lire_fact() {  # $1 = fact ; lecture APRÈS la fin des événements (>600 ms)
    "$PLEAMAR" --say "$STEM" "get $1" 2>/dev/null | tail -1
}

tuer_sonde() {
    # dbus-run-session tué seul LAISSE pleamar orphelin (mesuré) : tuer
    # AUSSI pleamar par son chemin de scène unique sous /tmp.
    local p
    [[ -n ${SONDE_PID:-} ]] && kill "$SONDE_PID" 2>/dev/null
    for p in $(pgrep -f -- "$T/$STEM.plm"); do
        [[ $p != "$$" ]] && kill "$p" 2>/dev/null
    done
    wait "${SONDE_PID:-}" 2>/dev/null
    SONDE_PID=''
    sleep 0.5
}

# ── Phase G : géométrie LUE (compact puis étendu), aucun clic ──
lancer "" g
sleep 1
W=$(lire_fact screen.width)
[[ $W =~ ^[0-9.]+$ && $(awk "BEGIN{print ($W>0)}") == 1 ]] \
    || { echo "ECHEC: screen.width illisible ('$W') — sortie '$SCREEN' sans surface ? (piège passe 39)"; tuer_sonde; exit 1; }
grep -aq "surface 0 on $SCREEN" "$T/g.log" \
    || { echo "ECHEC: le journal ne montre pas 'surface 0 on $SCREEN' — sonde attachée ailleurs"; tuer_sonde; exit 1; }
echo "ok    T0b journal « surface 0 on $SCREEN » (attachement prouvé)"
"$PLEAMAR" --say "$STEM" "describe json" 2>/dev/null > "$T/describe_compact.json"
"$PLEAMAR" --say "$STEM" "fact expanded true"
sleep 2.8
[[ $(lire_fact expanded) == true ]] || { echo "ECHEC: expanded ne passe pas à true"; tuer_sonde; exit 1; }
"$PLEAMAR" --say "$STEM" "describe json" 2>/dev/null > "$T/describe_expanded.json"
tuer_sonde

# Centres LUS : point d'ouverture = centre de hit_milieu_2 compact ; bouton
# compact ; bouton étendu ; négatif = bouton étendu + 40 px à droite.
LUS=$(python3 - "$T" <<'PYEOF'
import json, sys
t = sys.argv[1]
def centres(path):
    data = json.loads(open(path).read().strip())
    out = {}
    def walk(o):
        if isinstance(o, dict):
            n, b = o.get("name"), o.get("box")
            if n in ("settings_btn", "hit_milieu_2") and isinstance(b, list) and len(b) == 4:
                out[n] = (b[0] + b[2] / 2.0, b[1] + b[3] / 2.0)
            for v in o.values(): walk(v)
        elif isinstance(o, list):
            for v in o: walk(v)
    walk(data)
    return out
c = centres(f"{t}/describe_compact.json")
e = centres(f"{t}/describe_expanded.json")
for k in ("settings_btn", "hit_milieu_2"):
    if k not in c: sys.exit(f"ECHEC: zone {k} absente du describe compact")
if "settings_btn" not in e: sys.exit("ECHEC: zone settings_btn absente du describe étendu")
ox, oy = c["hit_milieu_2"]
bx, by = c["settings_btn"]
ex, ey = e["settings_btn"]
print(f"{ox:.0f} {oy:.0f} {bx:.0f} {by:.0f} {ex:.0f} {ey:.0f} {ex + 40:.0f} {ey:.0f}")
PYEOF
) || { echo "$LUS"; exit 1; }
read -r OX OY BX1 BY1 BX2 BY2 NX NY <<<"$LUS"
echo "info  géométrie lue : ouverture=($OX,$OY) bouton compact=($BX1,$BY1) bouton étendu=($BX2,$BY2) négatif=($NX,$NY)"

# T1 — compact : clic à l'adresse du bouton (invisible) : RIEN ne doit bouger.
lancer "$BX1,$BY1@600 click@600" t1
sleep 1
V=$(lire_fact expanded); F=$(lire_fact settings_fired)
tuer_sonde
if [[ $V == false && $F == 0 ]]; then
    echo "PASS  T1 compact garde          -> expanded=$V settings_fired=$F"
else
    echo "ECHEC T1 compact garde          -> expanded='$V' settings_fired='$F' (attendu false / 0)"
    tail -5 "$T/t1.log"; SORTIE=1
fi

# T2 — interaction RÉELLE : ouverture, puis clic au centre du bouton étendu.
lancer "$OX,$OY@400 click@400 $BX2,$BY2@3600 click@3600" t2
sleep 3
V=$(lire_fact expanded); F=$(lire_fact settings_fired)
SPAWN=$(grep -c 'SPAWN-SETTINGS' "$T/spawn.log" 2>/dev/null || true)
LOGV=$(grep -c 'sonde: settings_launch recu' "$T/t2.log" 2>/dev/null || true)
tuer_sonde
if [[ $V == true && $F == 1 && ${SPAWN:-0} -ge 1 && ${LOGV:-0} -ge 1 ]]; then
    echo "PASS  T2 interaction réelle     -> expanded=$V settings_fired=$F log Luau ×$LOGV spawn ×$SPAWN"
else
    echo "ECHEC T2 interaction réelle     -> expanded='$V' settings_fired='$F' log='$LOGV' spawn='$SPAWN'"
    grep -a 'mouse\|runtime error\|error' "$T/t2.log" | head -8; SORTIE=1
fi

# T3 — négatif : 40 px à droite du bouton étendu (hors zone) : rien.
lancer "$OX,$OY@400 click@400 $NX,$NY@3600 click@3600" t3
sleep 3
V=$(lire_fact expanded); F=$(lire_fact settings_fired)
tuer_sonde
if [[ $V == true && $F == 0 ]]; then
    echo "PASS  T3 négatif hors zone      -> expanded=$V settings_fired=$F (aucun faux départ)"
else
    echo "ECHEC T3 négatif hors zone      -> expanded='$V' settings_fired='$F' (attendu true / 0)"
    tail -5 "$T/t3.log"; SORTIE=1
fi

# R — input region compositor : la zone du bouton est ACTIVE avec des bounds
# (un VRAI clic bureau à cette adresse serait livré à la surface).
if grep -aq 'regions · zone settings_btn#screen0 · active true · Some(' "$T/t2.log"; then
    echo "PASS  R  input region           -> zone settings_btn active + bounds (PLEAMAR_REGIONS verbatim)"
    grep -a 'regions · zone settings_btn#screen0' "$T/t2.log" | head -1
else
    echo "ECHEC R  input region           -> aucune ligne 'regions · zone settings_btn' active dans le journal"
    SORTIE=1
fi

if [[ $SORTIE -eq 0 ]]; then
    echo "3/3 + regions PASS — le press de settings_btn est VIVANT : box nommé par une règle = zone runtime (passe 48, P3-8)"
fi
exit $SORTIE
