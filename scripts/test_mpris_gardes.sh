#!/usr/bin/env bash
# test_mpris_gardes.sh — harnais des gardes MPRIS de la progression (Phase 2
# P2-6, passe 38), exécuté À TRAVERS pleamar.
#
# CHEMIN RÉEL de la position : lecteur MPRIS (D-Bus) → service media natif de
# pleamar (amont épinglé — facts media.* re-lus à chaque rapport,
# src/platform/mpris.rs:186 ; entre les rapports Position est figée) →
# island.luau (ancre + EXTRAPOLATION, publiée dans fact.media_progress 4×/s)
# → barre island.plm. L'extrapolation vit côté scène (contrat amont explicite
# mpris.rs:10-12 « the scene carries it on with its own clock ») — c'est ce
# que P2-6 durcit.
#
# MÉCANISME : le lecteur est remplacé par un FAUX daemon MPRIS (C/GIO,
# propriétaire de org.mpris.MediaPlayer2.sonde sur un bus PRIVÉ — même
# mécanisme que le faux daemon KDE Connect de la passe 30) : la chaîne
# réelle pleamar→facts→handlers Luau est exercée bout-en-bout, sans aucun
# vrai lecteur. Un pont de test (strictement dans la copie sonde) pilote en
# outre les handlers directement et déforme l'horloge via le local
# ré-assignable `now` pour le scénario de veille — en production ce bloc
# n'existe pas et now() vaut os.clock().
#
# SCÉNARIOS (feuille de route P2-6) :
#   B0  chaîne réelle : le faux daemon est vu (playing=false, length=0)
#   G1  piste + extrapolation ; positions aberrantes refusées (999 999 s,
#       210 s > durée+marge) — l'ancre est conservée
#   G3  changement de LONGUEUR seul (200→201) : PAS de réinitialisation
#   G2  PAUSE : la barre fige sur l'EXTRAPOLÉ (> vérité fact 45/201), puis
#       immobilité exacte
#   G5  reprise ré-aligne : pos fraîche 75 s re-ancrée, lecture repart
#   G4  NOUVELLE piste (titre) : la barre REPART (pos 100 adversarial)
#   G6  reprise après veille (saut d'horloge +3600 via le pont) : ré-
#       invalidation — re-ancrage sur la vérité fraîche simulée (90 s),
#       JAMAIS de saut à 100 %
# PASSE 43 (Phase 3 P3-2) — préconditions du seek (équivalent Lua des
# gardes #146 de media.rs::validate_seek, toujours non câblé) :
#   W1  seek normal accepté (chemin réel --say emit → validation →
#       re-ancrage → SetPosition RÉELLE acceptée par le faux lecteur)
#   W2  non seekable → refusé (flip CanSeek du daemon, chemin réel :
#       barre immobile + log doux « seek refusé (non seekable) »)
#   W3  piste changée → refusé (pont : rupture d'identité vue par le
#       poll-diff, override ATOMIQUE de seen_title dans le même poll —
#       la course titre <250 ms n'est pas pilotable de l'extérieur)
#   W4  seek aberrant (NaN) → refusé (bornes, barre immobile)
# usage : scripts/test_mpris_gardes.sh
# env   : ISLANSIA_PLEAMAR (binaire), ISLANSIA_TEST_SCREEN (sortie de rendu),
#         ISLANSIA_SHELL_DIR (source des copies — dépôt par défaut)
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
SHELL_DIR=${ISLANSIA_SHELL_DIR:-$ROOT/shell}
[[ -f $SHELL_DIR/island.luau && -f $SHELL_DIR/island.plm ]] || {
    echo "ECHEC: shell/ introuvable dans $SHELL_DIR"; exit 1; }

export WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-wayland-0}
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
SCREEN=${ISLANSIA_TEST_SCREEN:-HDMI-A-2}

T=$(mktemp -d /tmp/test_mpris_gardes.XXXXXX)
SONDE_PID=""
# Même motif que test_moteur_titre.sh / test_cava_tmpfs.sh : trap inline.
trap '[[ -n ${SONDE_PID:-} ]] && { kill "$SONDE_PID" 2>/dev/null; pkill -P "$SONDE_PID" 2>/dev/null; }; exec 3>&- 2>/dev/null; rm -f -- "$T/controle"; rm -rf -- "$T"; rm -f -- "${XDG_RUNTIME_DIR}/pleamar/sonde_mpris38.sock"' EXIT

# ---- 1. Faux daemon MPRIS (C/GIO) ----
cat > "$T/fake_mpris.c" <<'CEOF'
/* Faux lecteur MPRIS du harnais P2-6 : possède org.mpris.MediaPlayer2.sonde,
 * expose /org/mpris/MediaPlayer2 (PlaybackStatus, Metadata, Position, Rate,
 * CanSeek, Can*) et les signaux PropertiesChanged/Seeked. Contrôle stdin :
 *   status Playing|Paused ; pos N ; meta LEN TITRE… ; quit */
#include <gio/gio.h>
#include <glib-unix.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static GDBusConnection *conn = NULL;
static GMainLoop *loop = NULL;
static const char *STATUS = "Paused";
static gint64 position_us = 0;
static gint64 length_us = 0;
static const char *TITLE = "";
static const char *ARTIST = "Sonde";
static gboolean can_seek_flag = TRUE;   /* passe 43 : CanSeek piloté (cseek 0|1) */
static const char *PLAYER_IFACE = "org.mpris.MediaPlayer2.Player";
static const char *OBJ_PATH = "/org/mpris/MediaPlayer2";
static GVariant *meta_variant(void) {
    GVariantBuilder b;
    g_variant_builder_init(&b, G_VARIANT_TYPE("a{sv}"));
    g_variant_builder_add(&b, "{sv}", "mpris:trackid", g_variant_new_object_path("/org/mpris/MediaPlayer2/TrackList/sonde"));
    g_variant_builder_add(&b, "{sv}", "mpris:length", g_variant_new_int64(length_us));
    g_variant_builder_add(&b, "{sv}", "xesam:title", g_variant_new_string(TITLE));
    g_variant_builder_add(&b, "{sv}", "xesam:artist", g_variant_new_string(ARTIST));
    return g_variant_builder_end(&b);
}
static GVariant *player_prop(const char *name) {
    if (!strcmp(name, "PlaybackStatus")) return g_variant_new_string(STATUS);
    if (!strcmp(name, "LoopStatus")) return g_variant_new_string("None");
    if (!strcmp(name, "Rate")) return g_variant_new_double(1.0);
    if (!strcmp(name, "Shuffle")) return g_variant_new_boolean(FALSE);
    if (!strcmp(name, "Metadata")) return meta_variant();
    if (!strcmp(name, "Volume")) return g_variant_new_double(1.0);
    if (!strcmp(name, "Position")) return g_variant_new_int64(position_us);
    if (!strcmp(name, "MinimumRate")) return g_variant_new_double(1.0);
    if (!strcmp(name, "MaximumRate")) return g_variant_new_double(1.0);
    if (!strcmp(name, "CanSeek")) return g_variant_new_boolean(can_seek_flag);
    if (!strcmp(name, "CanGoNext") || !strcmp(name, "CanGoPrevious") || !strcmp(name, "CanPlay") || !strcmp(name, "CanPause") || !strcmp(name, "CanControl"))
        return g_variant_new_boolean(TRUE);
    return NULL;
}
static GVariant *root_prop(const char *name) {
    if (!strcmp(name, "Identity")) return g_variant_new_string("Sonde MPRIS P2-6");
    if (!strcmp(name, "CanQuit") || !strcmp(name, "CanRaise") || !strcmp(name, "CanSetFullscreen") || !strcmp(name, "HasTrackList"))
        return g_variant_new_boolean(FALSE);
    if (!strcmp(name, "SupportedUriSchemes") || !strcmp(name, "SupportedMimeTypes")) {
        GVariantBuilder b;
        g_variant_builder_init(&b, G_VARIANT_TYPE("as"));
        return g_variant_builder_end(&b);
    }
    return NULL;
}
static void emit_properties_changed(const char *iface, const char **names, gsize n) {
    GVariantBuilder changed, inval;
    g_variant_builder_init(&changed, G_VARIANT_TYPE("a{sv}"));
    g_variant_builder_init(&inval, G_VARIANT_TYPE("as"));
    for (gsize i = 0; i < n; i++) {
        GVariant *v = player_prop(names[i]);
        if (v) g_variant_builder_add(&changed, "{sv}", names[i], v);
    }
    g_dbus_connection_emit_signal(conn, NULL, OBJ_PATH, "org.freedesktop.DBus.Properties", "PropertiesChanged", g_variant_new("(sa{sv}as)", iface, &changed, &inval), NULL);
}
static void emit_seeked(void) {
    g_dbus_connection_emit_signal(conn, NULL, OBJ_PATH, PLAYER_IFACE, "Seeked", g_variant_new("(x)", position_us), NULL);
}
/* Passe 43 : SetPosition/Seek ACCEPTÉS par le faux lecteur (position
 * interne mise à jour + signal Seeked) — le seek accepté est prouvé
 * BOUT-EN-BOUT (l'ancien vtable sans method_call rejetait toute méthode,
 * le safe_call ne pouvait qu'échouer). */
static void on_player_method(G_GNUC_UNUSED GDBusConnection *c, G_GNUC_UNUSED const gchar *sender, G_GNUC_UNUSED const gchar *path, G_GNUC_UNUSED const gchar *iface, const gchar *method, GVariant *params, GDBusMethodInvocation *inv, G_GNUC_UNUSED gpointer ud) {
    if (!strcmp(method, "SetPosition")) {
        GVariant *x = g_variant_get_child_value(params, 1);
        position_us = g_variant_get_int64(x);
        g_variant_unref(x);
        emit_seeked();
        g_dbus_method_invocation_return_value(inv, NULL);
        return;
    }
    if (!strcmp(method, "Seek")) {
        GVariant *x = g_variant_get_child_value(params, 0);
        position_us += g_variant_get_int64(x);
        g_variant_unref(x);
        emit_seeked();
        g_dbus_method_invocation_return_value(inv, NULL);
        return;
    }
    g_dbus_method_invocation_return_dbus_error(inv, "org.freedesktop.DBus.Error.NotSupported", "methode non simulee");
}
static GVariant *on_get_property(G_GNUC_UNUSED GDBusConnection *c, G_GNUC_UNUSED const gchar *sender, G_GNUC_UNUSED const gchar *path, const gchar *iface, const gchar *prop, GError **error, G_GNUC_UNUSED gpointer ud) {
    GVariant *v = !strcmp(iface, PLAYER_IFACE) ? player_prop(prop) : root_prop(prop);
    if (!v)
        g_set_error(error, G_IO_ERROR, G_IO_ERROR_NOT_SUPPORTED, "pas de propriete %s", prop);
    return v;
}
static const GDBusInterfaceVTable player_vtable = {on_player_method, on_get_property, NULL};
static const char *NODE_XML =
    "<node>"
    "  <interface name='org.mpris.MediaPlayer2'>"
    "    <property name='Identity' type='s' access='read'/>"
    "    <property name='CanQuit' type='b' access='read'/>"
    "    <property name='CanRaise' type='b' access='read'/>"
    "    <property name='CanSetFullscreen' type='b' access='read'/>"
    "    <property name='HasTrackList' type='b' access='read'/>"
    "    <property name='SupportedUriSchemes' type='as' access='read'/>"
    "    <property name='SupportedMimeTypes' type='as' access='read'/>"
    "  </interface>"
    "  <interface name='org.mpris.MediaPlayer2.Player'>"
    "    <property name='PlaybackStatus' type='s' access='read'/>"
    "    <property name='LoopStatus' type='s' access='read'/>"
    "    <property name='Rate' type='d' access='read'/>"
    "    <property name='Shuffle' type='b' access='read'/>"
    "    <property name='Metadata' type='a{sv}' access='read'/>"
    "    <property name='Volume' type='d' access='read'/>"
    "    <property name='Position' type='x' access='read'/>"
    "    <property name='MinimumRate' type='d' access='read'/>"
    "    <property name='MaximumRate' type='d' access='read'/>"
    "    <property name='CanGoNext' type='b' access='read'/>"
    "    <property name='CanGoPrevious' type='b' access='read'/>"
    "    <property name='CanPlay' type='b' access='read'/>"
    "    <property name='CanPause' type='b' access='read'/>"
    "    <property name='CanSeek' type='b' access='read'/>"
    "    <property name='CanControl' type='b' access='read'/>"
    "    <method name='SetPosition'><arg name='TrackId' type='o' direction='in'/><arg name='Position' type='x' direction='in'/></method>"
    "    <method name='Seek'><arg name='Offset' type='x' direction='in'/></method>"
    "    <signal name='Seeked'><arg name='Position' type='x'/></signal>"
    "  </interface>"
    "</node>";
static void on_bus_acquired(G_GNUC_UNUSED GDBusConnection *c, G_GNUC_UNUSED const gchar *name, G_GNUC_UNUSED gpointer ud) {
    GError *err = NULL;
    GDBusNodeInfo *info = g_dbus_node_info_new_for_xml(NODE_XML, &err);
    if (!info) { g_printerr("node xml: %s\n", err->message); exit(1); }
    conn = c;
    for (int i = 0; info->interfaces && info->interfaces[i]; i++) {
        if (!g_dbus_connection_register_object(c, OBJ_PATH, info->interfaces[i], &player_vtable, NULL, NULL, &err)) {
            g_printerr("register %s: %s\n", info->interfaces[i]->name, err ? err->message : "?");
            exit(1);
        }
    }
    g_print("READY\n");
    fflush(stdout);
}
static void on_name_lost(G_GNUC_UNUSED GDBusConnection *c, const gchar *name, G_GNUC_UNUSED gpointer ud) {
    g_printerr("NOM PERDU: %s\n", name);
    exit(1);
}
static gboolean on_stdin(GIOChannel *ch, G_GNUC_UNUSED GIOCondition cond, G_GNUC_UNUSED gpointer ud) {
    gchar *line = NULL;
    GError *err = NULL;
    if (g_io_channel_read_line(ch, &line, NULL, NULL, &err) != G_IO_STATUS_NORMAL)
        return G_SOURCE_CONTINUE;
    if (line) {
        g_strchomp(line);
        if (g_str_has_prefix(line, "status ")) {
            STATUS = g_strdup(line + 7);
            const char *names[] = {"PlaybackStatus"};
            emit_properties_changed(PLAYER_IFACE, names, 1);
        } else if (g_str_has_prefix(line, "pos ")) {
            position_us = (gint64)(g_ascii_strtod(line + 4, NULL) * 1e6);
            emit_seeked();
        } else if (g_str_has_prefix(line, "meta ")) {
            char *p = line + 5;
            char *sp = strchr(p, ' ');
            if (sp) {
                *sp = 0;
                length_us = (gint64)(g_ascii_strtod(p, NULL) * 1e6);
                TITLE = g_strdup(sp + 1);
            } else {
                length_us = (gint64)(g_ascii_strtod(p, NULL) * 1e6);
                TITLE = "";
            }
            const char *names[] = {"Metadata"};
            emit_properties_changed(PLAYER_IFACE, names, 1);
        } else if (g_str_has_prefix(line, "cseek ")) {
            can_seek_flag = atoi(line + 6) ? TRUE : FALSE;
            const char *names2[] = {"CanSeek"};
            emit_properties_changed(PLAYER_IFACE, names2, 1);
        } else if (!strcmp(line, "quit")) {
            g_main_loop_quit(loop);
        }
        g_free(line);
    }
    return G_SOURCE_CONTINUE;
}
int main(void) {
    loop = g_main_loop_new(NULL, FALSE);
    guint owner = g_bus_own_name(G_BUS_TYPE_SESSION, "org.mpris.MediaPlayer2.sonde", G_BUS_NAME_OWNER_FLAGS_NONE, on_bus_acquired, NULL, on_name_lost, NULL, NULL);
    GIOChannel *ch = g_io_channel_unix_new(0);
    g_io_add_watch(ch, G_IO_IN, on_stdin, NULL);
    g_unix_signal_add(SIGTERM, (GSourceFunc)g_main_loop_quit, loop);
    g_main_loop_run(loop);
    g_bus_unown_name(owner);
    return 0;
}
CEOF
# Drapeaux du compilateur : découpage voulu (justification hors directive).
# shellcheck disable=SC2046
gcc -O2 -o "$T/fake_mpris" "$T/fake_mpris.c" $(pkg-config --cflags --libs gio-2.0) \
    || { echo "ECHEC: compilation du faux daemon MPRIS"; exit 1; }

# ---- 2. Sonde : copies renommées + faits de pont + pont de test ----
cp "$SHELL_DIR/island.plm" "$T/sonde_mpris38.plm"
cp "$SHELL_DIR/palette.plm" "$T/palette.plm"
cp "$SHELL_DIR/island.luau" "$T/sonde_mpris38.luau"
grep -q "PASSE 38 (Phase 2 P2-6)" "$T/sonde_mpris38.luau" \
    || { echo "ECHEC: gardes P2-6 absentes de $SHELL_DIR/island.luau"; exit 1; }
grep -q "Phase 3 P3-2" "$T/sonde_mpris38.luau" \
    || { echo "ECHEC: préconditions P3-2 absentes de $SHELL_DIR/island.luau"; exit 1; }
grep -q 'fact\["media.can_seek"\]' "$T/sonde_mpris38.luau" \
    || { echo "ECHEC: garde CanSeek absente de $SHELL_DIR/island.luau"; exit 1; }

python3 - "$T/sonde_mpris38.plm" <<'PYEOF'
import sys
p = sys.argv[1]
src = open(p).read()
src = src.replace('scene Islansia {', 'scene SondeMpris38 {', 1)
anchor = '    fact media_progress = 0'
assert src.count(anchor) == 1, 'ancre facts'
src = src.replace(anchor, anchor + '''
    fact tg_cmd = 0
    fact tg_a = 0
    fact tg_anchor_pos = 0
    fact tg_anchor_age = 0
    fact tg_playing = 0
    fact tg_warp = 0
    fact tg_seek_ok = 0
    fact tg_seek_code = 0
    fact tg_seek_target = -1''', 1)
open(p, 'w').write(src)
PYEOF

cat >> "$T/sonde_mpris38.luau" <<'EOF'

-- ==== Pont de test (copie sonde uniquement — JAMAIS dans le dépôt) ====
-- Exécute les handlers de progression avec des payloads injectés : le
-- harnais pose tg_a PUIS tg_cmd via --say fact (qui n'émet PAS d'événement
-- vers le Luau, mesure passe 14) et ce poll les relit — même motif que le
-- pont du harnais du titre. now/mpris_position sont des locaux
-- ré-assignables : déformer l'horloge simule une veille, l'override simule
-- une vérité MPRIS fraîche.
local tg_warp_total = 0
local tg_seek_ok, tg_seek_code, tg_seek_target = 0, 0, -1   -- verdicts P3-2
every(100, function()
    local cmd = fact.tg_cmd or 0
    if cmd == 0 then return end
    local a = fact.tg_a or 0
    if cmd == 1 then
        apply_position(a)
    elseif cmd == 2 then
        apply_playing(a == 1)
    elseif cmd == 3 then
        apply_length(a)
    elseif cmd == 4 then
        new_track_progress()
    elseif cmd == 5 then
        tg_warp_total = tg_warp_total + a
        now = function() return os.clock() + tg_warp_total end
    elseif cmd == 6 then
        if a >= 0 then
            mpris_position = function() return a end
        else
            mpris_position = function() return fact["media.position"] end
        end
    elseif cmd == 11 then
        -- Validation directe avec l'état vivant (identité cohérente) :
        -- validate_seek est PURE (aucun re-ancrage, aucun sys.call), le
        -- verdict est exporté sans toucher à la barre.
        local ok, target, code = validate_seek(a)
        tg_seek_ok = ok and 1 or 0
        tg_seek_code = code or 1
        tg_seek_target = ok and target or -1
    elseif cmd == 12 then
        -- Identité forcée en rupture (seen_title ≠ titre vivant) : c'est
        -- l'état que produit la course titre <250 ms — le service a déjà
        -- changé de titre, le tick ne l'a pas encore absorbé. Rupture,
        -- validation et restauration ATOMIQUES dans le même poll : le
        -- tick 250 ms ne peut pas s'insérer (aucun new_track parasite).
        local saved = seen_title
        seen_title = "Piste Fantôme (override harnais)"
        local ok, target, code = validate_seek(a)
        tg_seek_ok = ok and 1 or 0
        tg_seek_code = code or 1
        tg_seek_target = ok and target or -1
        seen_title = saved
    elseif cmd == 13 then
        -- Seek aberrant : NaN construit côté pont (0/0 — infaisable via
        -- --say fact, le parseur des faits refuse la chaîne).
        local ok, target, code = validate_seek(0 / 0)
        tg_seek_ok = ok and 1 or 0
        tg_seek_code = code or 1
        tg_seek_target = ok and target or -1
    end
    fact.tg_anchor_pos = anchor_pos
    fact.tg_anchor_age = (anchor_time ~= nil) and (now() - anchor_time) or -1
    fact.tg_playing = anchor_playing and 1 or 0
    fact.tg_warp = tg_warp_total
    fact.tg_seek_ok = tg_seek_ok
    fact.tg_seek_code = tg_seek_code
    fact.tg_seek_target = tg_seek_target
    fact.tg_cmd = 0
end)
EOF

"$PLEAMAR" --check "$T/sonde_mpris38.plm" >/dev/null || { echo "ECHEC: --check sonde"; exit 1; }

# ---- 3. Lancement : bus PRIVÉ, daemon AVANT pleamar (passe 30 : course
#         acquisition du nom / activation) ----
mkdir -p "$T/xdgdata"
export XDG_DATA_HOME="$T/xdgdata"
rm -f "${XDG_RUNTIME_DIR}/pleamar/sonde_mpris38.sock"
mkfifo "$T/controle"
exec 3<>"$T/controle"     # le lecteur du daemon ne voit jamais d'EOF

# Le script interne est volontairement entre simples quotes : ses $1/$5…
# sont les arguments DU WRAPPER dbus-run-session (justification hors directive).
# shellcheck disable=SC2016
dbus-run-session -- bash -c '
    set -u
    "$1" < "$5" > "$6" 2>&1 &
    DAEMON=$!
    for _ in $(seq 1 80); do grep -q READY "$6" 2>/dev/null && break; sleep 0.1; done
    grep -q READY "$6" || exit 3
    "$2" --scene "$3" --no-hud --screen "$4" --seconds 300 > "$7" 2>&1 &
    PL=$!
    trap "kill \$DAEMON \$PL 2>/dev/null" EXIT
    wait $PL
' _ "$T/fake_mpris" "$PLEAMAR" "$T/sonde_mpris38.plm" "$SCREEN" \
    "$T/controle" "$T/daemon.log" "$T/journal.log" >/dev/null 2>&1 &
# stdout/stderr du runner DÉTOURNÉS : un enfant qui survit au lanceur et
# hérite de ses tubes les garde ouverts (piège documenté passe 18) — le
# pipeline de sortie du harnais attendrait la fin de pleamar (300 s).
SONDE_PID=$!

for _ in $(seq 1 60); do
    grep -q "running in" "$T/journal.log" 2>/dev/null && break
    sleep 0.25
done
grep -q "running in" "$T/journal.log" || { echo "ECHEC: sonde non démarrée"; cat "$T/journal.log" "$T/daemon.log" 2>/dev/null; exit 1; }
sleep 2

FAILS=0
say() { "$PLEAMAR" --say sonde_mpris38 "$@" >/dev/null 2>&1; }
get() { "$PLEAMAR" --say sonde_mpris38 "get $1" 2>/dev/null | tail -1; }
daemon() { printf '%s\n' "$1" >&3; }
cmd() { # cmd <tg_a> <tg_cmd> — pose l'argument PUIS la commande (poll 100 ms)
    say "fact tg_a $1"; sleep 0.8
    say "fact tg_cmd $2"; sleep 0.8
}
check() { # check <nom> <obtenu> <attendu> <tolerance>
    local ok
    ok=$(python3 -c "print('OK' if abs(float('$2')-float('$3')) <= $4 else 'KO')" 2>/dev/null) || ok=KO
    if [[ $ok == OK ]]; then echo "PASS $1 (=$2)"; else echo "FAIL $1: obtenu=$2 attendu=$3"; FAILS=$((FAILS+1)); fi
}
between() { # between <nom> <valeur> <min> <max>
    local ok
    ok=$(python3 -c "print('OK' if ($3) < float('$2') < ($4) else 'KO')" 2>/dev/null) || ok=KO
    if [[ $ok == OK ]]; then echo "PASS $1 (=$2)"; else echo "FAIL $1: obtenu=$2 hors [$3;$4]"; FAILS=$((FAILS+1)); fi
}
inferieur() { # inferieur <nom> <valeur> <max>
    local ok
    ok=$(python3 -c "print('OK' if float('$2') < ($3) else 'KO')" 2>/dev/null) || ok=KO
    if [[ $ok == OK ]]; then echo "PASS $1 (=$2)"; else echo "FAIL $1: obtenu=$2 >= $3"; FAILS=$((FAILS+1)); fi
}

# ---- B0 : la chaîne réelle voit le faux daemon ----
PLAYING=$(get media.playing)
PLAYER=$(get media.player)
if [[ "$PLAYER" == "sonde" ]]; then
    echo "PASS B0c media.player=sonde (faux daemon vu par le service natif)"
else
    echo "FAIL B0c: media.player=$PLAYER"; FAILS=$((FAILS+1))
fi
if [[ "$PLAYING" == "false" || "$PLAYING" == "0" ]]; then
    echo "PASS B0a media.playing=false (faux daemon en pause, chaîne réelle)"
else
    echo "FAIL B0a: media.playing=$PLAYING"; FAILS=$((FAILS+1))
fi
check "B0b media.length=0 (aucune piste)" "$(get media.length)" 0 0.001

# ---- G1 : extrapolation + positions aberrantes refusées ----
daemon "meta 200 Piste A"; sleep 1
echo "DIAG après meta: title=$(get media.title) length=$(get media.length) player=$(get media.player)"
daemon "pos 40"; sleep 0.8
echo "DIAG après pos 40: position=$(get media.position)"
daemon "status Playing"; sleep 1.3
echo "DIAG après status: playing=$(get media.playing) progress=$(get media_progress)"
P1=$(get media_progress)
between "G1a extrapolation depuis pos 40 en lecture" "$P1" 0.20 0.30
daemon "pos 999999"; sleep 0.9
P2=$(get media_progress)
between "G1b position 999999 s refusée (ni saut ni 100 %)" "$P2" 0.20 0.30
ok=$(python3 -c "print('OK' if float('$P2') > float('$P1') - 0.002 else 'KO')")
if [[ $ok == OK ]]; then echo "PASS G1c ancre conservée (extrapolation continue $P1→$P2)"; else echo "FAIL G1c: $P1→$P2"; FAILS=$((FAILS+1)); fi
daemon "pos 210"; sleep 0.9
P3=$(get media_progress)
between "G1d position 210 s (> durée 200 + marge 5) refusée" "$P3" 0.20 0.30
daemon "pos 45"; sleep 0.9
P4=$(get media_progress)
between "G1e position crédible 45 s acceptée" "$P4" 0.222 0.30

# ---- G3 : longueur seule → PAS de réinitialisation ----
daemon "meta 201 Piste A"; sleep 1
P5=$(get media_progress)
between "G3 longueur 200→201 seule : barre NON réinitialisée" "$P5" 0.20 0.30

# ---- G2 : pause fige sur l'EXTRAPOLÉ ----
daemon "status Paused"; sleep 1
Q1=$(get media_progress)
between "G2a fige sur l'extrapolé (> vérité fact 45/201=0.224)" "$Q1" 0.228 0.30
sleep 1.5
Q2=$(get media_progress)
check "G2b immobilité exacte en pause" "$Q2" "$Q1" 0.0005

# ---- G5 : reprise ré-aligne sur la vérité fraîche ----
daemon "pos 75"; sleep 1
R1=$(get media_progress)
between "G5a pos fraîche 75 s re-ancrée (toujours en pause)" "$R1" 0.36 0.385
daemon "status Playing"; sleep 1
R2=$(get media_progress)
between "G5b reprise sans réinitialisation (extrapole depuis 75)" "$R2" 0.36 0.42

# ---- G4 : nouvelle piste (titre) → la barre REPART ----
daemon "pos 100"; sleep 1
S1=$(get media_progress)
between "G4a pos 100 s affichée avant le changement" "$S1" 0.45 0.53
daemon "meta 201 Piste B"; sleep 1
S2=$(get media_progress)
inferieur "G4b nouvelle piste (titre B) : barre repartie de ~0" "$S2" 0.02

# ---- G6 : reprise après veille — chaîne réelle + horloge déformée par le
#         pont (suspend simulé) + vérité fraîche simulée (override) ----
daemon "status Paused"; sleep 1      # pause réelle : fige l'extrapolé courant
cmd 0 7          # export d'état (sans effet) : âge avant veille
AGE0=$(get tg_anchor_age)
cmd 3600 5       # horloge déformée : +3600 s (suspend simulé)
cmd 90 6         # vérité MPRIS fraîche simulée : 90 s
daemon "status Playing"; sleep 1   # reprise RÉELLE → garde d'âge (> 30 s)
sleep 0.5
cmd 0 7          # export d'état : âge après reprise
U2=$(get media_progress)
AGE=$(get tg_anchor_age)
between "G6 reprise après veille : re-ancré sur la vérité fraîche 90 s" "$U2" 0.43 0.50
ok=$(python3 -c "print('OK' if 0 <= float('$AGE') < 30 else 'KO')")
if [[ $ok == OK ]]; then echo "PASS G6c ancre ré-jeune après reprise (âge=$AGE s, avant veille : $AGE0)"; else echo "FAIL G6c: âge=$AGE"; FAILS=$((FAILS+1)); fi

# ============================================================
# PASSE 43 (Phase 3 P3-2) — préconditions du seek (gardes #146 côté Lua)
# W1 seek normal accepté ; W2 non seekable → refusé ; W3 piste changée →
# refusé ; W4 seek aberrant (NaN) → refusé. W1/W2/W4c passent par le
# CHEMIN RÉEL (--say emit seek_to → handler → media.seek → SetPosition) ;
# W3 et W4a-b par le pont (validate_seek direct, verdict exporté — la
# course titre <250 ms n'est pas pilotable de l'extérieur sans override).
# ============================================================
cmd -1 6    # lève l'override de la vérité MPRIS posé par G6

# ---- W1 : seek normal accepté (chemin réel) ----
daemon "meta 300 Piste C"; sleep 1      # nouvelle piste : la barre repart
daemon "pos 30"; sleep 0.9
daemon "status Playing"; sleep 1.3
REF_A=$(grep -c "seek refusé" "$T/journal.log"); REF_A=${REF_A:-0}
say "emit seek_to 0.5"; sleep 1.4
W1=$(get media_progress)
between "W1a seek normal accepté : barre sautée à la fraction" "$W1" 0.47 0.56
WPOS=$(get media.position)
check "W1b SetPosition RÉELLE acceptée par le faux lecteur (150 s)" "$WPOS" 150 2
REF_B=$(grep -c "seek refusé" "$T/journal.log"); REF_B=${REF_B:-0}
if [[ $REF_B -eq $REF_A ]]; then
    echo "PASS W1c aucune ligne de refus (seek accepté)"
else
    echo "FAIL W1c: refus inattendu ($REF_A→$REF_B)"; FAILS=$((FAILS+1))
fi

# ---- W2 : non seekable → refusé (flip CanSeek du daemon, chemin réel) ----
daemon "status Paused"; sleep 1         # fige l'extrapolé (immobilité exacte)
daemon "cseek 0"; sleep 1.2
CS=$(get media.can_seek)
if [[ "$CS" == "false" || "$CS" == "0" ]]; then
    echo "PASS W2a CanSeek=false publié par le service natif"
else
    echo "FAIL W2a: media.can_seek=$CS"; FAILS=$((FAILS+1))
fi
Q1=$(get media_progress)
say "emit seek_to 0.7"; sleep 1.4
Q2=$(get media_progress)
check "W2b seek refusé (non seekable) : barre immobile" "$Q2" "$Q1" 0.0005
if grep -q "island: seek refusé (non seekable)" "$T/journal.log"; then
    echo "PASS W2c log doux « seek refusé (non seekable) »"
else
    echo "FAIL W2c: ligne de refus absente"; FAILS=$((FAILS+1))
fi
daemon "cseek 1"; sleep 1.2             # restaure CanSeek (pause conservée)

# ---- W3 : piste changée → seek refusé (pont : course titre simulée) ----
cmd 0.5 11                              # validate direct, identité cohérente
K1=$(get tg_seek_ok); CK1=$(get tg_seek_code); TT1=$(get tg_seek_target)
check "W3a pont : accepté quand l'identité est cohérente" "$K1" 1 0.001
check "W3b pont : code accepté" "$CK1" 1 0.001
check "W3c pont : cible = 0,5 × durée (150 s)" "$TT1" 150 0.5
cmd 0.5 12                              # rupture d'identité forcée + validate
K2=$(get tg_seek_ok); CK2=$(get tg_seek_code); TT2=$(get tg_seek_target)
check "W3d pont : piste changée → REFUSÉ" "$K2" 0 0.001
check "W3e pont : code piste changée" "$CK2" 3 0.001
check "W3f pont : aucune cible (refus sans re-ancrage)" "$TT2" -1 0.001
Q0=$(get media_progress)
sleep 0.7
Q3=$(get media_progress)
check "W3g barre immobile pendant les validations du pont" "$Q3" "$Q0" 0.0005

# ---- W4 : seek aberrant (NaN) → refusé ----
cmd 0 13                                # validate_seek(0/0) direct
K3=$(get tg_seek_ok); CK3=$(get tg_seek_code); TT3=$(get tg_seek_target)
check "W4a pont : NaN refusé" "$K3" 0 0.001
check "W4b pont : code bornes" "$CK3" 4 0.001
check "W4c pont : aucune cible" "$TT3" -1 0.001
say "emit seek_to nan"; sleep 1.2       # chemin réel : le payload NaN passe
if grep -q "island: seek refusé (bornes)" "$T/journal.log"; then
    echo "PASS W4d NaN par le chemin réel : log doux « seek refusé (bornes) »"
else
    echo "FAIL W4d: le NaN du chemin réel n'a pas été refusé"; FAILS=$((FAILS+1))
fi
Q4=$(get media_progress)
check "W4e barre immobile après le refus du chemin réel" "$Q4" "$Q3" 0.0005

# ---- Santé du runtime ----
say "quit"; sleep 1
if grep -q "runtime error" "$T/journal.log" || grep -q "attempt to index" "$T/journal.log"; then
    echo "FAIL santé : erreur runtime Luau"; FAILS=$((FAILS+1))
    grep -m3 "runtime error\|attempt to index" "$T/journal.log"
else
    echo "PASS santé : 0 erreur runtime Luau"
fi

echo "----"
if [[ $FAILS -eq 0 ]]; then echo "test_mpris_gardes : TOUT PASSE"; exit 0
else
    echo "test_mpris_gardes : $FAILS échec(s)"
    echo "--- journal (fin) :"; tail -25 "$T/journal.log" 2>/dev/null
    echo "--- daemon (fin) :"; tail -5 "$T/daemon.log" 2>/dev/null
    exit 1
fi
