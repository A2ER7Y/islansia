#!/usr/bin/env bash
# Islansia — commandes non destructives du socle.
set -euo pipefail
IFS=$'\n\t'
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
# pleamar part du dossier des scènes avec un chemin relatif : ses journaux ne portent
# ainsi aucun chemin personnel.
SCENE_DIR="$ROOT/shell"
SCENE_FILE=island.plm
SCENE_NAME=${SCENE_FILE%.plm}
STATE_HOME=${XDG_STATE_HOME:-"$HOME/.local/state"}/islansia
PID_FILE="$STATE_HOME/pleamar.pid"
READY_TIMEOUT_MS=${ISLANSIA_READY_TIMEOUT_MS:-15000}
STOP_GRACE_MS=${ISLANSIA_STOP_GRACE_MS:-5000}
WATCHDOG_ENABLED=${ISLANSIA_WATCHDOG:-0}
WATCHDOG_CRASH_WINDOW_MS=30000
WATCHDOG_MAX_CRASHES=3
WATCHDOG_MAX_BACKOFF_MS=5000
WATCHDOG_BASE_BACKOFF_MS=250
RECORD='' RECORD_PID='' RECORD_START='' READY_MS=''
CHILD_PID='' CHILD_START='' CHILD_RECORD=''
TARGET_DISPLAY='' TARGET_BUS=''
fail() { printf 'islansia: %s\n' "$1" >&2; exit 2; }
not_ready() { printf 'islansia: %s\n' "$1" >&2; exit 3; }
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
now_ms() {
    local micros=${EPOCHREALTIME//[!0-9]/}
    printf '%s\n' "$(( 10#$micros / 1000 ))"
}
# Instant de démarrage (champ 22 de /proc/PID/stat) d'un processus vivant : il distingue
# un PID réutilisé. Un zombie n'est plus vivant.
proc_start_time() {
    local stat rest
    local -a fields
    { stat=$(< "/proc/$1/stat"); } 2>/dev/null || return 1
    rest=${stat##*) }
    IFS=' ' read -r -a fields <<< "$rest"
    [[ ${fields[0]:-Z} != [ZX] && ${fields[19]:-} =~ ^[0-9]+$ ]] || return 1
    printf '%s\n' "${fields[19]}"
}
# État du processus (champ 3 de /proc/PID/stat) : R, S, D, T, Z, X…
proc_state() {
    local stat
    { stat=$(< "/proc/$1/stat"); } 2>/dev/null || return 1
    stat=${stat##*) }
    printf '%s\n' "${stat:0:1}"
}
running_since() {
    local current
    current=$(proc_start_time "$1") || return 1
    [[ $current == "$2" ]]
}
# L'instance enregistrée : même processus, lancé depuis le dossier des scènes sur la scène
# principale. Un PID réutilisé par un autre programme n'est jamais visé.
instance_alive() {
    local pid=$1 start=$2 cwd cmdline
    [[ $pid =~ ^[0-9]+$ && $start =~ ^[0-9]+$ ]] || return 1
    running_since "$pid" "$start" || return 1
    cwd=$(readlink -- "/proc/$pid/cwd" 2>/dev/null) || return 1
    [[ $cwd == "$SCENE_DIR" ]] || return 1
    { cmdline=$(tr '\0' '\n' < "/proc/$pid/cmdline"); } 2>/dev/null || return 1
    grep -Fqx -- "$SCENE_FILE" <<< "$cmdline"
}
read_record() {
    RECORD='' RECORD_PID='' RECORD_START=''
    [[ -f $PID_FILE ]] || return 1
    { RECORD=$(< "$PID_FILE"); } 2>/dev/null || RECORD=''
    if [[ $RECORD =~ ^([0-9]+)\ ([0-9]+)$ ]]; then
        RECORD_PID=${BASH_REMATCH[1]} RECORD_START=${BASH_REMATCH[2]}
    fi
}
remove_record_if() {
    local current
    { current=$(< "$PID_FILE"); } 2>/dev/null || return 0
    if [[ $current == "$1" ]]; then rm -f -- "$PID_FILE"; fi
}
# SIGTERM, puis SIGKILL après le délai de grâce ; `check` dit si la cible est toujours la même.
terminate() {
    local check=$1 pid=$2 start=$3 waited=0 killed=0
    "$check" "$pid" "$start" || return 0
    kill -TERM "$pid" 2>/dev/null || return 0
    while "$check" "$pid" "$start"; do
        if (( waited >= STOP_GRACE_MS + 2000 )); then return 1; fi
        if (( !killed && waited >= STOP_GRACE_MS )); then
            kill -KILL "$pid" 2>/dev/null || true
            killed=1
        fi
        sleep 0.05
        waited=$(( waited + 50 ))
    done
}
resolve_display() {
    local display=$1 runtime=$2
    [[ -n $display ]] || return 1
    if [[ $display != /* ]]; then
        [[ -n $runtime ]] || return 1
        display="${runtime%/}/$display"
    fi
    printf '%s\n' "$display"
}
resolve_bus() {
    local address=${1%%;*} item
    local -a items kept=()
    if [[ -z $address ]]; then
        [[ -n $2 ]] || return 1
        address="unix:path=${2%/}/bus"
    fi
    IFS=',' read -r -a items <<< "$address"
    for item in "${items[@]}"; do
        if [[ $item != guid=* ]]; then kept+=("$item"); fi
    done
    local IFS=','
    printf '%s\n' "${kept[*]}"
}
# Valeur d'une variable de l'environnement initial d'un processus ; elle n'est jamais affichée.
proc_env() {
    local entry
    local -a entries
    { mapfile -d '' -t entries < "/proc/$1/environ"; } 2>/dev/null || return 1
    for entry in "${entries[@]}"; do
        if [[ $entry == "$2="* ]]; then
            printf '%s\n' "${entry#*=}"
            return 0
        fi
    done
    return 1
}
# Un shell d'une autre session (autre affichage et autre bus) ne recouvre pas l'île et ne lui
# dispute aucun nom D-Bus. Ce qui ne peut pas être établi compte comme un conflit.
in_target_session() {
    local pid=$1 runtime display bus
    [[ -n $TARGET_DISPLAY && -n $TARGET_BUS ]] || return 0
    runtime=$(proc_env "$pid" XDG_RUNTIME_DIR) || runtime=''
    display=$(proc_env "$pid" WAYLAND_DISPLAY) || return 0
    display=$(resolve_display "$display" "$runtime") || return 0
    bus=$(proc_env "$pid" DBUS_SESSION_BUS_ADDRESS) || bus=''
    bus=$(resolve_bus "$bus" "$runtime") || return 0
    [[ $display == "$TARGET_DISPLAY" || $bus == "$TARGET_BUS" ]]
}
check_no_shell_conflict() {
    local name pid
    TARGET_DISPLAY=$(resolve_display "${WAYLAND_DISPLAY:-}" "${XDG_RUNTIME_DIR:-}") || TARGET_DISPLAY=''
    TARGET_BUS=$(resolve_bus "${DBUS_SESSION_BUS_ADDRESS:-}" "${XDG_RUNTIME_DIR:-}") || TARGET_BUS=''
    # Détection conservatrice : elle ne prétend pas inventorier toutes les configurations.
    for name in quickshell ags ignis eww waybar pleamar; do
        while IFS= read -r pid; do
            if [[ -n $pid ]] && in_target_session "$pid"; then
                # Un processus stoppé (SIGSTOP, état T) n'occupe plus l'affichage.
                local state
                state=$(proc_state "$pid") || state=''
                [[ $state == T ]] && continue
                fail "un autre shell ($name) est actif dans cette session ; double lancement refusé."
            fi
        done < <(pgrep -x "$name" || true)
    done
}
# Prêt : la scène répond à `hello` avec ce PID et a composé une image sur une surface non
# vide, car pleamar ne sert `describe` qu'au moment d'une composition.
wait_ready() {
    local pid=$1 start=$2 t0=$3 answer pattern='panel [1-9][0-9]*×[1-9][0-9]*'
    while (( $(now_ms) - t0 < READY_TIMEOUT_MS )); do
        running_since "$pid" "$start" || return 1
        answer=$(pleamar --say "$SCENE_NAME" hello describe 2>/dev/null) || answer=''
        if [[ $answer == *" pid $pid "* && $answer =~ $pattern ]]; then
            READY_MS=$(( $(now_ms) - t0 ))
            return 0
        fi
        sleep 0.1
    done
    return 1
}
# Le message de bash sur un enfant tué par un signal commence par le chemin absolu du script :
# il est supprimé avec la sortie d’erreur de `wait`.
reap_child() { { wait "$CHILD_PID"; } 2>/dev/null; }
stop_child() {
    if [[ -n $CHILD_START ]]; then terminate running_since "$CHILD_PID" "$CHILD_START" || true; fi
    reap_child || true
    remove_record_if "$CHILD_RECORD"
}
on_launcher_signal() {
    trap - HUP INT TERM
    stop_child
    exit "$1"
}
launch_shell() {
    command -v pleamar >/dev/null 2>&1 || fail "pleamar est absent ; aucune installation automatique ne sera faite."
    [[ -f "$SCENE_DIR/$SCENE_FILE" ]] || fail "scène principale absente."
    [[ $READY_TIMEOUT_MS =~ ^[0-9]+$ && $STOP_GRACE_MS =~ ^[0-9]+$ ]] || fail "délai d’attente invalide."
    install -d -m 700 "$STATE_HOME"
    if read_record; then
        if instance_alive "$RECORD_PID" "$RECORD_START"; then
            fail "Islansia est déjà lancé par ce lanceur ; utilisez status ou stop."
        fi
        rm -f -- "$PID_FILE"
        printf 'islansia: enregistrement périmé retiré sans envoyer de signal.\n' >&2
    fi
    # Sans adaptateur capable de suspendre les surfaces natives, l’existant ne peut pas être
    # enregistré automatiquement : seul l’utilisateur peut confirmer le vide.
    if [[ ! -e "$STATE_HOME/preexisting.json" ]]; then
        printf '%s\n' "islansia: inventaire de l’existant non enregistré : la roue figée reste interdite tant que le vide n’est pas confirmé (islansia.sh inventory status)." >&2
    fi
    check_no_shell_conflict
    (cd -- "$SCENE_DIR" && pleamar --check "$SCENE_FILE" >/dev/null) \
        || fail "scène refusée par le vérificateur pleamar."
    local t0 status=0
    t0=$(now_ms)
    (cd -- "$SCENE_DIR" && exec pleamar --scene "$SCENE_FILE" --no-hud) &
    CHILD_PID=$!
    CHILD_START=$(proc_start_time "$CHILD_PID") || CHILD_START=''
    CHILD_RECORD="$CHILD_PID $CHILD_START"
    trap 'on_launcher_signal 129' HUP
    trap 'on_launcher_signal 130' INT
    trap 'on_launcher_signal 143' TERM
    if [[ -n $CHILD_START ]]; then
        (umask 077 && printf '%s\n' "$CHILD_RECORD" > "$PID_FILE.tmp")
        mv -f -- "$PID_FILE.tmp" "$PID_FILE"
    fi
    if [[ -z $CHILD_START ]] || ! wait_ready "$CHILD_PID" "$CHILD_START" "$t0"; then
        stop_child
        not_ready "la scène n’a pas atteint l’état prêt ; instance arrêtée."
    fi
    printf '{"ready":true,"readiness_ms":%s}\n' "$READY_MS"
    reap_child || status=$?
    remove_record_if "$CHILD_RECORD"
    return "$status"
}
stop_shell() {
    read_record || fail "aucune instance enregistrée par ce lanceur."
    if ! instance_alive "$RECORD_PID" "$RECORD_START"; then
        rm -f -- "$PID_FILE"
        printf '{"stopped":false,"stale_record_removed":true}\n'
        return 0
    fi
    terminate instance_alive "$RECORD_PID" "$RECORD_START" \
        || fail "l’instance enregistrée ne s’est pas arrêtée ; enregistrement conservé."
    remove_record_if "$RECORD"
    printf '{"stopped":true}\n'
}
status_shell() {
    if read_record && instance_alive "$RECORD_PID" "$RECORD_START"; then
        printf '{"recorded_running":true}\n'
    else
        printf '{"recorded_running":false}\n'
    fi
}
# Cascade N1 puis rapport N2, menées par la CLI à partir de l’inventaire de l’existant.
safe_mode() {
    [[ $# -eq 0 ]] || fail "usage : islansia.sh safe-mode ; le vide initial se confirme par « islansia.sh inventory confirm-empty »."
    check_no_shell_conflict
    local executable
    executable=$(find_cli) || fail "CLI Rust absente ; compilez d’abord le workspace."
    exec "$executable" safe-mode
}
# Boucle de supervision : relance pleamar avec backoff exponentiel,
# passe en N1 après 3 crashs/30s, ne relance jamais après N2.
# Activée seulement avec ISLANSIA_WATCHDOG=1.
watchdog_loop() {
    local crash_ts=() restart_count=0 now_ms delay_ms level=N0
    while true; do
        now_ms=$(now_ms)
        local -a filtered=()
        local ts
        for ts in "${crash_ts[@]}"; do
            (( now_ms - ts < WATCHDOG_CRASH_WINDOW_MS )) && filtered+=("$ts")
        done
        crash_ts=("${filtered[@]}")
        if [[ $level != N0 ]]; then
            printf 'islansia: watchdog %s — aucune relance automatique.\n' "$level" >&2
            return 1
        fi
        printf 'islansia: watchdog lance pleamar (essai %d, niveau N0).\n' \
            "$(( restart_count + 1 ))" >&2
        local child_start=''
        (cd -- "$SCENE_DIR" && exec pleamar --scene "$SCENE_FILE" --no-hud) &
        CHILD_PID=$!
        child_start=$(proc_start_time "$CHILD_PID") || { wait "$CHILD_PID" 2>/dev/null || true; child_start=''; }
        if [[ -n $child_start ]]; then
            (umask 077 && printf '%s %s\n' "$CHILD_PID" "$child_start" > "$PID_FILE.tmp")
            mv -f -- "$PID_FILE.tmp" "$PID_FILE" 2>/dev/null || true
        fi
        local status=0
        { wait "$CHILD_PID"; } 2>/dev/null || status=$?
        rm -f -- "$PID_FILE"
        local signal_name=''
        if (( status > 128 )); then
            local sig=$(( status - 128 ))
            signal_name=" (signal $sig)"
        fi
        printf 'islansia: pleamar arrêté (code %d)%s.\n' "$status" "$signal_name" >&2
        crash_ts+=("$now_ms")
        local exponent=$(( restart_count > 5 ? 5 : restart_count ))
        delay_ms=$(( WATCHDOG_BASE_BACKOFF_MS * (1 << exponent) ))
        (( delay_ms > WATCHDOG_MAX_BACKOFF_MS )) && delay_ms=$WATCHDOG_MAX_BACKOFF_MS
        restart_count=$(( restart_count + 1 ))
        if (( ${#crash_ts[@]} >= WATCHDOG_MAX_CRASHES )); then
            level=N1
            printf 'islansia: watchdog — %d crashs en moins de %d secondes, passage en N1.\n' \
                "$WATCHDOG_MAX_CRASHES" "$(( WATCHDOG_CRASH_WINDOW_MS / 1000 ))" >&2
            safe_mode || true
            level=N2
            printf 'islansia: watchdog — N1 épuisé, passage en N2.\n' >&2
            return 1
        fi
        printf 'islansia: watchdog attend %d ms avant la prochaine relance.\n' "$delay_ms" >&2
        sleep "$(printf '%.3f' "$(bc <<< "scale=3; $delay_ms / 1000")")"
    done
}
launch_watchdog() {
    [[ -f "$SCENE_DIR/$SCENE_FILE" ]] || fail "scène principale absente."
    install -d -m 700 "$STATE_HOME"
    if read_record; then
        if instance_alive "$RECORD_PID" "$RECORD_START"; then
            fail "Islansia est déjà lancé par ce lanceur ; utilisez status ou stop."
        fi
        rm -f -- "$PID_FILE"
        printf 'islansia: enregistrement périmé retiré sans envoyer de signal.\n' >&2
    fi
    if [[ ! -e "$STATE_HOME/preexisting.json" ]]; then
        printf '%s\n' "islansia: inventaire de l’existant non enregistré : la roue figée reste interdite tant que le vide n’est pas confirmé (islansia.sh inventory status)." >&2
    fi
    check_no_shell_conflict
    (cd -- "$SCENE_DIR" && pleamar --check "$SCENE_FILE" >/dev/null) \
        || fail "scène refusée par le vérificateur pleamar."
    command -v bc >/dev/null 2>&1 || fail "bc est requis pour le calcul des délais du watchdog."
    watchdog_loop
}
launch() {
    if (( WATCHDOG_ENABLED )); then
        shift 2>/dev/null || true
        launch_watchdog "$@"
    else
        launch_shell "$@"
    fi
}
config_ui() {
    if [[ -n ${ISLANSIA_SETTINGS:-} && -x ${ISLANSIA_SETTINGS:-} ]]; then exec "$ISLANSIA_SETTINGS" "$@"
    elif command -v islansia-settings >/dev/null 2>&1; then exec islansia-settings "$@"
    elif [[ -x "$ROOT/target/debug/islansia-settings" ]]; then exec "$ROOT/target/debug/islansia-settings" "$@"
    fi
    fail "application Paramètres non compilée dans cet environnement."
}
case ${1:-help} in
    launch) [[ $# -eq 1 ]] || fail "usage : islansia.sh launch"; launch "$@" ;;
    stop) [[ $# -eq 1 ]] || fail "usage : islansia.sh stop"; stop_shell ;;
    status) status_shell ;;
    detect|capabilities) cli detect ;;
    default-config) cli default-config ;;
    check-config) [[ $# -eq 2 ]] || fail "usage : islansia.sh check-config FICHIER"; cli check-config "$2" ;;
    doctor)
        cli doctor
        if command -v pleamar >/dev/null 2>&1; then
            (cd -- "$SCENE_DIR" && pleamar --check "$SCENE_FILE" >/dev/null)
            printf '{"scene_syntax":"accepted_only_after_version_verification"}\n'
        else printf '{"scene_syntax":"not_validated_pleamar_absent"}\n'; fi
        ;;
    focus-workspace)
        [[ $# -eq 2 ]] || fail "usage : islansia.sh focus-workspace ID"
        cli focus-workspace "$2"
        ;;
    list-workspaces) cli list-workspaces ;;
    session-manuelle) "$ROOT/scripts/session-manuelle.sh" ;;
    debug-report) cli detect ;;
    config) shift; config_ui "$@" ;;
    safe-mode) shift; safe_mode "$@" ;;
    inventory)
        [[ $# -eq 2 && ( $2 == status || $2 == confirm-empty ) ]] || fail "usage : islansia.sh inventory status|confirm-empty"
        cli inventory "$2" ;;
    install|update|plugins|mods|uninstall) fail "commande $1 non implémentée : aucune modification n’a été effectuée." ;;
    help|--help|-h)
        cat <<'EOF'
Usage : islansia.sh COMMANDE
  launch | stop | status       Socle pleamar, sans installation ni remplacement de shell ;
                               « prêt » annoncé après réponse IPC et première image
  detect | capabilities       Rapport de capacités sans identifiants privés
  doctor | debug-report       Diagnostics en lecture seule
  default-config              Configuration par défaut sur stdout
  check-config FICHIER        Validation en mémoire, sans sauvegarde
  config [--page ID]          Application Paramètres si elle est compilée
  focus-workspace ID          Active le workspace natif si le compositeur le permet
  list-workspaces             Liste les workspaces natifs si le compositeur le permet
  session-manuelle            Ouvre un terminal dans une session Wayland jetable (KWin imbriqué)
  inventory status            Inventaire de l’existant et shells détectés
  inventory confirm-empty     Confirme le vide initial, refusé si un shell est détecté
  safe-mode                   Cascade N1 puis rapport N2 ; la roue figée vient de
                              ISLANSIA_FROZEN_PLEAMAR et ISLANSIA_FROZEN_MAREA
Les commandes install/update/plugins/mods/uninstall refusent tant que leur
transaction et leurs tests ne sont pas implémentés.
EOF
        ;;
    *) fail "commande inconnue ; utilisez --help." ;;
esac
