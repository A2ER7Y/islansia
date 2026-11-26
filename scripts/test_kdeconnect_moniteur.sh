#!/usr/bin/env bash
# test_kdeconnect_moniteur.sh — P3-11 (passe 51) : reprise BORNÉE du moniteur
# KDE Connect et ÉTANCHÉITÉ de ses événements.
#
# Constats de la passe (sonde M, bus privé, 2026-11-14) :
#   M1  `gdbus monitor --dest org.kde.kdeconnect` lancé SANS propriétaire VIT
#       (imprime « The name … does not have an owner ») — kdeconnectd absent au
#       boot n'est PAS une mort du monitor ;
#   M2  daemon démarré PLUS TARD → les signaux arrivent au monitor D'ORIGINE
#       (le cas « démarre après l'île » du conseil est couvert SANS relance) ;
#   M3  mort du daemon en plein flux → le monitor SURVIT (l'hypothèse du
#       conseil « la sortie du monitor arrive alors » est RÉFUTÉE) ;
#   M4  daemon réapparu → le MÊME monitor reçoit à nouveau.
# La relance bornée ne sert donc qu'à la mort RÉELLE du monitor (kill externe,
# crash gdbus, bus session mort) — détection = callback on_exit du spawn amont
# (logic_luau.rs:1626-1633).
#
# Scénarios (bus PRIVÉ custom, réel pleamar épinglé, scène sonde RENOMMÉE
# copiée du dépôt — jamais le dépôt modifié, jamais le bureau réel) :
#   S0  hygiène : aucun kdeconnectd orphelin de banc au départ
#   S1  daemon présent → ring traité (mode 3) puis miss (retour) — re-joue la
#       chaîne prouvée passe 30 (T3) sur le code monitor reworké
#   S2  monitor TUÉ (kill -9) → relance bornée loggée (essai 2/3) → NOUVEAU
#       pid → un ring émis APRÈS la relance est traité (mode 3)
#   S3  daemon ABSENT au boot → monitor vivant, aucun décroché → daemon
#       apparaissant PLUS TARD (sentinelle, DANS la session) → ring traité
#       (le cas « démarre après l'île » du conseil)
#   S4  3 morts consécutives → décroché permanent loggé UNE fois (verbatim
#       « island: moniteur kdeconnect indisponible »), plus AUCUN enfant 3 s
#       plus tard (pas de boucle infinie), un ring n'atteint plus la logique
#   S5  ÉTANCHÉITÉ : numéro et contact bidons RÉALISTES semés dans les signaux
#       du faux daemon — AUCUN journal ne les contient (ni entier, ni
#       fragment) ; aucune erreur runtime brute ; événement interne minimisé
#       (l'île ne logge que des lignes techniques sans contenu)
#   S6  hygiène finale : le banc n'a créé AUCUN kdeconnectd orphelin
#   S7  P3-20 (passe 53) — PERMISSION et FORMAT du flux monitor :
#       (a) un spawn DÉVIÉ via run:"gdbus monitor" (gdbus call) est REFUSÉ
#           par pleamar : pcall échoue avec le message verbatim amont
#           (logic_luau.rs:300) « 'gdbus' is allowed only as `gdbus monitor…`,
#           not with [...] » — sonde dédiée, bloc ajouté à la copie /tmp
#           UNIQUEMENT (ni le dépôt ni l'île réelle ne tentent ce spawn) ;
#       (b) un monitor SANS --dest PASSE la permission (préfixe [monitor],
#           arguments libres — command_allowed logic_luau.rs:280-289) mais
#           meurt à l'amorçage : exit=1 mesuré via on_exit, aucun flux, et
#           AUCUN enfant dévié survivant ;
#       (c) le parser SURVIT à un changement de FORMAT du flux : membre
#           inconnu, interface inconnue, arité fausse, 1ᵉʳ argument inconnu
#           sont ignorés SILENCIEUSEMENT (aucune ligne au journal île, mode
#           inchangé — fail-closed par construction des deux filtres), et la
#           forme tolérée (contact avec apostrophe/parenthèses/accents — le
#           quoting des args SUIVANTS change, jamais celui du 1ᵉʳ) laisse
#           le ring passer ; un ring réel après la rafale est routé.
#
# BUS : dbus-daemon à CONFIG CUSTOM (pas dbus-run-session) — MESURÉ passe 51 :
# dbus-run-session inclut les .service SYSTÈMES ; le match rule du monitor
# déclenche l'ACTIVATION du VRAI kdeconnectd sur le bus privé et chaque
# activation laisse un kdeconnectd ORPHELIN vivant (373 comptés 2026-11-14,
# environ DBUS_STARTER_ADDRESS=unix:path=/tmp/dbus-*) — la config custom n'a
# qu'un servicedir VIDE : aucune activation possible. Le VRAI kdeconnectd de
# l'utilisateur n'est jamais lancé, tué ni relancé par ce banc.
#
# Pièges outillés (mesurés passe 51) :
#   - le fichier de contrôle du faux daemon est CONSOMMÉ AVANT l'émission
#     (une écriture du banc pendant l'émission serait écrasée par le clear) ;
#   - les journaux du faux daemon sont PURGÉS par session (une attente sur un
#     journal périmé fait écrire le banc AVANT le démarrage du daemon — son
#     reset de démarrage mangeait le ring) ;
#   - le faux daemon « plus tard » démarre DANS la session (sentinelle) :
#     depuis le banc il porterait l'adresse du bus RÉEL et perdrait le nom ;
#   - le stop de session tue l'île AVANT la fin du bus : sinon l'on_exit du
#     monitor (mort du bus) logge des relances de fin de course.
#
# usage : scripts/test_kdeconnect_moniteur.sh
set -u

ROOT=$(cd "$(dirname "$0")/.." && pwd)
[[ -f $ROOT/shell/island.plm ]] || { echo "ECHEC: shell/island.plm introuvable"; exit 1; }
command -v timeout >/dev/null 2>&1 || { echo "ECHEC: timeout (coreutils) absent"; exit 1; }

PASS=0
FAIL=0
SKIP=0
T=$(mktemp -d /tmp/test_kdeconnect_moniteur.XXXXXX)
STEM=sonde_kdc
PLEAMAR=${ISLANSIA_PLEAMAR:-}
if [[ -z $PLEAMAR ]]; then
    for candidat in \
        "$ROOT/../Islansia-amont/pleamar/target/release/pleamar" \
        "$HOME/Téléchargements/Islansia-amont/pleamar/target/release/pleamar" \
        "$HOME/.local/bin/pleamar" \
        /usr/local/bin/pleamar \
        /usr/bin/pleamar
    do
        if [[ -x $candidat ]]; then PLEAMAR=$candidat; break; fi
    done
fi
PEUT_REEL=1
if [[ -z $PLEAMAR || ! -x $PLEAMAR ]]; then
    PEUT_REEL=0
    echo "SKIP global réel : binaire pleamar épinglé introuvable (ISLANSIA_PLEAMAR pour le désigner)."
elif ! command -v kwin_wayland >/dev/null 2>&1; then
    PEUT_REEL=0
    echo "SKIP global réel : kwin_wayland absent (aucune session KWin virtuelle)."
elif ! command -v dbus-daemon >/dev/null 2>&1; then
    PEUT_REEL=0
    echo "SKIP global réel : dbus-daemon absent (aucun bus privé custom)."
fi
PEUT_TIER=1
if ! command -v gcc >/dev/null 2>&1 || ! command -v pkg-config >/dev/null 2>&1 \
    || ! pkg-config --exists gio-2.0 2>/dev/null; then
    PEUT_TIER=0
    echo "SKIP du faux daemon : gcc/pkg-config/gio-2.0 absent."
fi

ok() { echo "PASS $1"; PASS=$(( PASS + 1 )); }
ko() { echo "FAIL $1: $2"; FAIL=$(( FAIL + 1 )); }
skip() { echo "SKIP $1"; SKIP=$(( SKIP + 1 )); }
assert_eq() {
    if [[ $2 == "$3" ]]; then ok "$1"; else ko "$1" "attendu [$3] obtenu [$2]"; fi
}
assert_contient() {
    if [[ $2 == *"$3"* ]]; then ok "$1"; else ko "$1" "« $3 » absent — obtenu [$(echo "$2" | tail -c 300)]"; fi
}
assert_absent() {
    if [[ $2 != *"$3"* ]]; then ok "$1"; else ko "$1" "« $3 » PRÉSENT à tort"; fi
}
attendre() { # attendre <limite_tours> <cmd> — réévaluée à chaque tour (0.2 s)
    local i
    for ((i = 0; i < $1; i++)); do
        eval "$2" && return 0
        sleep 0.2
    done
    return 1
}

# --- Scène sonde : le dépôt est COPIÉ (jamais modifié), scène renommée ---------
mkdir -p "$T"
cp -- "$ROOT/shell/island.plm" "$T/$STEM.plm"
cp -- "$ROOT/shell/island.luau" "$T/$STEM.luau"
cp -- "$ROOT/shell/palette.plm" "$T/palette.plm"
if (( PEUT_REEL )); then
    "$PLEAMAR" --check "$T/$STEM.plm" >/dev/null 2>&1 \
        || { echo "ECHEC: la scène sonde est refusée par pleamar --check"; exit 1; }
fi

# --- Faux kdeconnectd (C/GIO, mécanique passe 30) ------------------------------
if (( PEUT_TIER )); then
    # Purge des faux daemons orphelins d'un run précédent (comm exact = aucun
    # auto-match du shell courant) : un survivant consommerait le fichier de
    # contrôle EN CONCURRENCE — rings perdus (mesuré passe 51).
    while read -r p; do kill "$p" 2>/dev/null; done < <(pgrep -x fake_daemon 2>/dev/null)
    sleep 0.3
    cat > "$T/fake_daemon.c" <<'CEOF'
/* fake_daemon.c — harnais P3-11 (passe 51) : faux kdeconnectd sur bus PRIVÉ.
 * Réutilise la mécanique éprouvée de la passe 30 avec un numéro/nom bidons
 * RÉALISTES pour le test d'étanchéité S5 (ils DOIVENT rester hors journaux).
 * - possède org.kde.kdeconnect (seul émetteur du match rule --dest) ;
 * - exporte /modules/kdeconnect/devices/sonde/telephony, interface
 *   org.kde.kdeconnect.device.telephony, signal callReceived(s,s,s) — forme
 *   exacte de kdeconnect-kde v26.08.1 (telephonyplugin.h:31) ;
 * - lit le fichier de contrôle argv[1] (poll 150 ms) : "ring" → sonnerie,
 *   "miss" → manqué, "quit" → sortie.
 * VIE PRIVÉE : le journal n'imprime QUE l'événement, jamais les arguments. */
#include <gio/gio.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static GDBusConnection *conn = NULL;
static GMainLoop *loop = NULL;
static const gchar *ctl_path = NULL;

static const gchar INTROSPECTION_XML[] =
    "<node>"
    "  <interface name='org.kde.kdeconnect.device.telephony'>"
    "    <signal name='callReceived'>"
    "      <arg type='s' name='event'/>"
    "      <arg type='s' name='number'/>"
    "      <arg type='s' name='contactName'/>"
    "    </signal>"
    "  </interface>"
    "</node>";

static void emit_call(const gchar *event)
{
    GError *error = NULL;
    GVariant *params = g_variant_new("(sss)", event, "0612345678",
                                     "Contact Prive Test");
    gboolean ok = g_dbus_connection_emit_signal(conn, NULL,
        "/modules/kdeconnect/devices/sonde/telephony",
        "org.kde.kdeconnect.device.telephony", "callReceived", params, &error);
    if (!ok) {
        g_printerr("emit error: %s\n", error->message);
        g_error_free(error);
    } else {
        g_print("EMIT callReceived ('%s', <number>, <name>)\n", event);
        fflush(stdout);
    }
}

/* S7 (passe 53) : émission de FORMES DÉVIÉES pour éprouver le parser de
 * l'île (garbage du flux). VIE PRIVÉE inchangée : le journal n'imprime QUE
 * le label technique, jamais les arguments. */
static void emit_raw(const gchar *iface, const gchar *member,
                     GVariant *params, const gchar *label)
{
    GError *error = NULL;
    gboolean ok = g_dbus_connection_emit_signal(conn, NULL,
        "/modules/kdeconnect/devices/sonde/telephony", iface, member,
        params, &error);
    if (!ok) {
        g_printerr("emit error: %s\n", error->message);
        g_error_free(error);
    } else {
        g_print("EMIT %s\n", label);
        fflush(stdout);
    }
}

static void diag_nouveau_proprietaire(void)
{
    /* Diagnostic : lecture AUTORISÉE du conducteur uniquement. */
    GVariant *v = g_dbus_connection_call_sync(conn, "org.freedesktop.DBus",
        "/org/freedesktop/DBus", "org.freedesktop.DBus",
        "GetConnectionUnixProcessID", g_variant_new("(s)", "org.kde.kdeconnect"),
        G_VARIANT_TYPE("(u)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, NULL);
    if (v != NULL) {
        guint32 pid = 0;
        g_variant_get(v, "(u)", &pid);
        g_print("VOLEUR/PROPRIETAIRE pid=%u\n", pid);
        g_variant_unref(v);
    } else {
        g_print("proprietaire : nom LIBRE apres perte\n");
    }
    fflush(stdout);
}

static void on_bus_acquired(GDBusConnection *c, const gchar *name, gpointer data)
{
    (void)data;
    conn = c;
    GError *error = NULL;
    guint id = g_dbus_connection_register_object(c,
        "/modules/kdeconnect/devices/sonde/telephony",
        g_dbus_node_info_new_for_xml(INTROSPECTION_XML, NULL)->interfaces[0],
        NULL, NULL, NULL, &error);
    if (id == 0) {
        g_printerr("register error: %s\n", error->message);
        g_error_free(error);
        g_main_loop_quit(loop);
        return;
    }
    g_print("FAUX DAEMON : nom %s possede + objet telephony exporte (id=%u)\n",
            name, id);
    fflush(stdout);
}

static void on_name_lost(GDBusConnection *c, const gchar *name, gpointer data)
{
    (void)data;
    g_printerr("nom %s perdu (connexion=%s) — abandon\n", name,
               c != NULL ? g_dbus_connection_get_unique_name(c) : "NULL");
    if (c != NULL)
        diag_nouveau_proprietaire();
    if (loop != NULL)
        g_main_loop_quit(loop);
}

static gboolean on_ctl_tick(gpointer data)
{
    (void)data;
    gchar *content = NULL;
    if (!g_file_get_contents(ctl_path, &content, NULL, NULL) || content == NULL || *content == '\0') {
        g_free(content);
        return TRUE;
    }
    gchar **lines = g_strsplit(content, "\n", -1);
    /* CONSOMMER d'abord, émettre ensuite : une écriture du banc pendant
     * l'émission serait sinon écrasée par le clear (mesuré passe 51). */
    g_free(content);
    g_file_set_contents(ctl_path, "", 0, NULL);
    for (gint i = 0; lines[i] != NULL; i++) {
        gchar *line = g_strstrip(lines[i]);
        if (strcmp(line, "ring") == 0)
            emit_call("callReceived");
        else if (strcmp(line, "miss") == 0)
            emit_call("missedCall");
        else if (strcmp(line, "garb1") == 0)
            /* ARITÉ fausse : le membre existe, le flux n'a qu'1 argument. */
            emit_raw("org.kde.kdeconnect.device.telephony", "callReceived",
                     g_variant_new("(s)", "ringing"), "garb1 arite=1");
        else if (strcmp(line, "garb2") == 0)
            /* MEMBRE inconnu sur l'interface telephony (plugin futur). */
            emit_raw("org.kde.kdeconnect.device.telephony", "futureSignal",
                     g_variant_new("(sss)", "x", "0612345678",
                                   "Contact Prive Test"),
                     "garb2 membre=futureSignal");
        else if (strcmp(line, "garb3") == 0)
            /* callReceived sur une INTERFACE inconnue (plugin futur). */
            emit_raw("org.kde.kdeconnect.device.future", "callReceived",
                     g_variant_new("(sss)", "callReceived", "0612345678",
                                   "Contact Prive Test"),
                     "garb3 iface=future");
        else if (strcmp(line, "garb4") == 0)
            /* Arité et membre justes, 1ᵉʳ argument VALEUR inconnue. */
            emit_raw("org.kde.kdeconnect.device.telephony", "callReceived",
                     g_variant_new("(sss)", "ringing", "0612345678",
                                   "Contact Prive Test"),
                     "garb4 event=ringing");
        else if (strcmp(line, "quotes") == 0)
            /* FORME TOLÉRÉE : le contact porte apostrophe/parenthèses/accents
             * — le quoting des arguments SUIVANTS change (g_variant_print),
             * jamais celui du 1ᵉʳ : le ring doit passer. */
            emit_raw("org.kde.kdeconnect.device.telephony", "callReceived",
                     g_variant_new("(sss)", "callReceived", "0612345678",
                                   "L'Ami Prive (mobile) âgé"),
                     "quotes nom_cite");
        else if (strcmp(line, "quit") == 0)
            g_main_loop_quit(loop);
    }
    g_strfreev(lines);
    return TRUE;
}

int main(int argc, char **argv)
{
    ctl_path = (argc > 1) ? argv[1] : "/tmp/fake_kdc_ctl";
    const gchar *addr = g_getenv("DBUS_SESSION_BUS_ADDRESS");
    g_print("MON BUS (env) : %s\n", addr != NULL ? addr : "(absent)");
    fflush(stdout);
    g_file_set_contents(ctl_path, "", 0, NULL);
    loop = g_main_loop_new(NULL, FALSE);
    g_timeout_add(150, on_ctl_tick, NULL);
    g_bus_own_name(G_BUS_TYPE_SESSION, "org.kde.kdeconnect",
                   G_BUS_NAME_OWNER_FLAGS_NONE,
                   on_bus_acquired, NULL, on_name_lost, NULL, NULL);
    g_main_loop_run(loop);
    return 0;
}
CEOF
    # shellcheck disable=SC2046  # découpage voulu (justification hors directive)
    gcc -O2 -o "$T/fake_daemon" "$T/fake_daemon.c" $(pkg-config --cflags --libs gio-2.0) \
        || { echo "ECHEC: compilation du faux daemon"; exit 1; }
fi

# --- Hygiène kdeconnectd : le banc ne doit JAMAIS en créer ----------------------
orphelins_kdc() {
    pgrep -x kdeconnectd 2>/dev/null | while read -r p; do
        tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null \
            | grep -qF "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus" || echo "$p"
    done | grep -c . || true
}
# S6 (passe 53) : la garantie du bus CUSTOM sans servicedir se mesure en
# ABSOLU sur les bus DU BANC — zéro kdeconnectd ne doit JAMAIS les porter.
# Le delta global (orphelins_kdc) n'est plus une assertion : mesuré passe 53,
# il est BRUITÉ par les bancs CONCURRENTS (les autres harnais sous
# dbus-run-session créent des orphelins /tmp/dbus-* en parallèle — 3 apparus
# PENDANT ce banc, adresses /tmp/dbus-*, aucune sur un bus du banc).
orphelins_sur_banc() {
    pgrep -x kdeconnectd 2>/dev/null | while read -r p; do
        tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null \
            | grep -qF "DBUS_SESSION_BUS_ADDRESS=unix:path=$1/rt-" && echo "$p"
    done | grep -c . || true
}
enfants_gdbus() { pgrep -P "$1" -x gdbus 2>/dev/null | sort | tr '\n' ' '; }
lire_fait() { XDG_RUNTIME_DIR="$T/rt-$1" "$PLEAMAR" --say "$STEM" "get $2" 2>&1 | tail -1; }

KDC_BASE=$(orphelins_kdc)
echo "S0 hygiène de départ : $KDC_BASE kdeconnectd orphelin(s) de banc préexistant(s)"
# (Les AUTRES harnais du gate tournent sous dbus-run-session, qui inclut les
# .service systèmes : chaque sonde d'île y active le VRAI kdeconnectd et laisse
# un orphelin — mesuré passe 51 : +21 orphelins sur une série de harnais. Ce
# banc, lui, n'en crée AUCUN : l'assertion S6 est en DELTA (fin − début).)

# --- Génération d'une session (bus custom + kwin virtuel + île sonde) ----------
genere_session() { # $1 = phase, $2 = mode fake : 1=avant, 2=sur sentinelle, 0=jamais
    rm -rf "$T/rt-$1"
    mkdir -p "$T/rt-$1" "$T/data-$1" "$T/home-$1" "$T/service-vide-$1"
    chmod 700 "$T/rt-$1"
    rm -f "$T/startfake-$1" "$T/stop-$1" "$T/$1-fake.log" "$T/ctl-$1" \
        "$T/busaddr-$1.txt" "$T/$1-dbus.out" "$T/$1-dbus.err" "$T/$1-dbus-run.err" \
        "$T/sess-$1.pid" "$T/dbuspid-$1.pid"
    cat > "$T/busconf-$1.xml" <<XEOF
<busconfig>
  <type>session</type>
  <listen>unix:path=$T/rt-$1/bus</listen>
  <servicedir>$T/service-vide-$1</servicedir>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
    <allow user="*"/>
  </policy>
</busconfig>
XEOF
    cat > "$T/run-$1.sh" <<REOF
#!/usr/bin/env bash
set -u
T=$T; PLEAMAR=$PLEAMAR; STEM=$STEM; PHASE=$1; FAKE_MODE=$2
DBUS_SESSION_BUS_ADDRESS=\$(cat "\$T/busaddr-\$PHASE.txt")
export DBUS_SESSION_BUS_ADDRESS
RT=\$T/rt-\$PHASE; CTL=\$T/ctl-\$PHASE
rm -f "\$RT/pleamar/\$STEM.sock"
kwin_wayland --virtual --socket p311-\$PHASE --width 800 --height 480 \\
    --no-lockscreen --no-global-shortcuts --no-kactivities >/dev/null 2>&1 &
KWIN=\$!
for i in \$(seq 1 60); do [[ -S \$RT/p311-\$PHASE ]] && break; sleep 0.1; done
[[ -S \$RT/p311-\$PHASE ]] || { echo "ECHEC kwin socket" >&2; exit 97; }
FAKE_PID=""
if [[ \$FAKE_MODE == 1 ]]; then
    \$T/fake_daemon "\$CTL" > "\$T/\$PHASE-fake.log" 2>&1 &
    FAKE_PID=\$!
    for i in \$(seq 1 40); do grep -q "FAUX DAEMON" "\$T/\$PHASE-fake.log" 2>/dev/null && break; sleep 0.1; done
fi
XDG_DATA_HOME=\$T/data-\$PHASE WAYLAND_DISPLAY=p311-\$PHASE XDG_RUNTIME_DIR=\$RT \\
    \$PLEAMAR --scene "\$T/\$STEM.plm" --no-hud > "\$T/\$PHASE-pleamar.log" 2>&1 &
PLEAMAR_PID=\$!
for i in \$(seq 1 100); do
    grep -q "running in" "\$T/\$PHASE-pleamar.log" 2>/dev/null && break; sleep 0.1
done
sleep 0.5
echo "READY \$PLEAMAR_PID"
if [[ \$FAKE_MODE == 2 ]]; then
    # Daemon ABSENT au boot ; il apparaît PLUS TARD sur sentinelle du banc —
    # DANS cette session (env bus privé) : jamais depuis le banc, qui porte
    # l'adresse du bus RÉEL (le faux daemon y perdrait le nom au vrai
    # kdeconnectd — mesuré passe 51).
    while [[ ! -f \$T/startfake-\$PHASE ]]; do sleep 0.2; done
    \$T/fake_daemon "\$CTL" > "\$T/\$PHASE-fake.log" 2>&1 &
    FAKE_PID=\$!
    for i in \$(seq 1 40); do grep -q "FAUX DAEMON" "\$T/\$PHASE-fake.log" 2>/dev/null && break; sleep 0.1; done
fi
# La session reste vivante tant que la sentinelle n'existe pas : le banc pilote.
while [[ ! -f \$T/stop-\$PHASE ]]; do sleep 0.2; done
# Arrêt PROPRE : l'île d'abord (PDEATHSIG + drain amont tuent le monitor), puis
# le faux daemon et kwin — les journaux sont FINAUX à la sortie de ce script
# (sans cela, l'on_exit du monitor à la mort du bus logge des relances de fin
# de course).
kill "\$PLEAMAR_PID" 2>/dev/null
[[ -n \$FAKE_PID ]] && kill "\$FAKE_PID" 2>/dev/null
kill \$KWIN 2>/dev/null
wait 2>/dev/null
exit 0
REOF
    chmod +x "$T/run-$1.sh"
}

session_bg() { # $1 = phase — renvoie le pid île (vide sinon)
    local PHASE=$1 DBUS_PID
    env XDG_RUNTIME_DIR="$T/rt-$PHASE" XDG_DATA_HOME="$T/data-$PHASE" \
        XDG_CONFIG_HOME="$T/home-$PHASE/.config" XDG_STATE_HOME="$T/home-$PHASE/.state" \
        XDG_CACHE_HOME="$T/home-$PHASE/.cache" HOME="$T/home-$PHASE" TMPDIR="$T" \
        LANG=C.UTF-8 timeout 180 dbus-daemon --nopidfile \
        --print-address --config-file="$T/busconf-$PHASE.xml" \
        > "$T/busaddr-$PHASE.txt" 2> "$T/$PHASE-dbus.err" &
    DBUS_PID=$!
    printf '%s\n' "$DBUS_PID" > "$T/dbuspid-$PHASE.pid"
    attendre 50 "[[ -s '$T/busaddr-$PHASE.txt' ]]" || { echo ""; return 1; }
    env XDG_RUNTIME_DIR="$T/rt-$PHASE" XDG_DATA_HOME="$T/data-$PHASE" \
        XDG_CONFIG_HOME="$T/home-$PHASE/.config" XDG_STATE_HOME="$T/home-$PHASE/.state" \
        XDG_CACHE_HOME="$T/home-$PHASE/.cache" HOME="$T/home-$PHASE" TMPDIR="$T" \
        LANG=C.UTF-8 timeout 180 bash "$T/run-$PHASE.sh" \
        > "$T/$PHASE-dbus.out" 2> "$T/$PHASE-dbus-run.err" &
    printf '%s\n' "$!" > "$T/sess-$PHASE.pid"   # $( ) = sous-shell : pid par fichier
    attendre 150 "grep -q READY '$T/$PHASE-dbus.out'" || { echo ""; return 1; }
    grep -oP '(?<=READY )\d+' "$T/$PHASE-dbus.out" | head -1
}
finir_session() { # $1 = phase — sentinelle, attente session, arrêt du bus custom
    local wrapper dbuspid
    wrapper=$(cat "$T/sess-$1.pid" 2>/dev/null || true)
    dbuspid=$(cat "$T/dbuspid-$1.pid" 2>/dev/null || true)
    touch "$T/stop-$1"
    [[ -n $wrapper ]] && wait "$wrapper" 2>/dev/null
    [[ -n $dbuspid ]] && { kill "$dbuspid" 2>/dev/null; wait "$dbuspid" 2>/dev/null; }
    return 0
}

# --- Sessions S1+S2 / S3 / S4 ---------------------------------------------------
if (( PEUT_REEL && PEUT_TIER )); then
    echo "== Session A : daemon présent avant l'île (S1 + S2) =="
    genere_session A 1
    A_PID=$(session_bg A 1)
    if [[ -n $A_PID ]]; then
        ok "A boot île sonde (pid $A_PID)"
    else
        ko "A boot île sonde" "$(tail -c 200 "$T/A-dbus-run.err" 2>/dev/null)"
        A_PID=""
    fi
    if [[ -n $A_PID ]]; then
        sleep 1
        A_MON1=$(enfants_gdbus "$A_PID")
        assert_eq "S1a un seul monitor gdbus enfant au boot" "$(echo "$A_MON1" | wc -w)" "1"
        sleep 1.5
        echo ring > "$T/ctl-A"
        sleep 2
        assert_eq "S1b ring traité : mode=3" "$(lire_fait A mode)" "3"
        assert_eq "S1c call_active=true" "$(lire_fait A call_active)" "true"
        echo miss > "$T/ctl-A"
        sleep 2
        assert_eq "S1d miss traité : retour mode=0" "$(lire_fait A mode)" "0"
        assert_eq "S1e call_active=false" "$(lire_fait A call_active)" "false"

        # S2 : monitor tué → relance bornée → nouveau ring traité
        A_MON_OLD=$(echo "$A_MON1" | awk '{print $1}')
        kill -9 "$A_MON_OLD" 2>/dev/null
        sleep 1.5
        A_MON2=$(enfants_gdbus "$A_PID")
        assert_eq "S2a un monitor enfant après relance" "$(echo "$A_MON2" | wc -w)" "1"
        if [[ $A_MON2 != *"$A_MON_OLD"* ]]; then
            ok "S2b nouveau pid (ancien $A_MON_OLD tué)"
        else
            ko "S2b nouveau pid" "monitor ancien toujours listé [$A_MON2]"
        fi
        assert_contient "S2c log de relance (essai 2/3)" "$(cat "$T/A-pleamar.log")" \
            "island: moniteur kdeconnect relancé (essai 2/3)"
        sleep 1
        echo ring > "$T/ctl-A"
        sleep 2
        assert_eq "S2d ring APRÈS relance : mode=3" "$(lire_fait A mode)" "3"
        echo miss > "$T/ctl-A"
        sleep 2
        assert_eq "S2e miss APRÈS relance : retour 0" "$(lire_fait A mode)" "0"
    fi
    finir_session A
else
    skip "Session A (S1+S2) — session réelle ou faux daemon indisponible"
fi

if (( PEUT_REEL && PEUT_TIER )); then
    echo "== Session B : daemon absent au boot (S3) =="
    genere_session B 2
    B_PID=$(session_bg B 2)
    if [[ -n $B_PID ]]; then
        ok "B boot île sonde sans daemon (pid $B_PID)"
    else
        ko "B boot île sonde" "$(tail -c 200 "$T/B-dbus-run.err" 2>/dev/null)"
        B_PID=""
    fi
    if [[ -n $B_PID ]]; then
        sleep 2
        B_MON=$(enfants_gdbus "$B_PID")
        assert_eq "S3a monitor VIVANT au boot sans daemon (1 enfant)" "$(echo "$B_MON" | wc -w)" "1"
        assert_absent "S3b aucun décroché loggé (monitor survit à l'absence)" \
            "$(cat "$T/B-pleamar.log")" "moniteur kdeconnect indisponible"
        # Le daemon apparaît PLUS TARD (le cas « démarre après l'île »).
        touch "$T/startfake-B"
        attendre 40 "grep -q 'FAUX DAEMON' '$T/B-fake.log' 2>/dev/null" || true
        assert_contient "S3c le faux daemon possède le nom (sans le perdre)" \
            "$(cat "$T/B-fake.log")" "FAUX DAEMON : nom org.kde.kdeconnect possede"
        assert_absent "S3c' le faux daemon n'a JAMAIS perdu le nom" \
            "$(cat "$T/B-fake.log")" "perdu"
        echo ring > "$T/ctl-B"
        sleep 2
        assert_eq "S3d ring APRÈS apparition du daemon : mode=3" "$(lire_fait B mode)" "3"
        echo miss > "$T/ctl-B"
        sleep 2
        assert_eq "S3e miss : retour 0" "$(lire_fait B mode)" "0"
        # Mort du daemon : sortie PROPRE via le fichier de contrôle.
        echo quit > "$T/ctl-B"
        attendre 20 "! pgrep -x fake_daemon >/dev/null" || true
        sleep 1
        assert_eq "S3f monitor SURVIT à la mort du daemon (toujours 1 enfant)" \
            "$(enfants_gdbus "$B_PID" | wc -w)" "1"
    fi
    finir_session B
else
    skip "Session B (S3) — session réelle ou faux daemon indisponible"
fi

if (( PEUT_REEL && PEUT_TIER )); then
    echo "== Session C : 3 morts consécutives (S4) =="
    genere_session C 1
    C_PID=$(session_bg C 1)
    if [[ -n $C_PID ]]; then
        ok "C boot île sonde (pid $C_PID)"
    else
        ko "C boot île sonde" "$(tail -c 200 "$T/C-dbus-run.err" 2>/dev/null)"
        C_PID=""
    fi
    if [[ -n $C_PID ]]; then
        sleep 2
        M1=$(enfants_gdbus "$C_PID" | awk '{print $1}')
        kill -9 "$M1" 2>/dev/null
        sleep 2
        M2=$(enfants_gdbus "$C_PID" | awk '{print $1}')
        assert_contient "S4a relance 1 loggée (essai 2/3)" "$(cat "$T/C-pleamar.log")" "essai 2/3"
        kill -9 "$M2" 2>/dev/null
        sleep 2
        M3=$(enfants_gdbus "$C_PID" | awk '{print $1}')
        assert_contient "S4b relance 2 loggée (essai 3/3)" "$(cat "$T/C-pleamar.log")" "essai 3/3"
        kill -9 "$M3" 2>/dev/null
        sleep 2
        assert_contient "S4c décroché permanent loggé (verbatim mandat)" \
            "$(cat "$T/C-pleamar.log")" "island: moniteur kdeconnect indisponible"
        NB_DEC=$(grep -c "moniteur kdeconnect indisponible" "$T/C-pleamar.log" 2>/dev/null || true)
        assert_eq "S4d décroché loggé UNE seule fois" "$NB_DEC" "1"
        assert_eq "S4e plus AUCUN enfant gdbus (décroché)" "$(enfants_gdbus "$C_PID" | wc -w)" "0"
        sleep 3
        assert_eq "S4f toujours 0 enfant 3 s plus tard (pas de boucle infinie)" \
            "$(enfants_gdbus "$C_PID" | wc -w)" "0"
        echo ring > "$T/ctl-C"
        sleep 2
        assert_eq "S4g après décroché : un ring n'atteint plus la logique (mode=0)" \
            "$(lire_fait C mode)" "0"
    fi
    finir_session C
else
    skip "Session C (S4) — session réelle ou faux daemon indisponible"
fi

if (( PEUT_REEL && PEUT_TIER )); then
    echo "== Session D : spawn dévié + format du flux (S7, passe 53) =="
    # Sonde DÉDIÉE : le bloc S7 n'existe QUE dans cette copie /tmp (le dépôt
    # n'est jamais modifié ; l'île réelle ne spawn que le monitor conforme).
    cat >> "$T/$STEM.luau" <<'PROBEOF'

-- ============================================================
-- S7 (passe 53, P3-20) — SONDE DÉDIÉE (copie /tmp du banc uniquement) :
-- comment la permission run:"gdbus monitor" refuse un spawn dévié, et que
-- vaut un monitor DANS le préfixe mais sans --dest. Pré-mesure passe 53
-- (pleamar --demo, sans bus) :
--   - gdbus CALL (hors préfixe) → pcall échoue, message verbatim amont
--     (logic_luau.rs:300) — jamais d'enfant, jamais d'erreur brute ;
--   - monitor SANS --dest (DANS le préfixe) → spawn accepté, gdbus meurt à
--     l'amorçage (exit=1, on_exit amont) — aucun flux, aucune relance.
-- Le bloc est ADDITIF : la logique réelle ci-dessus reste inchangée.
-- ============================================================
local ok_refus, err_refus = pcall(spawn, "gdbus",
    { "call", "--session", "--dest", "org.freedesktop.DBus",
      "--object-path", "/org/freedesktop/DBus",
      "--method", "org.freedesktop.DBus.Peer.Ping" },
    function() end, function() end)
local msg_refus = tostring(err_refus)
-- Le préfixe mlua « runtime error: » est retiré : le refus est ICI capturé et
-- mesuré — l'assertion d'hygiène S5 (aucun « runtime error » au journal) doit
-- rester un détecteur des erreurs NON capturées, pas sonner sur la sonde.
msg_refus = (string.gsub(msg_refus, "^runtime error: ", ""))
log("sonde: refus gdbus-call ok=" .. tostring(ok_refus) .. " : " .. msg_refus)
local ok_msd, _ = pcall(spawn, "gdbus", { "monitor" }, function() end,
    function(_out, code)
        log("sonde: monitor-sans-dest exit=" .. tostring(code))
    end)
log("sonde: monitor-sans-dest spawn accepte=" .. tostring(ok_msd))
PROBEOF
    genere_session D 1
    D_PID=$(session_bg D 1)
    if [[ -n $D_PID ]]; then
        ok "D boot île sonde S7 (pid $D_PID)"
    else
        ko "D boot île sonde" "$(tail -c 200 "$T/D-dbus-run.err" 2>/dev/null)"
    fi
    if [[ -n $D_PID ]]; then
        sleep 2
        # S7a : la logique réelle tourne — le spawn conforme est le SEUL enfant.
        assert_eq "S7a un seul monitor gdbus enfant (le spawn conforme)" \
            "$(enfants_gdbus "$D_PID" | wc -w)" "1"
        # S7b : gdbus CALL via run:"gdbus monitor" → REFUS amont, message verbatim.
        assert_contient "S7b spawn dévié gdbus call REFUSÉ (pcall, pas d'enfant)" \
            "$(cat "$T/D-pleamar.log")" "sonde: refus gdbus-call ok=false"
        assert_contient "S7b' message amont verbatim (« allowed only as »)" \
            "$(cat "$T/D-pleamar.log")" "is allowed only as"
        assert_contient "S7b'' la forme déclarée nommée dans le refus" \
            "$(cat "$T/D-pleamar.log")" "gdbus monitor"
        # S7c : monitor SANS --dest : permission PASSÉE (préfixe), mort à l'amorçage.
        assert_contient "S7c monitor sans --dest : spawn ACCEPTÉ par la permission" \
            "$(cat "$T/D-pleamar.log")" "sonde: monitor-sans-dest spawn accepte=true"
        assert_contient "S7c' monitor sans --dest : mort à l'amorçage (on_exit)" \
            "$(cat "$T/D-pleamar.log")" "sonde: monitor-sans-dest exit=1"
        assert_absent "S7c'' aucun monitor sans --dest vivant (exit=0 impossible)" \
            "$(cat "$T/D-pleamar.log")" "monitor-sans-dest exit=0"
        assert_eq "S7d toujours UN seul enfant (aucun spawn dévié ne survit)" \
            "$(enfants_gdbus "$D_PID" | wc -w)" "1"
        # S7e : garbage du flux (membre inconnu, interface inconnue, arité
        # fausse, 1ᵉʳ arg inconnu) → ignoré SILENCIEUSEMENT, mode inchangé.
        AVANT_LOG=$(wc -c < "$T/D-pleamar.log")
        echo garb1 > "$T/ctl-D"; sleep 1.2
        echo garb2 >> "$T/ctl-D"; sleep 1.2
        echo garb3 >> "$T/ctl-D"; sleep 1.2
        echo garb4 >> "$T/ctl-D"; sleep 1.5
        APRES_LOG=$(wc -c < "$T/D-pleamar.log")
        assert_eq "S7e garbage ignoré SILENCIEUSEMENT (journal île : 0 octet ajouté)" \
            "$(( APRES_LOG - AVANT_LOG ))" "0"
        assert_eq "S7e' aucun garbage n'a fait sonner (mode inchangé)" \
            "$(lire_fait D mode)" "0"
        # S7f : forme tolérée — contact avec apostrophe : le ring passe.
        echo quotes >> "$T/ctl-D"; sleep 2
        assert_eq "S7f forme tolérée (contact avec apostrophe) : ring routé" \
            "$(lire_fait D mode)" "3"
        echo miss >> "$T/ctl-D"; sleep 2
        assert_eq "S7f' miss sur forme tolérée : retour 0" "$(lire_fait D mode)" "0"
        # S7g : le parser SURVIT à la rafale — un ring réel est routé.
        echo ring >> "$T/ctl-D"; sleep 2
        assert_eq "S7g parser SURVIT au garbage : ring réel routé (mode=3)" \
            "$(lire_fait D mode)" "3"
        echo miss >> "$T/ctl-D"; sleep 2
        assert_eq "S7g' retour 0" "$(lire_fait D mode)" "0"
    fi
    finir_session D
else
    skip "Session D (S7) — session réelle ou faux daemon indisponible"
fi

# --- S5 : étanchéité + hygiène runtime -------------------------------------------
if (( PEUT_REEL && PEUT_TIER )); then
    echo "== S5 étanchéité =="
    # Surface de l'île = journaux pleamar + faux daemon ; les stderr des bus
    # sont du bruit de banc (portails activés par le bus privé — pids GTK).
    JOURNAUX_ILE=$(cat "$T"/[ABCDE]-pleamar.log "$T"/[ABCDE]-fake.log 2>/dev/null)
    TOUS_JOURNAUX=$(cat "$T"/[ABCDE]-pleamar.log "$T"/[ABCDE]-fake.log "$T"/[ABCDE]-dbus.err 2>/dev/null)
    assert_absent "S5a numéro bidon absent de tous les journaux" "$TOUS_JOURNAUX" "0612345678"
    assert_absent "S5b nom de contact bidon absent de tous les journaux" "$TOUS_JOURNAUX" "Contact Prive Test"
    assert_absent "S5b' contact de la forme tolérée S7 (apostrophe) absent des journaux" \
        "$TOUS_JOURNAUX" "L'Ami Prive"
    assert_absent "S5c aucun fragment du numéro (0612345) dans la surface de l'île" "$JOURNAUX_ILE" "0612345"
    for phase in A B C D; do
        if [[ -s $T/$phase-pleamar.log ]]; then
            assert_absent "S5 runtime $phase : aucune erreur brute" \
                "$(cat "$T/$phase-pleamar.log")" "runtime error"
            assert_absent "S5 logique $phase : aucun « attempt to index »" \
                "$(cat "$T/$phase-pleamar.log")" "attempt to index"
        fi
    done
fi
KDC_FIN=$(orphelins_kdc)
echo "info : orphelins kdeconnectd globaux fin=$KDC_FIN (début=$KDC_BASE) — delta NON assertion (bancs concurrents, cf. orphelins_sur_banc)"
# NB : orphelins_sur_banc renvoie DÉJÀ un compte — ne PAS l'envelopper dans
# wc -l (qui compterait 1 ligne pour « 0 » — faux positif mesuré passe 53).
assert_eq "S6 hygiène : ZÉRO kdeconnectd sur les bus du banc (custom sans servicedir → aucune activation possible)" \
    "$(orphelins_sur_banc "$T")" "0"

# --- Bilan -----------------------------------------------------------------------
echo "----"
if (( FAIL == 0 )); then
    echo "test_kdeconnect_moniteur : TOUT PASSE ($PASS assertions, $SKIP skips honnêtes)"
    exit 0
else
    echo "test_kdeconnect_moniteur : $FAIL échec(s) / $PASS pass / $SKIP skips"
    exit 1
fi
