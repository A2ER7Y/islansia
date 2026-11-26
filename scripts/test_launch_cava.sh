#!/usr/bin/env bash
# test_launch_cava.sh — P2-9 (passe 41) : le pont islansia-cava est démarré et
# arrêté par le chemin officiel launch/stop de islansia.sh, et le Color Engine
# est vérifié DEPUIS CE CHEMIN (pas seulement depuis session-manuelle.sh).
#
# Banc hermétique sous /tmp : le dépôt n'est JAMAIS modifié (islansia.sh +
# versions.lock copiés dans un dépôt factice), l'île réelle (79388) et son
# pont réel (79347) ne sont jamais lancés, tués ni relancés — XDG_RUNTIME_DIR,
# WAYLAND_DISPLAY et DBUS_SESSION_BUS_ADDRESS sont isolés par scénario pour
# que check_no_shell_conflict voie une session DISTINCTE de la session réelle.
#
# Doubles factices (mêmes mécaniques que les passes 19/23/33/40) :
#   - faux pleamar par PATH : répond readiness (`--say island hello describe`
#     → « pid N panel 1920×128 »), accepte tout --check, traîne en mode vivant
#     avec cmdline PRÉSERVÉE (jamais `exec sleep` — règle passe 19) et traîne
#     3 s après son TERM (marqueur + fenêtre d'observation de l'ordre) ;
#   - VRAI binaire islansia-cava (release du dépôt) avec ISLANSIA_CAVA_PROGRAM
#     → faux cava à TRAMES RÉELLES (16 valeurs ascii « ; ») : le Color Engine
#     normalise, calcule OKLCH et écrit colors.json (cava_alive:true,
#     energy_avg>0) — un cava muet n'écrirait JAMAIS colors.json (C1 passe 33).
#   - CLI stub via ISLANSIA_CLI (doctor réussit sans Rust ni compositeur).
#
# Scénarios :
#   S1 nominal     launch → pont vivant + record pont.pid 0600 + colors.json
#                  dans la cible tmpfs + symlink state→cible + status/doctor
#                  corrects ; stop → pont mort d'abord (l'île traîne 3 s après
#                  son TERM : preuve de l'ordre pont→pleamar), records retirés,
#                  île morte, stdout de stop exact {"stopped":true}.
#   S2 déjà actif  pont détenu HORS du lanceur (comme session-manuelle) :
#                  launch ne casse rien (constat exit 6, aucun record, le
#                  titulaire continue d'écrire, île prête).
#   S3 cava absent ISLANSIA_CAVA cassé → launch continue, constat affiché,
#                  aucun pont ; status sans ligne pont, doctor {"recorded":false} ;
#                  stop sans pont = no-op propre.
#   S4 survie      SIGKILL du lanceur : le pont et l'île SURVIVENT (orphelins) —
#                  preuve de la survie de l'enfant après la mort du shell launch.
#   S5 adoption    île et lanceur morts, pont survivant enregistré : le launch
#                  suivant ADOpte le pont (record inchangé, constat), stop nettoie.
#   S6 stop à vide stop sans aucun enregistrement : échec honnête inchangé (exit 2).
#
# usage : scripts/test_launch_cava.sh
set -u

ROOT=$(cd "$(dirname "$0")/.." && pwd)
[[ -f $ROOT/islansia.sh ]] || { echo "ECHEC: islansia.sh introuvable"; exit 1; }
command -v python3 >/dev/null 2>&1 || { echo "ECHEC: python3 absent"; exit 1; }

PASS=0
FAIL=0
T=$(mktemp -d /tmp/test_launch_cava.XXXXXX)
DEPOT=$T/depot
mkdir -p "$DEPOT/shell" "$T/bin" "$T/journal" "$T/pids" "$T/tmp"
cp -- "$ROOT/islansia.sh" "$DEPOT/islansia.sh"
cp -- "$ROOT/versions.lock" "$DEPOT/versions.lock" 2>/dev/null || true
: > "$DEPOT/shell/island.plm"

# VRAI binaire du pont (release du dépôt ; debug en repli ; build en dernier
# recours, comme test_cava_tmpfs.sh). Un processus de plus ne dérange jamais
# le pont réel : le verrou est PAR CIBLE et les cibles du banc sont isolées.
CAVA_DEFAUT="$ROOT/target/release/islansia-cava"
if [[ ! -x $CAVA_DEFAUT ]]; then
    CAVA_DEFAUT="$ROOT/target/debug/islansia-cava"
fi
if [[ ! -x $CAVA_DEFAUT ]]; then
    echo "binaire islansia-cava absent — compilation (cargo build, crate hors workspace)…"
    cargo build --release --manifest-path "$ROOT/crates/islansia-cava/Cargo.toml" --locked \
        || { echo "ECHEC: compilation islansia-cava"; exit 1; }
    CAVA_DEFAUT="$ROOT/target/release/islansia-cava"
fi
CAVA_SONDE_COURANT=$CAVA_DEFAUT

# --- Doubles factices --------------------------------------------------------

# Faux pleamar : --check ok, --version conforme au lock (doctor), --say répond
# readiness depuis le pidfile de l'instance, --scene = instance vivante à
# cmdline préservée qui traîne 3 s après son TERM (marqueur `.term`).
cat > "$T/bin/pleamar" <<'EOF'
#!/usr/bin/env bash
case $1 in
    --check) exit 0 ;;
    --version) printf 'pleamar 0.4.31 · language 0.4\n'; exit 0 ;;
    --say)
        pid=$(cat "$SONDE_ISLAND_PIDFILE" 2>/dev/null || printf '0')
        printf 'sonde pid %s panel 1920×128 pret\n' "$pid"
        exit 0 ;;
    --scene)
        printf '%s\n' "$$" > "$SONDE_ISLAND_PIDFILE"
        # TERM : marqueur horodaté puis 3 s de traîne — la fenêtre où l'ordre
        # pont→pleamar du stop est observable (le pont doit être déjà mort).
        trap '
            printf "%s\n" "$(date +%s%3N)" > "$SONDE_ISLAND_PIDFILE.term"
            sleep 3
            kill "${fils:-}" 2>/dev/null
            exit 0
        ' TERM INT
        sleep 600 &
        fils=$!
        wait "$fils"
        exit 0 ;;
    *) exit 0 ;;
esac
EOF
chmod +x "$T/bin/pleamar"

# CLI stub : `cli doctor` réussit sans binaire Rust ni détection.
printf '#!/bin/sh\nexit 0\n' > "$T/bin/islansia-stub"
chmod +x "$T/bin/islansia-stub"

# Faux cava à TRAMES RÉELLES (16 valeurs « ; », borné à ~15 s — les orphelins
# éventuels meurent seuls) ; il signale son pid pour un nettoyage précis.
cat > "$T/bin/faux-cava" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$$" > "$ISLANSIA_SONDE_CAVA_PIDFILE"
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

# --- Outils du banc ----------------------------------------------------------

now_ms() {
    local micros=${EPOCHREALTIME//[!0-9]/}
    printf '%s\n' "$(( 10#$micros / 1000 ))"
}
attendre() {  # attendre <limite_ms> <fonction-de-test> [args…] — réévalué à chaque tour
    local limite
    limite=$(( $(now_ms) + $1 ))
    shift
    until "$@"; do
        (( $(now_ms) < limite )) || return 1
        sleep 0.1
    done
}
ok() { echo "PASS $1"; PASS=$(( PASS + 1 )); }
ko() { echo "FAIL $1: $2"; FAIL=$(( FAIL + 1 )); }
assert_eq() { # assert_eq <nom> <obtenu> <attendu>
    if [[ $2 == "$3" ]]; then ok "$1"; else ko "$1" "attendu [$3] obtenu [$2]"; fi
}
assert_contient() {
    if [[ $2 == *"$3"* ]]; then ok "$1"; else ko "$1" "« $3 » absent — obtenu [$2]"; fi
}
assert_absent() {
    if [[ $2 != *"$3"* ]]; then ok "$1"; else ko "$1" "« $3 » présent à tort — obtenu [$2]"; fi
}
json_ok() {  # json_ok <chemin> <expression python sur d>
    python3 -c "
import json, sys
try:
    d = json.load(open(sys.argv[1]))
except Exception:
    sys.exit(1)
sys.exit(0 if ($2) else 1)
" "$1" 2>/dev/null
}
# shellcheck disable=SC2329  # invoquée indirectement : attendre 15000 fichier_present …
fichier_present() { [[ -f $1 ]]; }
pid_vivant() { kill -0 "$1" 2>/dev/null; }
pid_mort() { ! kill -0 "$1" 2>/dev/null; }
# shellcheck disable=SC2329  # invoquée indirectement : attendre 8000 conf_titulaire "$HOLDER"
conf_titulaire() {  # $1 = pid du titulaire
    ls "$T/s2/runtime/islansia-cava/pont/cava-$1-"*.conf >/dev/null 2>&1
}
etat_proc() { awk '{print $3}' "/proc/$1/stat" 2>/dev/null; }
tuer_arbre() {  # le processus et ses enfants directs (sleep orphelin d'un KILL)
    local c
    for c in $(pgrep -P "$1" 2>/dev/null); do kill -KILL "$c" 2>/dev/null || true; done
    kill -KILL "$1" 2>/dev/null || true
}

declare -a SUIVIS=()
suivre() { SUIVIS+=("$1"); }
# shellcheck disable=SC2329  # invoquée indirectement : trap nettoyer EXIT
nettoyer() {
    local p
    for p in "${SUIVIS[@]}"; do
        [[ -n $p ]] && kill -KILL "$p" 2>/dev/null || true
    done
    # îles (et leur sleep) + ponts + pleamar restants, par pidfile/record
    for p in "$T"/pids/island-*.pid; do
        [[ -f $p ]] && { tuer_arbre "$(< "$p")" 2>/dev/null || true; }
    done
    for p in "$T"/*/state/islansia/pont.pid "$T"/*/state/islansia/pleamar.pid; do
        [[ -f $p ]] && { kill -KILL "$(cut -d ' ' -f1 < "$p")" 2>/dev/null || true; }
    done
    for p in "$T"/faux-cava-*.pid; do
        [[ -f $p ]] && { kill -KILL "$(< "$p")" 2>/dev/null || true; }
    done
    # récolter les notifications de jobs tués : la sortie du banc reste propre
    for p in "${SUIVIS[@]}"; do
        [[ -n $p ]] && { wait "$p" 2>/dev/null || true; }
    done
    rm -rf -- "$T"
}
trap nettoyer EXIT

# Environnement hermétique d'un scénario (comme le banc : env -i, XDG isolés,
# affichage et bus DISTINCTS de la session réelle → l'île réelle n'est jamais
# vue comme un conflit et ne peut pas être touchée).
preparer_tag() {  # preparer_tag <tag>
    mkdir -p "$T/$1/home" "$T/$1/config" "$T/$1/data" "$T/$1/state" \
        "$T/$1/cache" "$T/$1/runtime"
    chmod 700 "$T/$1/runtime"
}
declare -a ENV_SONDE=()
remplir_env() {  # remplir_env <tag> — la commande env RÉELLE pour ce scénario
    ENV_SONDE=(
        env -i
        PATH="$T/bin:/usr/bin:/bin"
        HOME="$T/$1/home"
        XDG_CONFIG_HOME="$T/$1/config"
        XDG_DATA_HOME="$T/$1/data"
        XDG_STATE_HOME="$T/$1/state"
        XDG_CACHE_HOME="$T/$1/cache"
        XDG_RUNTIME_DIR="$T/$1/runtime"
        TMPDIR="$T/tmp"
        WAYLAND_DISPLAY=wayland-sonde
        DBUS_SESSION_BUS_ADDRESS="unix:path=$T/$1/runtime/bus"
        LANG=C.UTF-8
        ISLANSIA_CLI="$T/bin/islansia-stub"
        ISLANSIA_CAVA="$CAVA_SONDE_COURANT"
        ISLANSIA_CAVA_PROGRAM="$T/bin/faux-cava"
        SONDE_ISLAND_PIDFILE="$T/pids/island-$1.pid"
        ISLANSIA_SONDE_CAVA_PIDFILE="$T/faux-cava-$1.pid"
    )
}
env_sonde() {  # env_sonde <tag> <commande…> — premier plan (status/doctor/stop)
    local tag=$1
    shift
    remplir_env "$tag"
    "${ENV_SONDE[@]}" "$@"
}
lancer() {  # lancer <tag> — DERNIER_LANCEUR = pid RÉEL du lanceur (env exec bash)
    preparer_tag "$1"
    remplir_env "$1"
    "${ENV_SONDE[@]}" bash "$DEPOT/islansia.sh" launch \
        > "$T/journal/$1.out" 2> "$T/journal/$1.err" &
    DERNIER_LANCEUR=$!
    suivre "$DERNIER_LANCEUR"
}
# shellcheck disable=SC2329  # invoquée indirectement : attendre 20000 pret <tag>
pret() { grep -q '"ready":true' "$T/journal/$1.out" 2>/dev/null; }
pid_pont() { cut -d ' ' -f1 < "$T/$1/state/islansia/pont.pid" 2>/dev/null || printf ''; }
pid_ile() { cat "$T/pids/island-$1.pid" 2>/dev/null || printf ''; }

# --- S1 : nominal ------------------------------------------------------------
echo "== S1 nominal : launch → pont vivant + Color Engine ; stop → pont d'abord =="

lancer s1
if attendre 20000 pret s1; then ok "S1a launch atteint l'état prêt"; else ko "S1a launch atteint l'état prêt" "pas de ready en 20 s — $(tail -c 300 "$T/journal/s1.err" 2>/dev/null)"; fi

LIGNE_READY=$(grep '"ready"' "$T/journal/s1.out" | head -n 1 || true)
MOTIF_READY='^\{"ready":true,"readiness_ms":[0-9]+\}$'
if [[ $LIGNE_READY =~ $MOTIF_READY ]]; then
    ok "S1b stdout de launch inchangé (contrat banc A1 : {\"ready\":true,\"readiness_ms\":N})"
else
    ko "S1b stdout de launch inchangé" "[$LIGNE_READY]"
fi

RECORD_S1=$T/s1/state/islansia/pont.pid
PONT_S1=$(pid_pont s1)
ILE_S1=$(pid_ile s1)
if [[ -f $RECORD_S1 ]]; then ok "S1c record pont.pid posé"; else ko "S1c record pont.pid posé" "absent"; fi
assert_eq "S1d record pont.pid en 0600" "$(stat -c %a "$RECORD_S1" 2>/dev/null)" 600
if grep -qE '^[0-9]+ [0-9]+ .+' "$RECORD_S1" 2>/dev/null; then
    ok "S1e record au format pid+instant+cible"
else
    ko "S1e record au format pid+instant+cible" "$(cat "$RECORD_S1" 2>/dev/null)"
fi
if [[ -n $PONT_S1 ]] && pid_vivant "$PONT_S1"; then
    ok "S1f pont vivant (pid $PONT_S1)"
else
    ko "S1f pont vivant" "pid $PONT_S1 absent"
fi
if tr '\0' '\n' < "/proc/$PONT_S1/cmdline" 2>/dev/null | grep -Fqx -- "$T/s1/data/pleamar/island/state/colors.json"; then
    ok "S1g pont lancé avec --output <state>/colors.json"
else
    ko "S1g pont lancé avec --output <state>/colors.json" "$(tr '\0' ' ' < "/proc/$PONT_S1/cmdline" 2>/dev/null)"
fi

SYMLINK_S1=$T/s1/data/pleamar/island/state
assert_eq "S1h state est un lien symbolique" "$(readlink -- "$SYMLINK_S1" 2>/dev/null)" "$T/s1/runtime/islansia-cava"
assert_eq "S1i cible tmpfs en 0700" "$(stat -c %a "$T/s1/runtime/islansia-cava" 2>/dev/null)" 700

if attendre 15000 fichier_present "$T/s1/runtime/islansia-cava/colors.json"; then
    ok "S1j colors.json écrit dans la cible tmpfs par le pont réel"
else
    ko "S1j colors.json écrit dans la cible tmpfs" "absent après 15 s"
fi
if json_ok "$T/s1/runtime/islansia-cava/colors.json" \
    "d.get('cava_alive') is True and len(d.get('bands', [])) == 16 and d.get('energy_avg', 0) > 0 and d.get('heartbeat_ms', 0) > 0"
then
    ok "S1k Color Engine vivant depuis ce chemin (cava_alive, 16 bandes, energy_avg>0, heartbeat)"
else
    ko "S1k Color Engine vivant depuis ce chemin" "$(head -c 200 "$T/s1/runtime/islansia-cava/colors.json" 2>/dev/null)"
fi

ST_OUT=$(env_sonde s1 bash "$DEPOT/islansia.sh" status 2>"$T/journal/s1-status.err")
ST_ERR=$(cat "$T/journal/s1-status.err")
assert_eq "S1l stdout de status exact (contrat banc A1b)" "$ST_OUT" '{"recorded_running":true}'
assert_contient "S1m état du pont montré par status (stderr)" "$ST_ERR" "pont enregistré : pid $PONT_S1 vivant"

DOC_CODE=0
DOC_OUT=$(env_sonde s1 bash "$DEPOT/islansia.sh" doctor 2>/dev/null) || DOC_CODE=$?
assert_eq "S1n doctor exit 0 (match version)" "$DOC_CODE" 0
assert_contient "S1o doctor garde la ligne scene_syntax" "$DOC_OUT" '"scene_syntax":"accepted_only_after_version_verification"'
assert_contient "S1p doctor montre le pont vivant + sa cible" "$DOC_OUT" \
    "{\"pont\":{\"recorded\":true,\"running\":true,\"pid\":$PONT_S1,\"cible\":\"$T/s1/data/pleamar/island/state/colors.json\"}}"

# Stop : le pont d'ABORD — la fausse île traîne 3 s après son TERM, la fenêtre
# d'observation est donc large et déterministe.
env_sonde s1 bash "$DEPOT/islansia.sh" stop \
    > "$T/journal/s1-stop.out" 2> "$T/journal/s1-stop.err" &
STOP_S1=$!
ORDRE_S1=0
for _ in $(seq 1 60); do
    if [[ -f $T/pids/island-s1.pid.term ]] \
        && pid_mort "$PONT_S1" \
        && pid_vivant "$ILE_S1"; then
        ORDRE_S1=1
        break
    fi
    sleep 0.1
done
if (( ORDRE_S1 )); then ok "S1q ordre stop : pont mort AVANT la fin de l'île"; else ko "S1q ordre stop" "pont encore vivant ou île déjà morte dans la fenêtre"; fi
wait "$STOP_S1" || true
assert_eq "S1r stdout de stop exact (contrat banc A1h)" "$(cat "$T/journal/s1-stop.out")" '{"stopped":true}'
if attendre 5000 pid_mort "$PONT_S1"; then ok "S1s pont mort après stop"; else ko "S1s pont mort après stop" "pid $PONT_S1 encore présent"; fi
if attendre 5000 pid_mort "$ILE_S1"; then ok "S1t île arrêtée par stop"; else ko "S1t île arrêtée par stop" "pid $ILE_S1 encore présent"; fi
if [[ ! -e $RECORD_S1 ]]; then ok "S1u record pont retiré"; else ko "S1u record pont retiré" "présent"; fi
if [[ ! -e $T/s1/state/islansia/pleamar.pid ]]; then ok "S1v record pleamar retiré"; else ko "S1v record pleamar retiré" "présent"; fi

# --- S2 : pont déjà actif détenu HORS du lanceur -----------------------------
echo "== S2 pont déjà actif sur la cible : launch ne casse rien =="

preparer_tag s2
remplir_env s2
"${ENV_SONDE[@]}" "$CAVA_DEFAUT" --output "$T/s2/runtime/islansia-cava/colors.json" \
    > "$T/journal/s2-holder.log" 2>&1 &
HOLDER=$!
suivre "$HOLDER"
if attendre 8000 conf_titulaire "$HOLDER"; then
    ok "S2a titulaire actif sur la cible (conf posée)"
else
    ko "S2a titulaire actif sur la cible" "pas de conf en 8 s — $(head -c 200 "$T/journal/s2-holder.log")"
fi

lancer s2
if attendre 20000 pret s2; then ok "S2b launch prêt malgré le titulaire"; else ko "S2b launch prêt malgré le titulaire" "$(tail -c 300 "$T/journal/s2.err")"; fi
assert_contient "S2c constat « déjà actif » affiché (exit 6 = constat, pas échec)" \
    "$(cat "$T/journal/s2.err")" "pont cava déjà actif sur la cible"
if [[ ! -e $T/s2/state/islansia/pont.pid ]]; then
    ok "S2d aucun record pont pour un pont non détenu"
else
    ko "S2d aucun record pont pour un pont non détenu" "$(cat "$T/s2/state/islansia/pont.pid")"
fi
if pid_vivant "$HOLDER"; then ok "S2e le titulaire n'a pas été cassé par launch"; else ko "S2e le titulaire n'a pas été cassé par launch" "mort"; fi
if json_ok "$T/s2/runtime/islansia-cava/colors.json" "d.get('cava_alive') is True"; then
    ok "S2f les couleurs continuent (JSON vivant du titulaire)"
else
    ko "S2f les couleurs continuent" "JSON absent ou mort"
fi

# P3-5 (passe 45) : stop émet désormais des constats sur STDERR (état du nom
# notifications) — le stdout reste exactement {"stopped":true} (contrat banc
# A1h) ; les flux sont donc capturés SÉPARÉMENT ici comme le fait S1.
env_sonde s2 bash "$DEPOT/islansia.sh" stop > "$T/journal/s2-stop.out" 2> "$T/journal/s2-stop.err"
assert_eq "S2g stop sans pont enregistré : île arrêtée, JSON inchangé" "$(cat "$T/journal/s2-stop.out")" '{"stopped":true}'
if pid_vivant "$HOLDER"; then ok "S2h le titulaire survit au stop (il n'appartient pas à ce lanceur)"; else ko "S2h le titulaire survit au stop" "tué"; fi

# --- S3 : cava absent → launch continue, constat affiché ---------------------
echo "== S3 binaire cava absent : launch continue sans pont =="

preparer_tag s3
CAVA_SONDE_COURANT=$T/bin/inexistant
env_sonde s3 bash "$DEPOT/islansia.sh" launch \
    > "$T/journal/s3.out" 2> "$T/journal/s3.err" &
suivre "$!"
if attendre 20000 pret s3; then ok "S3a launch prêt sans binaire cava"; else ko "S3a launch prêt sans binaire cava" "$(tail -c 300 "$T/journal/s3.err")"; fi
assert_contient "S3b constat d'absence affiché" "$(cat "$T/journal/s3.err")" \
    "ISLANSIA_CAVA désigne un binaire non exécutable"
if [[ ! -e $T/s3/state/islansia/pont.pid ]]; then ok "S3c aucun record pont"; else ko "S3c aucun record pont" "présent"; fi
ST3_OUT=$(env_sonde s3 bash "$DEPOT/islansia.sh" status 2>"$T/journal/s3-status.err")
assert_eq "S3d status exact sans pont (contrat banc)" "$ST3_OUT" '{"recorded_running":true}'
assert_absent "S3e status sans ligne pont (aucun record)" "$(cat "$T/journal/s3-status.err")" "pont enregistré"
DOC3=$(env_sonde s3 bash "$DEPOT/islansia.sh" doctor 2>/dev/null)
assert_contient "S3f doctor : pont non enregistré" "$DOC3" '{"pont":{"recorded":false}}'
# P3-5 : flux séparés (le stop émet des constats sur stderr depuis la passe 45).
env_sonde s3 bash "$DEPOT/islansia.sh" stop > "$T/journal/s3-stop.out" 2> "$T/journal/s3-stop.err"
assert_eq "S3g stop sans pont = no-op propre (île arrêtée)" "$(cat "$T/journal/s3-stop.out")" '{"stopped":true}'
CAVA_SONDE_COURANT=$CAVA_DEFAUT

# --- S4 + S5 : survie après la mort du shell launch, puis adoption -----------
echo "== S4 SIGKILL du lanceur : le pont et l'île survivent =="

preparer_tag s4
lancer s4
LANCEUR_S4=$DERNIER_LANCEUR
if attendre 20000 pret s4; then ok "S4a launch prêt"; else ko "S4a launch prêt" "$(tail -c 300 "$T/journal/s4.err")"; fi
PONT_S4=$(pid_pont s4)
ILE_S4=$(pid_ile s4)
kill -KILL "$LANCEUR_S4" 2>/dev/null || true
LANCEUR_ETAT=$(etat_proc "$LANCEUR_S4")
if [[ -z $LANCEUR_ETAT || $LANCEUR_ETAT == Z ]]; then
    ok "S4a' lanceur bien tué (pid disparu/récolté ou zombie)"
else
    ko "S4a' lanceur bien tué" "état=$LANCEUR_ETAT"
fi
sleep 0.5
if pid_vivant "$PONT_S4"; then ok "S4b pont SURVIT à la mort du shell launch (orphelin)"; else ko "S4b pont SURVIT à la mort du shell launch" "mort"; fi
if pid_vivant "$ILE_S4"; then ok "S4c l'île survit aussi (même mécanique d'enfant)"; else ko "S4c l'île survit aussi" "morte"; fi
if [[ -f $T/s4/state/islansia/pont.pid ]]; then ok "S4d record pont intact après la mort du lanceur"; else ko "S4d record pont intact" "absent"; fi

echo "== S5 île tuée, pont survivant : le launch suivant l'adopte =="

tuer_arbre "$ILE_S4"
remplir_env s4
"${ENV_SONDE[@]}" bash "$DEPOT/islansia.sh" launch \
    > "$T/journal/s5.out" 2> "$T/journal/s5.err" &
suivre "$!"
if attendre 20000 pret s5; then ok "S5a relance prête"; else ko "S5a relance prête" "$(tail -c 300 "$T/journal/s5.err")"; fi
assert_contient "S5b constat d'adoption affiché" "$(cat "$T/journal/s5.err")" \
    "pont cava déjà actif (enregistré ici : pid $PONT_S4"
if pid_vivant "$PONT_S4"; then ok "S5c le MÊME pont sert la nouvelle île (pas de second pont)"; else ko "S5c le MÊME pont sert la nouvelle île" "mort"; fi
if grep -q "^$PONT_S4 " "$T/s4/state/islansia/pont.pid" 2>/dev/null; then
    ok "S5d record inchangé (pid conservé)"
else
    ko "S5d record inchangé (pid conservé)" "$(cat "$T/s4/state/islansia/pont.pid" 2>/dev/null)"
fi
# P3-5 : flux séparés (le stop émet des constats sur stderr depuis la passe 45).
env_sonde s4 bash "$DEPOT/islansia.sh" stop > "$T/journal/s5-stop.out" 2> "$T/journal/s5-stop.err"
assert_eq "S5e stop nettoie le pont adopté puis l'île" "$(cat "$T/journal/s5-stop.out")" '{"stopped":true}'
if attendre 5000 pid_mort "$PONT_S4"; then ok "S5f pont adopté mort après stop"; else ko "S5f pont adopté mort après stop" "vivant"; fi
if [[ ! -e $T/s4/state/islansia/pont.pid ]]; then ok "S5g record retiré"; else ko "S5g record retiré" "présent"; fi

# --- S6 : stop sans rien ------------------------------------------------------
echo "== S6 stop sans aucun enregistrement : échec honnête inchangé =="

preparer_tag s6
CODE_S6=0
env_sonde s6 bash "$DEPOT/islansia.sh" stop > "$T/journal/s6.out" 2> "$T/journal/s6.err" || CODE_S6=$?
assert_eq "S6a stop sans enregistrement : exit 2" "$CODE_S6" 2
assert_contient "S6b motif inchangé" "$(cat "$T/journal/s6.err")" "aucune instance enregistrée par ce lanceur"

# --- Bilan --------------------------------------------------------------------
echo "----"
if [[ $FAIL -eq 0 ]]; then
    echo "test_launch_cava : TOUT PASSE ($PASS assertions)"
    exit 0
else
    echo "test_launch_cava : $FAIL échec(s) / $PASS pass"
    exit 1
fi
