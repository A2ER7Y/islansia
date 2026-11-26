#!/usr/bin/env bash
# test_notifications_owner.sh — P3-5 (passe 45) : le propriétaire de
# org.freedesktop.Notifications est vérifié AVANT que l'île ne prenne le nom
# (launch, lecture seule), avec comportement DÉGRADÉ EXPLICITE si un tiers
# détient, et la restitution est vérifiée au stop. Le preneur du nom reste
# l'amont épinglé (notifications.rs:277-278 AllowReplacement |
# ReplaceExisting, file à :285) — le dépôt n'ajoute que la visibilité.
#
# Banc hermétique : bus PRIVÉ (dbus-run-session) obligatoire pour les
# scénarios qui prennent le nom — JAMAIS le bureau réel. XDG_*, WAYLAND
# (kwin_wayland --virtual) et bus sont isolés par banc ; l'île réelle de
# l'utilisateur n'est jamais lancée, vue comme conflit (session distincte)
# ni touchée.
#
# Doubles :
#   - VRAI pleamar épinglé (ISLANSIA_PLEAMAR ou le chemin amont) sur une
#     scène sonde MINIMALE (surface + sys.watch("notifications")) : c'est le
#     code amont serve() qui prend le nom, identique à celui de l'île réelle
#     (le nom sur le bus RÉEL de l'île 79388 est vérifié en lecture seule en
#     fin de gate) ;
#   - faux daemon « tiers » (C/GIO, mécanique des passes 30/38/43) qui prend
#     le nom AVANT le launch avec G_BUS_NAME_OWNER_FLAGS_NONE : il ne le
#     lâche PAS (mako, daemon de bureau) — l'île amont attend en file ;
#   - faux pleamar par PATH (banc sans bus, mécanique passe 41) : couvre la
#     dégradation honnête quand la lecture est impossible.
#
# Scénarios (bus privé, réel pleamar) :
#   S1 libre→nous→restitué  launch (nom libre) → l'île devient propriétaire
#                           (lecture) → status/doctor « détenu par l'île
#                           enregistrée » → stop → « restituées : nom libre »
#                           + nom libre vérifié par lecture indépendante.
#   S2 nous-nous            relaunch SANS stop → refus bookkeeping (« déjà
#                           lancé »), le nom reste à l'île vivante (déjà
#                           propriétaire visible en status/doctor) ; sonde
#                           de classification (fonctions extraites du dépôt)
#                           épinnant la branche « nous » du pre-take —
#                           DEFENSIVE : launch n'y arrive jamais (le refus
#                           du record et le conflit de shell frappent avant).
#   S3 tiers                le tiers prend le nom AVANT le launch → launch
#                           PROCEED + constat dégradé verbatim → l'île n'a
#                           PAS le nom → status/doctor marquent le tiers →
#                           stop → « le tiers garde le nom… rien n'a fui » ;
#                           le tiers survit (jamais d'action contre lui).
#   S3b arbitrage amont     même session : launch dégradé puis mort du
#                           tiers → l'île REGAGNE le nom (file amont, passe
#                           39, sans relance) → status « détenu par l'île »
#                           → stop → restitué (nom libre).
#   S4 indéterminé          banc SANS bus (faux pleamar, mécanique passe
#                           41) : launch proceed + constats honnêtes en
#                           launch/status/doctor/stop.
#   S5 sonde de classification  bus privé sans détenteur → libre ; bus
#                           mort → indéterminé ; PATH sans busctl/gdbus →
#                           indéterminé (raison outil absent).
#
# usage : scripts/test_notifications_owner.sh
set -u

ROOT=$(cd "$(dirname "$0")/.." && pwd)
[[ -f $ROOT/islansia.sh ]] || { echo "ECHEC: islansia.sh introuvable"; exit 1; }
command -v timeout >/dev/null 2>&1 || { echo "ECHEC: timeout (coreutils) absent"; exit 1; }
command -v python3 >/dev/null 2>&1 || { echo "ECHEC: python3 absent"; exit 1; }

PASS=0
FAIL=0
SKIP=0
T=$(mktemp -d /tmp/test_notifications_owner.XXXXXX)
DEPOT=$T/depot
mkdir -p "$DEPOT/shell" "$T/bin" "$T/bin-vide" "$T/journal" "$T/pids" "$T/tmp" \
    "$T/runtime" "$T/home" "$T/config" "$T/data" "$T/state" "$T/cache"
chmod 700 "$T/runtime"
cp -- "$ROOT/islansia.sh" "$DEPOT/islansia.sh"
cp -- "$ROOT/versions.lock" "$DEPOT/versions.lock" 2>/dev/null || true

# --- Scène sonde minimale (le dépôt n'est JAMAIS modifié) ---------------------
# Même mécanique que l'île réelle : le watcher Luau inscrit le service
# notifications → pleamar amont prend le nom (notifications.rs:252/277-278).
# Syntaxe calquée sur safe-mode.plm (surface validée) et sur les permissions
# d'island.plm:33 ("notifications.*").
cat > "$DEPOT/shell/island.plm" <<'EOF'
// sonde P3-5 — harnais uniquement : scène minimale qui fait prendre
// org.freedesktop.Notifications par le binaire amont épinglé.
scene island {
    surface { size: 640, 150; anchor: center; screens: all }

    permissions { services: "notifications.*" }

    box fond { from: 0, 0; size: 640, 150; color: #15181d; }
}
EOF
cat > "$DEPOT/shell/island.luau" <<'EOF'
-- sonde P3-5 : l'inscription du watcher fait prendre le nom par le code
-- amont (notifications.rs service → serve() → RequestName).
local ok = sys.watch("notifications", function(_list)
    log("sonde-p35: notifications reçues")
end)
if not ok then
    log("sonde-p35: service notifications indisponible")
end
EOF

# --- Binaire pleamar épinglé (même résolution que session-manuelle.sh) --------
PLEAMAR_REEL=${ISLANSIA_PLEAMAR:-}
if [[ -z $PLEAMAR_REEL ]]; then
    for candidat in \
        "$ROOT/../Islansia-amont/pleamar/target/release/pleamar" \
        "$HOME/Téléchargements/Islansia-amont/pleamar/target/release/pleamar" \
        "$HOME/Islansia-amont/pleamar/target/release/pleamar" \
        "$HOME/.local/bin/pleamar" \
        /usr/local/bin/pleamar \
        /usr/bin/pleamar
    do
        if [[ -x $candidat ]]; then PLEAMAR_REEL=$candidat; break; fi
    done
fi
PEUT_REEL=1
if [[ -z $PLEAMAR_REEL || ! -x $PLEAMAR_REEL ]]; then
    PEUT_REEL=0
    echo "SKIP global réel : binaire pleamar épinglé introuvable (ISLANSIA_PLEAMAR pour le désigner)."
elif ! command -v kwin_wayland >/dev/null 2>&1; then
    PEUT_REEL=0
    echo "SKIP global réel : kwin_wayland absent (aucune session KWin virtuelle)."
elif ! command -v dbus-run-session >/dev/null 2>&1; then
    PEUT_REEL=0
    echo "SKIP global réel : dbus-run-session absent (aucun bus privé)."
fi
PEUT_TIER=1
if ! command -v gcc >/dev/null 2>&1 || ! command -v pkg-config >/dev/null 2>&1 \
    || ! pkg-config --exists gio-2.0 2>/dev/null; then
    PEUT_TIER=0
    echo "SKIP du tiers : gcc/pkg-config/gio-2.0 absent — le faux daemon ne peut pas être compilé."
fi

# --- Vérification immédiate de la scène sonde (échec franc, pas de banc à moitié)
if (( PEUT_REEL )); then
    "$PLEAMAR_REEL" --check "$DEPOT/shell/island.plm" >/dev/null 2>&1 \
        || { echo "ECHEC: la scène sonde est refusée par pleamar --check"; exit 1; }
fi

# --- Doubles factices ----------------------------------------------------------

# CLI stub : `cli doctor` réussit sans binaire Rust ni détection.
printf '#!/bin/sh\nexit 0\n' > "$T/bin/islansia-stub"
chmod +x "$T/bin/islansia-stub"

# Faux daemon TIERS (C/GIO — mécanique des passes 30/38/43) : prend le nom et
# NE le lâche PAS (G_BUS_NAME_OWNER_FLAGS_NONE : ni AllowReplacement, ni
# ReplaceExisting). L'île amont qui arrive derrière attend en file (:285).
if (( PEUT_TIER )); then
    cat > "$T/fake_tier.c" <<'CEOF'
#include <gio/gio.h>
#include <glib-unix.h>
#include <stdio.h>
#include <signal.h>
static GMainLoop *loop = NULL;
static void on_acquired(GDBusConnection *c, const char *name, gpointer d) {
    (void)c;
    printf("%d\n", (int)getpid());
    fflush(stdout);
}
static void on_lost(GDBusConnection *c, const char *name, gpointer d) {
    (void)c;
    printf("perdu %s\n", name);
    fflush(stdout);
}
int main(void) {
    loop = g_main_loop_new(NULL, FALSE);
    g_bus_own_name(G_BUS_TYPE_SESSION, "org.freedesktop.Notifications",
                   G_BUS_NAME_OWNER_FLAGS_NONE, on_acquired, NULL, on_lost, NULL, NULL);
    g_unix_signal_add(SIGTERM, (GSourceFunc)g_main_loop_quit, loop);
    g_main_loop_run(loop);
    return 0;
}
CEOF
    # shellcheck disable=SC2046  # découpage voulu (justification hors directive)
    gcc -O2 -o "$T/fake_tier" "$T/fake_tier.c" $(pkg-config --cflags --libs gio-2.0) \
        || { echo "ECHEC: compilation du faux daemon tiers"; exit 1; }
fi

# Faux pleamar (banc S4 sans bus — mécanique passe 41) : readiness, --check,
# --version conforme au lock, instance vivante à cmdline préservée. Il vit
# dans $T/bin-faux : le même nom `pleamar` désigne le binaire ÉPINGLÉ dans
# $T/bin (session réelle) et le FAUX dans $T/bin-faux (banc sans bus).
mkdir -p "$T/bin-faux"
cat > "$T/bin-faux/pleamar" <<'EOF'
#!/usr/bin/env bash
case $1 in
    --check) exit 0 ;;
    --version) printf 'pleamar 0.4.31 · language 0.4\n'; exit 0 ;;
    --say)
        pid=$(cat "$SONDE_ISLAND_PIDFILE" 2>/dev/null || printf '0')
        printf 'sonde pid %s panel 800×150 pret\n' "$pid"
        exit 0 ;;
    --scene)
        printf '%s\n' "$$" > "$SONDE_ISLAND_PIDFILE"
        trap 'kill "${fils:-}" 2>/dev/null; exit 0' TERM INT
        sleep 600 &
        fils=$!
        wait "$fils"
        exit 0 ;;
    *) exit 0 ;;
esac
EOF
chmod +x "$T/bin-faux/pleamar"

# --- Outils du banc ------------------------------------------------------------
ok() { echo "PASS $1"; PASS=$(( PASS + 1 )); }
ko() { echo "FAIL $1: $2"; FAIL=$(( FAIL + 1 )); }
skip() { echo "SKIP $1"; SKIP=$(( SKIP + 1 )); }
assert_eq() {
    if [[ $2 == "$3" ]]; then ok "$1"; else ko "$1" "attendu [$3] obtenu [$2]"; fi
}
assert_contient() {
    if [[ $2 == *"$3"* ]]; then ok "$1"; else ko "$1" "« $3 » absent — obtenu [$2]"; fi
}
assert_absent() {
    if [[ $2 != *"$3"* ]]; then ok "$1"; else ko "$1" "« $3 » présent à tort — obtenu [$2]"; fi
}
journal() { cat "$T/journal/$1" 2>/dev/null || printf ''; }
fichier() { cat "$T/pids/$1" 2>/dev/null || printf ''; }

# Sonde de classification : fonctions EXTRAITES du dépôt copié — la branche
# « nous » du pre-take est défensive (launch n'y arrive jamais : le refus du
# record vivant et le conflit de shell frappent avant), la sonde l'épinned au
# niveau unitaire en reproduisant son seul prérequis (un record de lanceur).
generer_sonde() {  # $1 = chemin
    {
        printf '#!/usr/bin/env bash\n'
        printf '# Généré par test_notifications_owner.sh — fonctions extraites de %s\n' "$DEPOT/islansia.sh"
        sed -n \
            -e '/^NOTIF_NAME=/p' \
            -e "/^NOTIF_PID=''/p" \
            -e '/^NOTIF_OUR_PID=/p' \
            -e '/^notifications_proprietaire()/,/^}/p' \
            -e '/^notifications_profil_ile()/,/^}/p' \
            -e '/^notifications_classe()/,/^}/p' \
            -e '/^notifications_constat_avant_island()/,/^}/p' \
            "$DEPOT/islansia.sh"
        printf '\nSCENE_DIR=%q\nSCENE_FILE=island.plm\n' "$DEPOT/shell"
        # Littéraux voulus dans la sonde générée (SC2016) : ${1:-} doit rester
        # une expression de la sonde, pas du générateur.
        # shellcheck disable=SC2016
        printf 'NOTIF_OUR_PID=${1:-}\nnotifications_constat_avant_island\n'
    } > "$1"
    chmod +x "$1"
}
generer_sonde "$T/sonde-classification.sh"

# --- Session réelle (S1/S2/S2e/S3/S3b) — bus PRIVÉ, jamais le bureau ----------
cat > "$T/session-reelle.sh" <<'SEOF'
#!/usr/bin/env bash
# Généré par test_notifications_owner.sh — SÉQUENCE uniquement (bus privé de
# dbus-run-session) ; les assertions vivent dans le banc appelant, sur les
# journaux et les fichiers de pids. L'environnement sandboxé est hérité du
# banc appelant.
set -u
T=$BANC_T
DEPOT=$BANC_DEPOT
attendre() {  # attendre <limite_ms> <fonction> [args…] — réévalué à chaque tour
    local limite
    limite=$(( $(date +%s%3N) + $1 ))
    shift
    until "$@"; do
        (( $(date +%s%3N) < limite )) || return 1
        sleep 0.1
    done
}
soit_pret() { grep -q '"ready":true' "$T/journal/$1.out" 2>/dev/null; }
pid_ile() { cut -d ' ' -f1 < "$BANC_STATE/islansia/pleamar.pid" 2>/dev/null || printf ''; }
# Lecture INDÉPENDANTE du propriétaire (la même que celle du code sous test,
# refaite par le banc lui-même) : pid du propriétaire, '' si libre/injoignable.
proprietaire() {
    local out
    out=$(busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
        org.freedesktop.DBus GetConnectionUnixProcessID s org.freedesktop.Notifications 2>/dev/null) \
        || { printf ''; return 0; }
    [[ $out =~ ^u\ ([0-9]+)$ ]] || { printf ''; return 0; }
    printf '%s\n' "${BASH_REMATCH[1]}"
}
proprietaire_est() { [[ $(proprietaire) == "$1" ]]; }
socket_la() { [[ -S $1 ]]; }
declare -a LANCS=()

# kwin virtuel DANS la session privée (patron session_jetable.sh:575-578) : le
# socket wayland naît dans le XDG_RUNTIME_DIR sandboxé, le bus est celui de
# dbus-run-session — le bureau réel n'est jamais contacté.
kwin_wayland --virtual --socket islansia-p35 --width 800 --height 480 \
    --no-lockscreen --no-global-shortcuts --no-kactivities &
KWIN=$!
attendre 15000 socket_la "$XDG_RUNTIME_DIR/islansia-p35" \
    || { echo "ECHEC session: socket kwin absent en 15 s" >&2; kill "$KWIN" 2>/dev/null || true; exit 97; }

# --- S1 : nom libre → l'île prend → restitué au stop ---------------------------
rm -f -- "$BANC_RUNTIME/pleamar/island.sock" 2>/dev/null || true
bash "$DEPOT/islansia.sh" launch > "$T/journal/s1.out" 2> "$T/journal/s1.err" &
LANCS+=("$!")
attendre 30000 soit_pret s1 || true
ILE_S1=$(pid_ile)
printf '%s\n' "$ILE_S1" > "$T/pids/s1-island"
attendre 8000 proprietaire_est "$ILE_S1" || true
proprietaire > "$T/pids/s1-owner"
bash "$DEPOT/islansia.sh" status > "$T/journal/s1-status.out" 2> "$T/journal/s1-status.err"
bash "$DEPOT/islansia.sh" doctor > "$T/journal/s1-doctor.out" 2>/dev/null
printf '%s\n' "$?" > "$T/journal/s1-doctor.code"
bash "$DEPOT/islansia.sh" stop > "$T/journal/s1-stop.out" 2> "$T/journal/s1-stop.err"
sleep 0.3
proprietaire > "$T/pids/s1-owner-apres"

# --- S2 : nous-nous (relaunch SANS stop → refus bookkeeping, nom conservé) ----
rm -f -- "$BANC_RUNTIME/pleamar/island.sock" 2>/dev/null || true
bash "$DEPOT/islansia.sh" launch > "$T/journal/s2.out" 2> "$T/journal/s2.err" &
LANCS+=("$!")
attendre 30000 soit_pret s2 || true
ILE_S2=$(pid_ile)
printf '%s\n' "$ILE_S2" > "$T/pids/s2-island"
sleep 0.2
proprietaire > "$T/pids/s2-owner"
bash "$DEPOT/islansia.sh" launch > "$T/journal/s2-refus.out" 2> "$T/journal/s2-refus.err"
printf '%s\n' "$?" > "$T/journal/s2-refus.code"
sleep 0.2
proprietaire > "$T/pids/s2-owner-apres-refus"
bash "$DEPOT/islansia.sh" status > "$T/journal/s2-status.out" 2> "$T/journal/s2-status.err"
bash "$DEPOT/islansia.sh" doctor > "$T/journal/s2-doctor.out" 2>/dev/null
printf '%s\n' "$?" > "$T/journal/s2-doctor.code"
# S2e : sonde de classification (branche « nous » du pre-take — unitaire).
bash "$BANC_SONDE" "$ILE_S2" > "$T/journal/s2-probe.out" 2> "$T/journal/s2-probe.err"
bash "$DEPOT/islansia.sh" stop > "$T/journal/s2-stop.out" 2> "$T/journal/s2-stop.err"

# --- S3 : le tiers prend AVANT le launch → dégradé explicite -------------------
if [[ $BANC_PEUT_TIER == 1 ]]; then
    "$T/fake_tier" > "$T/journal/tier-s3.log" 2>&1 &
    TIER_S3=$!
    printf '%s\n' "$TIER_S3" > "$T/pids/tier-s3"
    attendre 8000 proprietaire_est "$TIER_S3" || true
    proprietaire > "$T/pids/s3-owner-avant"
    rm -f -- "$BANC_RUNTIME/pleamar/island.sock" 2>/dev/null || true
    bash "$DEPOT/islansia.sh" launch > "$T/journal/s3.out" 2> "$T/journal/s3.err" &
    LANCS+=("$!")
    attendre 30000 soit_pret s3 || true
    ILE_S3=$(pid_ile)
    printf '%s\n' "$ILE_S3" > "$T/pids/s3-island"
    sleep 0.2
    proprietaire > "$T/pids/s3-owner-apres-launch"
    bash "$DEPOT/islansia.sh" status > "$T/journal/s3-status.out" 2> "$T/journal/s3-status.err"
    bash "$DEPOT/islansia.sh" doctor > "$T/journal/s3-doctor.out" 2>/dev/null
    printf '%s\n' "$?" > "$T/journal/s3-doctor.code"
    bash "$DEPOT/islansia.sh" stop > "$T/journal/s3-stop.out" 2> "$T/journal/s3-stop.err"
    sleep 0.2
    proprietaire > "$T/pids/s3-owner-apres-stop"
    if kill -0 "$TIER_S3" 2>/dev/null; then printf 'vivant\n'; else printf 'mort\n'; fi \
        > "$T/pids/s3-tier-vivant"

    # --- S3b : arbitrage amont — mort du tiers → l'île regagne (sans relance) --
    rm -f -- "$BANC_RUNTIME/pleamar/island.sock" 2>/dev/null || true
    bash "$DEPOT/islansia.sh" launch > "$T/journal/s3b.out" 2> "$T/journal/s3b.err" &
    LANCS+=("$!")
    attendre 30000 soit_pret s3b || true
    ILE_S3B=$(pid_ile)
    printf '%s\n' "$ILE_S3B" > "$T/pids/s3b-island"
    sleep 0.2
    proprietaire > "$T/pids/s3b-owner-apres-launch"
    kill -TERM "$TIER_S3" 2>/dev/null || true
    attendre 8000 proprietaire_est "$ILE_S3B" || true
    proprietaire > "$T/pids/s3b-owner-apres-tier-mort"
    bash "$DEPOT/islansia.sh" status > "$T/journal/s3b-status.out" 2> "$T/journal/s3b-status.err"
    bash "$DEPOT/islansia.sh" stop > "$T/journal/s3b-stop.out" 2> "$T/journal/s3b-stop.err"
    sleep 0.3
    proprietaire > "$T/pids/s3b-owner-apres-stop"
fi

# --- Nettoyage fin de session ---------------------------------------------------
for l in "${LANCS[@]}"; do kill -TERM "$l" 2>/dev/null || true; done
sleep 0.3
for l in "${LANCS[@]}"; do kill -KILL "$l" 2>/dev/null || true; done
kill "$KWIN" 2>/dev/null || true
exit 0
SEOF

if (( PEUT_REEL )); then
    ln -sf "$(readlink -f -- "$PLEAMAR_REEL")" "$T/bin/pleamar"
    echo "== Session réelle (bus privé + kwin virtuel + pleamar épinglé) =="
    # Toute la session (kwin, launches, stops, lectures) vit sur le bus PRIVÉ
    # de dbus-run-session avec un environnement sandboxé — le bureau réel
    # n'est jamais contacté et l'île réelle de l'utilisateur n'est jamais
    # lancée ni vue comme conflit (WAYLAND_DISPLAY et bus DISTINCTS).
    session_code=0
    env XDG_RUNTIME_DIR="$T/runtime" XDG_DATA_HOME="$T/data" \
        XDG_CONFIG_HOME="$T/config" XDG_STATE_HOME="$T/state" \
        XDG_CACHE_HOME="$T/cache" HOME="$T/home" TMPDIR="$T/tmp" \
        WAYLAND_DISPLAY=islansia-p35 \
        PATH="$T/bin:/usr/bin:/bin" LANG=C.UTF-8 \
        ISLANSIA_CLI="$T/bin/islansia-stub" ISLANSIA_CAVA="$T/bin/inexistant" \
        BANC_T="$T" BANC_DEPOT="$DEPOT" BANC_STATE="$T/state" \
        BANC_RUNTIME="$T/runtime" BANC_SONDE="$T/sonde-classification.sh" \
        BANC_PEUT_TIER="$PEUT_TIER" \
        timeout 420 dbus-run-session -- bash "$T/session-reelle.sh" \
        > "$T/journal/session.out" 2> "$T/journal/session.err" || session_code=$?
    if (( session_code == 0 )); then
        ok "R1 session privée menée à terme (kwin + 3 launches + 3 stops)"
    else
        ko "R1 session privée menée à terme" "code $session_code — $(tail -c 300 "$T/journal/session.err")"
    fi
else
    skip "R1 session réelle (pleamar épinglé/kwin/dbus-run-session absent)"
fi

# --- S1 : libre → nous → restitué ------------------------------------------------
if (( PEUT_REEL )); then
    echo "== S1 nom libre : launch → l'île propriétaire → stop → restitué =="
    ILE_S1=$(fichier s1-island)
    assert_contient "S1a pre-take « nom libre » (stderr de launch)" \
        "$(journal s1.err)" "notifications : nom libre sur le bus — l’île prendra org.freedesktop.Notifications."
    LIGNE_READY=$(grep '"ready"' "$T/journal/s1.out" 2>/dev/null | head -n 1 || true)
    MOTIF_READY='^\{"ready":true,"readiness_ms":[0-9]+\}$'
    if [[ $LIGNE_READY =~ $MOTIF_READY ]]; then
        ok "S1b stdout de launch inchangé (contrat banc {\"ready\":true,\"readiness_ms\":N})"
    else
        ko "S1b stdout de launch inchangé" "[$LIGNE_READY]"
    fi
    assert_eq "S1c l'île (pid $ILE_S1) est PROPRIÉTAIRE du nom (lecture indépendante)" \
        "$(fichier s1-owner)" "$ILE_S1"
    assert_eq "S1d stdout de status exact (contrat banc)" \
        "$(journal s1-status.out)" '{"recorded_running":true}'
    assert_contient "S1e status : « détenu par l'île enregistrée »" \
        "$(journal s1-status.err)" "notifications détenues par l’île enregistrée (pid $ILE_S1)."
    assert_contient "S1f doctor : ligne JSON detenu_par_ile" \
        "$(journal s1-doctor.out)" "{\"notifications\":{\"etat\":\"detenu_par_ile\",\"pid\":$ILE_S1}"
    assert_eq "S1g doctor exit préservé (0)" "$(journal s1-doctor.code)" 0
    assert_eq "S1h stdout de stop exact (contrat banc)" \
        "$(journal s1-stop.out)" '{"stopped":true}'
    assert_contient "S1i stop : état AVANT arrêt (l'île détenait)" \
        "$(journal s1-stop.err)" "notifications détenues par l’île (pid $ILE_S1) — restitution attendue à l’arrêt."
    assert_contient "S1j stop : « restituées : nom libre »" \
        "$(journal s1-stop.err)" "notifications restituées : nom libre sur le bus."
    assert_eq "S1k nom LIBRE après stop (lecture indépendante)" "$(fichier s1-owner-apres)" ''
    assert_absent "S1l run nominal sans constat tiers" \
        "$(journal s1.err)$(journal s1-stop.err)" "détenues par un tiers"
else
    skip "S1 libre→nous→restitué (session réelle indisponible)"
fi

# --- S2 : nous-nous ---------------------------------------------------------------
if (( PEUT_REEL )); then
    echo "== S2 nous-nous : relaunch sans stop → refus, nom conservé =="
    ILE_S2=$(fichier s2-island)
    assert_eq "S2a relaunch refusée par le bookkeeping (exit 2)" \
        "$(journal s2-refus.code)" 2
    assert_contient "S2b motif du refus inchangé" \
        "$(journal s2-refus.err)" "Islansia est déjà lancé par ce lanceur"
    assert_eq "S2c le nom RESTE à l'île vivante (aucune seconde île)" \
        "$(fichier s2-owner-apres-refus)" "$ILE_S2"
    assert_contient "S2d status : « déjà propriétaire » visible" \
        "$(journal s2-status.err)" "notifications détenues par l’île enregistrée (pid $ILE_S2)."
    assert_contient "S2e doctor : detenu_par_ile" \
        "$(journal s2-doctor.out)" "{\"notifications\":{\"etat\":\"detenu_par_ile\",\"pid\":$ILE_S2}"
    assert_contient "S2f sonde de classification : branche « nous » du pre-take" \
        "$(journal s2-probe.err)" "nom déjà détenu par l’île enregistrée (pid $ILE_S2) — reprise normale."
    assert_contient "S2g stop de l'île #2 : restitution libre" \
        "$(journal s2-stop.err)" "notifications restituées : nom libre sur le bus."
    assert_eq "S2h stdout de stop exact" "$(journal s2-stop.out)" '{"stopped":true}'
else
    skip "S2 nous-nous (session réelle indisponible)"
fi

# --- S3 : tiers --------------------------------------------------------------------
if (( PEUT_REEL && PEUT_TIER )); then
    echo "== S3 tiers : dégradé explicite, jamais d'action contre lui =="
    TIER_S3=$(fichier tier-s3)
    assert_eq "S3a le tiers détient le nom AVANT le launch" \
        "$(fichier s3-owner-avant)" "$TIER_S3"
    LIGNE_READY3=$(grep '"ready"' "$T/journal/s3.out" 2>/dev/null | head -n 1 || true)
    MOTIF_READY3='^\{"ready":true,"readiness_ms":[0-9]+\}$'
    if [[ $LIGNE_READY3 =~ $MOTIF_READY3 ]]; then
        ok "S3b launch PROCEED malgré le tiers (île prête)"
    else
        ko "S3b launch PROCEED malgré le tiers" "[$LIGNE_READY3]"
    fi
    assert_contient "S3c constat dégradé verbatim (stderr de launch)" \
        "$(journal s3.err)" "notifications détenues par un tiers (pid $TIER_S3) — île en file"
    assert_eq "S3d l'île n'a PAS pris le nom (toujours le tiers)" \
        "$(fichier s3-owner-apres-launch)" "$TIER_S3"
    assert_contient "S3e l'amont annonce la file (message upstream verbatim)" \
        "$(journal s3.err)" "another program has them and will not let them go"
    assert_contient "S3f status : constat tiers" \
        "$(journal s3-status.err)" "notifications détenues par un tiers (pid $TIER_S3) — île en file."
    assert_contient "S3g doctor : ligne JSON tiers" \
        "$(journal s3-doctor.out)" "{\"notifications\":{\"etat\":\"tiers\",\"pid\":$TIER_S3}"
    assert_eq "S3h stdout de stop exact" "$(journal s3-stop.out)" '{"stopped":true}'
    assert_contient "S3i stop : l'île était en file" \
        "$(journal s3-stop.err)" "notifications détenues par un tiers (pid $TIER_S3) — l’île était en file."
    assert_contient "S3j stop : « le tiers garde… rien n'a fui »" \
        "$(journal s3-stop.err)" "l’île n’a jamais détenu les notifications ; rien n’a fui."
    assert_eq "S3k le tiers SURVIT au stop (jamais d'action contre lui)" \
        "$(fichier s3-tier-vivant)" "vivant"
    assert_eq "S3l le nom reste au tiers après stop" \
        "$(fichier s3-owner-apres-stop)" "$TIER_S3"
else
    skip "S3 tiers (session réelle ou compilateur gio absent)"
fi

# --- S3b : arbitrage amont ----------------------------------------------------------
if (( PEUT_REEL && PEUT_TIER )); then
    echo "== S3b arbitrage : mort du tiers → l'île regagne (sans relance) =="
    ILE_S3B=$(fichier s3b-island)
    TIER_S3=$(fichier tier-s3)
    assert_contient "S3b-a relaunch dégradée (tiers encore détenteur)" \
        "$(journal s3b.err)" "notifications détenues par un tiers (pid $TIER_S3) — île en file"
    assert_eq "S3b-b mort du tiers → l'île REGAGNE le nom (file amont, passe 39)" \
        "$(fichier s3b-owner-apres-tier-mort)" "$ILE_S3B"
    assert_contient "S3b-c status : « détenu par l'île enregistrée »" \
        "$(journal s3b-status.err)" "notifications détenues par l’île enregistrée (pid $ILE_S3B)."
    assert_contient "S3b-d stop : restitution libre" \
        "$(journal s3b-stop.err)" "notifications restituées : nom libre sur le bus."
    assert_eq "S3b-e nom LIBRE après stop" "$(fichier s3b-owner-apres-stop)" ''
else
    skip "S3b arbitrage (session réelle ou compilateur gio absent)"
fi

# --- S4 : indéterminé (banc sans bus — mécanique passe 41) --------------------------
echo "== S4 sans bus : constats honnêtes (faux pleamar, mécanique passe 41) =="
preparer_s4() {
    mkdir -p "$T/s4/home" "$T/s4/config" "$T/s4/data" "$T/s4/state" \
        "$T/s4/cache" "$T/s4/runtime"
    chmod 700 "$T/s4/runtime"
}
ENV_S4=(
    env -i
    PATH="$T/bin-faux:/usr/bin:/bin"
    HOME="$T/s4/home"
    XDG_CONFIG_HOME="$T/s4/config"
    XDG_DATA_HOME="$T/s4/data"
    XDG_STATE_HOME="$T/s4/state"
    XDG_CACHE_HOME="$T/s4/cache"
    XDG_RUNTIME_DIR="$T/s4/runtime"
    TMPDIR="$T/tmp"
    WAYLAND_DISPLAY=wayland-sonde
    DBUS_SESSION_BUS_ADDRESS="unix:path=$T/s4/runtime/bus"
    LANG=C.UTF-8
    ISLANSIA_CLI="$T/bin/islansia-stub"
    ISLANSIA_CAVA="$T/bin/inexistant"
    SONDE_ISLAND_PIDFILE="$T/pids/s4-island"
)
preparer_s4
"${ENV_S4[@]}" bash "$DEPOT/islansia.sh" launch \
    > "$T/journal/s4.out" 2> "$T/journal/s4.err" &
LANC_S4=$!
for _ in $(seq 1 200); do
    grep -q '"ready":true' "$T/journal/s4.out" 2>/dev/null && break
    sleep 0.1
done
if grep -q '"ready":true' "$T/journal/s4.out" 2>/dev/null; then
    ok "S4a launch prêt sans aucun bus"
else
    ko "S4a launch prêt sans aucun bus" "$(tail -c 300 "$T/journal/s4.err" 2>/dev/null)"
fi
assert_contient "S4b constat indéterminé au launch" \
    "$(journal s4.err)" "notifications : propriétaire non vérifiable (bus de session injoignable)"
ST4_ERR="$T/journal/s4-status.err"
"${ENV_S4[@]}" bash "$DEPOT/islansia.sh" status \
    > "$T/journal/s4-status.out" 2> "$ST4_ERR"
assert_eq "S4c stdout de status exact (contrat banc)" \
    "$(journal s4-status.out)" '{"recorded_running":true}'
assert_contient "S4d status : état indéterminé" \
    "$(journal s4-status.err)" "notifications : état indéterminé (bus de session injoignable)"
DOC4_CODE=0
"${ENV_S4[@]}" bash "$DEPOT/islansia.sh" doctor \
    > "$T/journal/s4-doctor.out" 2>/dev/null || DOC4_CODE=$?
assert_eq "S4e doctor exit préservé (0)" "$DOC4_CODE" 0
assert_contient "S4f doctor : JSON indeterminate" \
    "$(journal s4-doctor.out)" '{"notifications":{"etat":"indetermine","raison":"bus de session injoignable"}}'
"${ENV_S4[@]}" bash "$DEPOT/islansia.sh" stop \
    > "$T/journal/s4-stop.out" 2> "$T/journal/s4-stop.err" || true
assert_eq "S4g stdout de stop exact" "$(journal s4-stop.out)" '{"stopped":true}'
assert_contient "S4h stop : état avant arrêt non vérifiable" \
    "$(journal s4-stop.err)" "notifications : état avant arrêt non vérifiable (bus de session injoignable)"
assert_contient "S4i stop : restitution non vérifiable" \
    "$(journal s4-stop.err)" "notifications : restitution non vérifiable (bus de session injoignable)"
kill -TERM "$LANC_S4" 2>/dev/null || true
wait "$LANC_S4" 2>/dev/null || true

# --- S5 : sonde de classification (hors banc réel) ----------------------------------
echo "== S5 sonde de classification : libre / bus mort / outils absents =="
S5_LIBRE_CODE=0
S5_LIBRE_ERR=''
if command -v dbus-run-session >/dev/null 2>&1; then
    S5_LIBRE_ERR=$(timeout 60 dbus-run-session -- \
        bash "$T/sonde-classification.sh" '' 2>&1 >/dev/null) || S5_LIBRE_CODE=$?
    assert_eq "S5a bus privé sans détenteur → constat « libre » (exit 0)" \
        "$S5_LIBRE_CODE" 0
    assert_contient "S5a' le constat porte le nom libre" \
        "$S5_LIBRE_ERR" "notifications : nom libre sur le bus — l’île prendra org.freedesktop.Notifications."
else
    skip "S5a bus privé (dbus-run-session absent)"
fi
S5_MORT_ERR=$(env -i PATH="$T/bin:/usr/bin:/bin" \
    DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent/bus-xyz" \
    /usr/bin/bash "$T/sonde-classification.sh" '' 2>&1 >/dev/null)
assert_contient "S5b bus mort → indéterminé (raison bus)" \
    "$S5_MORT_ERR" "notifications : propriétaire non vérifiable (bus de session injoignable)"
S5_OUTIL_ERR=$(env -i PATH="$T/bin-vide" \
    /usr/bin/bash "$T/sonde-classification.sh" '' 2>&1 >/dev/null)
assert_contient "S5c PATH sans busctl/gdbus → indéterminé (raison outil absent)" \
    "$S5_OUTIL_ERR" "notifications : propriétaire non vérifiable (outil de lecture du bus absent"

# --- Bilan ----------------------------------------------------------------------------
echo "----"
if (( FAIL == 0 )); then
    echo "test_notifications_owner : TOUT PASSE ($PASS assertions, $SKIP skips honnêtes)"
    exit 0
else
    echo "test_notifications_owner : $FAIL échec(s) / $PASS pass / $SKIP skips"
    exit 1
fi
