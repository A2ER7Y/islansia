#!/usr/bin/env bash
# test_cava_tmpfs.sh — SONDE de l'action 6 (passe 23) : colors.json sort du
# disque persistant. Tranche PAR MESURE la route de transport :
#   P0  le dossier cible est bien du tmpfs (findmnt) et `state` est un LIEN
#       SYMBOLIQUE vers lui
#   P1  le watcher mtime de pleamar (files.rs:166-186, std::fs::metadata) SUIT
#       le lien : une écriture ATOMIQUE dans la cible tmpfs déclenche le
#       watcher `files:state/colors.json` et les faits changent
#   P2  le JSON lu (sys.ask files.read → apply_colors) est celui de la cible
#       tmpfs : valeurs écrites == faits lus (band_0, zones RGB)
#   P3  le pont RÉEL islansia-cava écrit À TRAVERS le lien (write_atomic
#       temp+rename dans le dossier parent symlinké reste atomique) : le
#       fichier apparaît dans la cible tmpfs, JSON valide avec cava_alive
#   P4  le watcher reste vivant : une deuxième écriture manuelle est suivie
#   P5  à la mort de CAVA (enfant tué), le pont publie le payload silence
#       (cava_alive:false, bandes 0) dans le tmpfs, les faits retombent à 0,
#       et le pont sort avec le code 5 (EXIT_MORT_CAVA)
# Motif éprouvé (scripts/test_config_bridge.sh) : sonde sous /tmp — le dépôt
# n'est jamais modifié — scène COPIÉE ET RENOMMÉE (socket propre), bus D-Bus
# PRIVÉ (dbus-run-session), XDG_DATA_HOME ISOLÉ (jamais le dossier files de
# l'île réelle), cible tmpfs UNIQUE par exécution sous $XDG_RUNTIME_DIR, chaque
# --say bloque la logique 600 ms → lectures espacées de >600 ms après écriture.
# usage : scripts/test_cava_tmpfs.sh
# env   : ISLANSIA_PLEAMAR, ISLANSIA_CAVA (binaire du pont), WAYLAND_DISPLAY,
#         XDG_RUNTIME_DIR, ISLANSIA_TEST_SCREEN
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
# bus D-Bus PRIVÉ, rendu via wayland-0, cible tmpfs dans XDG_RUNTIME_DIR.
export WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-wayland-0}
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
SCREEN=${ISLANSIA_TEST_SCREEN:-HDMI-A-2}
STEM=sonde_cava_tmpfs

T=$(mktemp -d /tmp/test_cava_tmpfs.XXXXXX)
XDG_DATA="$T/xdg-data"
CAVA_RT="$XDG_RUNTIME_DIR/islansia-cava-sonde-$$"
STATE_DIR="$XDG_DATA/pleamar/$STEM/state"

CAVA_BIN=${ISLANSIA_CAVA:-"$ROOT/target/release/islansia-cava"}
if [[ ! -x $CAVA_BIN ]]; then
    CAVA_BIN="$ROOT/target/debug/islansia-cava"
fi
if [[ ! -x $CAVA_BIN ]]; then
    echo "binaire islansia-cava absent — compilation (cargo build, crate hors workspace)…"
    cargo build --release --manifest-path "$ROOT/crates/islansia-cava/Cargo.toml" --locked \
        || { echo "ECHEC: compilation islansia-cava"; exit 1; }
    CAVA_BIN="$ROOT/target/release/islansia-cava"
fi

BRIDGE_PID=''
SONDE_PID=''
tuer_sonde() {
    local p
    if [[ -n $BRIDGE_PID ]]; then
        for p in $(pgrep -P "$BRIDGE_PID" 2>/dev/null); do kill "$p" 2>/dev/null; done
        kill "$BRIDGE_PID" 2>/dev/null
        wait "$BRIDGE_PID" 2>/dev/null
    fi
    for p in $(pgrep -f -- "$T/$STEM.plm"); do
        [[ $p != "$$" ]] && kill "$p" 2>/dev/null
    done
    wait "${SONDE_PID:-}" 2>/dev/null
    SONDE_PID=''
    sleep 0.5
}
trap 'rm -rf -- "$T" "$CAVA_RT"; tuer_sonde' EXIT

mkdir -p -- "$CAVA_RT"
chmod 700 -- "$CAVA_RT"
mkdir -p -- "$XDG_DATA/pleamar/$STEM"
ln -s -- "$CAVA_RT" "$STATE_DIR"
[[ -L $STATE_DIR ]] || { echo "ECHEC: lien symbolique state non posé"; exit 1; }

cp "$ROOT/shell/island.plm" "$T/$STEM.plm"
cp "$ROOT/shell/island.luau" "$T/$STEM.luau"
cp "$ROOT/shell/palette.plm" "$T/palette.plm"
sed -i 's/^scene Islansia {/scene SondeCavaTmpfs {/' "$T/$STEM.plm"
grep -q '^scene SondeCavaTmpfs {' "$T/$STEM.plm" \
    || { echo "ECHEC: renommage de scène impossible"; exit 1; }

# Écriture ATOMIQUE (temp + os.replace dans le MÊME dossier tmpfs) d'un JSON
# au format exact du pont (4 zones hex + 16 bandes + 16 couleurs + additifs).
ecrire_colors() {  # $1 = valeur band_0
    python3 - "$CAVA_RT/colors.json" "$1" <<'PYEOF'
import json, os, sys, time

path, b0 = sys.argv[1], float(sys.argv[2])
payload = {
    "top_left": "#ff0000", "top_right": "#00ff00",
    "bot_left": "#0000ff", "bot_right": "#ffffff",
    "bands": [b0] + [0.0] * 15,
    "band_colors": ["#ff0000"] + ["#101010"] * 15,
    "cava_alive": True,
    "heartbeat_ms": int(time.time() * 1000),
}
tmp = os.path.join(os.path.dirname(path), ".colors.json.new")
with open(tmp, "w") as f:
    json.dump(payload, f)
os.replace(tmp, path)
PYEOF
}

"$PLEAMAR" --check "$T/$STEM.plm" >/dev/null || { echo "ECHEC: --check sonde"; exit 1; }

lancer() {
    rm -f "$XDG_RUNTIME_DIR/pleamar/$STEM.sock"
    XDG_DATA_HOME="$XDG_DATA" dbus-run-session -- "$PLEAMAR" \
        --scene "$T/$STEM.plm" --no-hud --screen "$SCREEN" --seconds 120 \
        > "$T/journal.log" 2>&1 &
    SONDE_PID=$!
    for _ in $(seq 1 40); do
        grep -q "running in" "$T/journal.log" 2>/dev/null && break
        sleep 0.25
    done
    sleep 1
}

mtime_ns() { stat -L -c %.9Y -- "$1" 2>/dev/null || echo absent; }

lancer

say() { "$PLEAMAR" --say "$STEM" "$@" >/dev/null 2>&1; }
get() { "$PLEAMAR" --say "$STEM" "get $1" 2>/dev/null | tail -1; }
check() { # check <nom> <obtenu> <attendu> <tolerance>
    local ok
    ok=$(python3 -c "print('OK' if abs(($2)-($3)) <= $4 else 'KO')")
    if [[ $ok == OK ]]; then echo "PASS $1 (=$2)"; else echo "FAIL $1: obtenu=$2 attendu=$3"; FAILS=$((FAILS+1)); fi
}
FAILS=0

# ---- P0 : tmpfs + lien symbolique ----
FSTYPE=$(findmnt -no FSTYPE --target "$CAVA_RT" 2>/dev/null || echo '?')
if [[ $FSTYPE == tmpfs ]]; then
    echo "PASS P0a cible tmpfs ($CAVA_RT sur tmpfs)"
else
    echo "FAIL P0a: $CAVA_RT n'est PAS sur tmpfs (fstype=$FSTYPE)"; FAILS=$((FAILS+1))
fi
if [[ -L $STATE_DIR ]]; then
    echo "PASS P0b state est un lien symbolique → $(readlink -- "$STATE_DIR")"
else
    echo "FAIL P0b: state n'est pas un lien symbolique"; FAILS=$((FAILS+1))
fi

# ---- P1/P2 : écriture dans la cible tmpfs → watcher suit le lien ----
if grep -q "pont couleur inactif" "$T/journal.log"; then
    echo "FAIL P1x: pont couleur inactif (service files refusé)"; FAILS=$((FAILS+1))
fi
ecrire_colors 77
sleep 1.5
B1=$(get band_0); sleep 0.7
HLR1=$(get color_hl_R); sleep 0.7
HRR1=$(get color_hr_G); sleep 0.7
check "P1a watcher suit le lien (band_0=77 écrit dans tmpfs)" "$B1" 77 0.01
check "P2a JSON lu correct (top_left #ff0000 → color_hl_R=1)" "$HLR1" 1 0.01
check "P2b JSON lu correct (top_right #00ff00 → color_hr_G=1)" "$HRR1" 1 0.01

# ---- P4 : le watcher reste vivant (deuxième écriture suivie) ----
ecrire_colors 33
sleep 1.5
B2=$(get band_0); sleep 0.7
check "P4 watcher toujours vivant (band_0=33)" "$B2" 33 0.01

# ---- P3 : le pont RÉEL écrit à travers le lien ----
"$CAVA_BIN" --output "$STATE_DIR/colors.json" > "$T/pont.log" 2>&1 &
BRIDGE_PID=$!
BRIDGE_OK=0
for _ in $(seq 1 20); do
    if [[ -f $CAVA_RT/colors.json ]] \
        && python3 -c "
import json,sys
d=json.load(open('$CAVA_RT/colors.json'))
sys.exit(0 if 'cava_alive' in d and d.get('heartbeat_ms',0)>0 and len(d.get('bands',[]))==16 else 1)
" 2>/dev/null; then
        BRIDGE_OK=1
        break
    fi
    sleep 0.25
done
if [[ $BRIDGE_OK == 1 ]]; then
    echo "PASS P3 pont réel écrit à travers le lien (JSON valide dans le tmpfs)"
else
    echo "FAIL P3: le pont n'a pas écrit dans la cible tmpfs"; FAILS=$((FAILS+1))
    sed -n '1,5p' "$T/pont.log" >&2
fi

# ---- P5 : mort de CAVA → silence publié dans le tmpfs, faits à 0, exit 5 ----
# Le pont RELANCE cava (3 tentatives, passe 22) : tuer CHAQUE enfant jusqu'à
# épuisement du budget — alors le pont publie le dernier silence et sort 5.
for _ in 1 2 3 4; do
    kill -0 "$BRIDGE_PID" 2>/dev/null || break
    for p in $(pgrep -P "$BRIDGE_PID" 2>/dev/null); do kill "$p" 2>/dev/null; done
    sleep 1.1
done
for _ in $(seq 1 12); do
    kill -0 "$BRIDGE_PID" 2>/dev/null || break
    sleep 0.25
done
SILENCE_OK=0
CODE='vivant'
if ! kill -0 "$BRIDGE_PID" 2>/dev/null; then
    wait "$BRIDGE_PID" 2>/dev/null
    CODE=$?
    if python3 -c "
import json,sys
d=json.load(open('$CAVA_RT/colors.json'))
bs=d.get('bands',[])
sys.exit(0 if d.get('cava_alive') is False and all(b==0 for b in bs) and len(bs)==16 else 1)
" 2>/dev/null; then
        SILENCE_OK=1
    fi
fi
BRIDGE_PID=''
if [[ $SILENCE_OK == 1 && $CODE == 5 ]]; then
    echo "PASS P5a silence publié dans le tmpfs à la mort de CAVA"
    echo "PASS P5b pont sorti en 5 (EXIT_MORT_CAVA)"
elif [[ $SILENCE_OK == 1 ]]; then
    echo "FAIL P5b: silence OK mais code de sortie=$CODE (attendu 5)"; FAILS=$((FAILS+1))
else
    echo "FAIL P5: silence non publié ou invalide (code=$CODE)"; FAILS=$((FAILS+1))
fi
sleep 1.2
B3=$(get band_0); sleep 0.7
check "P5c faits retombés à 0 (band_0=0 après silence)" "$B3" 0 0.01

# ---- P6-P8 : LECTURE INITIALE AU BOOT (passe 50, Phase 3 P3-10) ----
# La feuille de route P3-10 demandait « couleurs initialisées au lancement,
# test sans écriture nouvelle ». MESURE (passe 50) : c'est DÉJÀ le comportement
# amont — le watcher files de pleamar TIRE DÈS L'ENREGISTREMENT quand le
# fichier existe (files.rs:172-181 : `last` init None, premier poll
# `Some(mtime) != None` → dispatch). island.luau n'est donc PAS modifié : ces
# scénarios ÉPINGNENT le comportement. Si un amont futur supprime le tir
# initial, ces tests rougissent et la lecture explicite au boot devient le
# correctif. Sonde relancée : le fichier est écrit AVANT le démarrage et
# JAMAIS ensuite (mtime comparé avant/après lectures) — la preuve que l'île
# lit un fichier qu'on ne touche pas.
arreter_sonde() {
    say "quit"; sleep 1; tuer_sonde
}

arreter_sonde
ecrire_colors 77
python3 - "$CAVA_RT/colors.json" <<'PYEOF'
import json, os, sys
p = sys.argv[1]
d = json.load(open(p))
d["energy_avg"] = 62.0
tmp = p + ".new"
with open(tmp, "w") as f:
    json.dump(d, f)
os.replace(tmp, p)
PYEOF
M6_AVANT=$(mtime_ns "$STATE_DIR/colors.json")
lancer
sleep 0.7
B6=$(get band_0); sleep 0.7
HL6=$(get color_hl_R); sleep 0.7
CA6=$(get color_avg)
M6_APRES=$(mtime_ns "$STATE_DIR/colors.json")
check "P6a faits couleur REMPLIS au boot (band_0=77, fichier pré-existant)" "$B6" 77 0.01
check "P6b zone hex appliquée au boot (top_left #ff0000 → color_hl_R=1)" "$HL6" 1 0.01
check "P6c color_avg chemin energy_avg (62 × 0.35 = 21.7)" "$CA6" 21.7 0.1
if [[ $M6_AVANT == "$M6_APRES" ]]; then
    echo "PASS P6d SANS ÉCRITURE NOUVELLE (mtime colors.json inchangé au boot)"
else
    echo "FAIL P6d: colors.json réécrit au boot ($M6_AVANT → $M6_APRES)"; FAILS=$((FAILS+1))
fi

arreter_sonde
python3 - "$CAVA_RT/colors.json" <<'PYEOF'
import json, os, sys
p = sys.argv[1]
d = json.load(open(p))
d.pop("energy_avg", None)
tmp = p + ".new"
with open(tmp, "w") as f:
    json.dump(d, f)
os.replace(tmp, p)
PYEOF
lancer
sleep 0.7
CA7=$(get color_avg); sleep 0.7
B7=$(get band_0)
check "P7a repli hex AU BOOT sans energy_avg (moy hex 50 × 0.35 = 17.5, passe 36)" "$CA7" 17.5 0.1
check "P7b band_0 lu au boot" "$B7" 77 0.01

arreter_sonde
rm -f -- "$CAVA_RT/colors.json"
lancer
sleep 0.7
B8=$(get band_0); sleep 0.7
CA8=$(get color_avg); sleep 0.7
HL8=$(get color_hl_R)
check "P8a fichier ABSENT au boot → défauts (band_0=0)" "$B8" 0 0.01
check "P8b fichier ABSENT au boot → défauts (color_avg=0)" "$CA8" 0 0.01
check "P8c fichier ABSENT au boot → défauts (color_hl_R=0)" "$HL8" 0 0.01

say "quit"; sleep 1
grep -q "runtime error" "$T/journal.log" && { echo "FAIL erreur runtime Luau"; FAILS=$((FAILS+1)); }
tuer_sonde

echo "----"
if [[ $FAILS -eq 0 ]]; then echo "test_cava_tmpfs : TOUT PASSE (transport tmpfs par lien symbolique TRANCHÉ)"; exit 0
else echo "test_cava_tmpfs : $FAILS échec(s)"; exit 1; fi
