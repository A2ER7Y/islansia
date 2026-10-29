#!/usr/bin/env bash
# Islansia — commandes non destructives du socle.
set -euo pipefail
IFS=$'\n\t'
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
SCENE="$ROOT/shell/island.plm"
STATE_HOME=${XDG_STATE_HOME:-"$HOME/.local/state"}/islansia
PID_FILE="$STATE_HOME/pleamar.pid"
fail() { printf 'islansia: %s\n' "$1" >&2; exit 2; }
find_cli() {
    if [[ -n ${ISLANSIA_CLI:-} && -x ${ISLANSIA_CLI:-} ]]; then printf '%s\n' "$ISLANSIA_CLI"
    elif [[ -x "$ROOT/target/debug/islansia" ]]; then printf '%s\n' "$ROOT/target/debug/islansia"
    elif command -v islansia >/dev/null 2>&1; then command -v islansia
    else return 1; fi
}
cli() {
    local executable
    executable=$(find_cli) || fail "CLI Rust absente ; compilez d’abord le workspace."
    "$executable" "$@"
}
check_no_shell_conflict() {
    local name
    # Détection conservatrice : elle ne prétend pas inventorier toutes les configurations.
    for name in quickshell ags ignis eww waybar pleamar; do
        if pgrep -x "$name" >/dev/null 2>&1; then
            fail "un autre shell ($name) est actif ; double lancement refusé."
        fi
    done
}
launch_shell() {
    command -v pleamar >/dev/null 2>&1 || fail "pleamar est absent ; aucune installation automatique ne sera faite."
    check_no_shell_conflict
    [[ -f "$SCENE" ]] || fail "scène principale absente."
    pleamar --check "$SCENE" >/dev/null || fail "scène refusée par le vérificateur pleamar."
    install -d -m 700 "$STATE_HOME"
    [[ ! -f "$PID_FILE" ]] || fail "un identifiant de lancement existe déjà ; utilisez status ou stop."
    pleamar "$SCENE" &
    local pid=$! status=0
    umask 077
    printf '%s\n' "$pid" > "$PID_FILE.tmp"
    mv "$PID_FILE.tmp" "$PID_FILE"
    wait "$pid" || status=$?
    rm -f "$PID_FILE"
    return "$status"
}
stop_shell() {
    [[ -f "$PID_FILE" ]] || fail "aucune instance enregistrée par ce lanceur."
    local pid cmdline
    IFS= read -r pid < "$PID_FILE"
    [[ $pid =~ ^[0-9]+$ ]] || fail "identifiant de processus invalide."
    [[ -r "/proc/$pid/cmdline" ]] || fail "processus déjà terminé ou inaccessible."
    cmdline=$(tr '\0' '\n' < "/proc/$pid/cmdline")
    grep -Fqx -- "$SCENE" <<< "$cmdline" || fail "PID non réutilisable : identité de la scène différente."
    kill -TERM "$pid"
    rm -f "$PID_FILE"
}
status_shell() {
    if [[ -f "$PID_FILE" ]]; then
        local pid
        IFS= read -r pid < "$PID_FILE"
        if [[ $pid =~ ^[0-9]+$ ]] && kill -0 "$pid" 2>/dev/null; then
            printf '{"recorded_running":true}\n'; return 0
        fi
    fi
    printf '{"recorded_running":false}\n'
}
safe_mode() {
    [[ ${1:-} == '--no-preexisting-configuration' ]] || fail "N1 exige une restauration native ou une confirmation explicite du vide initial."
    [[ -n ${ISLANSIA_FROZEN_PLEAMAR:-} && -x ${ISLANSIA_FROZEN_PLEAMAR:-} ]] || fail "runtime figé absent ; aucune substitution ne sera téléchargée."
    [[ -n ${ISLANSIA_FROZEN_MAREA:-} && -f ${ISLANSIA_FROZEN_MAREA:-} ]] || fail "marea-plm figée absente ; restauration native non simulée."
    check_no_shell_conflict
    exec "$ISLANSIA_FROZEN_PLEAMAR" "$ISLANSIA_FROZEN_MAREA"
}
config_ui() {
    if command -v islansia-settings >/dev/null 2>&1; then exec islansia-settings "$@"
    elif [[ -x "$ROOT/target/debug/islansia-settings" ]]; then exec "$ROOT/target/debug/islansia-settings" "$@"
    fi
    fail "application Paramètres non compilée dans cet environnement."
}
case ${1:-help} in
    launch) [[ $# -eq 1 ]] || fail "usage : islansia.sh launch"; launch_shell ;;
    stop) [[ $# -eq 1 ]] || fail "usage : islansia.sh stop"; stop_shell ;;
    status) status_shell ;;
    detect|capabilities) cli detect ;;
    default-config) cli default-config ;;
    check-config) [[ $# -eq 2 ]] || fail "usage : islansia.sh check-config FICHIER"; cli check-config "$2" ;;
    doctor)
        cli detect
        if command -v pleamar >/dev/null 2>&1; then
            pleamar --check "$SCENE" >/dev/null
            printf '{"scene_syntax":"accepted_only_after_version_verification"}\n'
        else printf '{"scene_syntax":"not_validated_pleamar_absent"}\n'; fi
        ;;
    debug-report) cli detect ;;
    config) shift; config_ui "$@" ;;
    safe-mode) shift; safe_mode "$@" ;;
    install|update|plugins|mods|uninstall) fail "commande $1 non implémentée : aucune modification n’a été effectuée." ;;
    help|--help|-h)
        cat <<'EOF'
Usage : islansia.sh COMMANDE
  launch | stop | status       Socle pleamar, sans installation ni remplacement de shell
  detect | capabilities       Rapport de capacités sans identifiants privés
  doctor | debug-report       Diagnostics en lecture seule
  default-config              Configuration par défaut sur stdout
  check-config FICHIER        Validation en mémoire, sans sauvegarde
  config [--page ID]          Application Paramètres si elle est compilée
  safe-mode --no-preexisting-configuration
                             Roue figée fournie explicitement par l’utilisateur
Les commandes install/update/plugins/mods/uninstall refusent tant que leur
transaction et leurs tests ne sont pas implémentés.
EOF
        ;;
    *) fail "commande inconnue ; utilisez --help." ;;
esac
