#!/usr/bin/env bash
# Islansia — commandes non destructives du socle.
set -euo pipefail
IFS=$'\n\t'
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
# pleamar part du dossier des scènes avec un chemin relatif : ses journaux ne portent
# ainsi aucun chemin personnel.
SCENE_DIR="$ROOT/shell"
# Refonte Vitreus (M18) : ISLANSIA_SCENE_FILE sélectionne la scène lancée
# (ex. vitreus-island.plm) — le défaut reste island.plm, l'ancienne interface
# est la solution de repli intégrale. Le stem dérive du suffixe .plm et porte
# socket IPC, records et cible du pont CAVA.
SCENE_FILE=island.plm
SCENE_NAME=${SCENE_FILE%.plm}
STATE_HOME=${XDG_STATE_HOME:-"$HOME/.local/state"}/islansia
PID_FILE="$STATE_HOME/pleamar.pid"
SUPERVISOR_PID_FILE="$STATE_HOME/supervisor.pid"
STOP_FLAG="$STATE_HOME/supervisor.stop"
READY_TIMEOUT_MS=${ISLANSIA_READY_TIMEOUT_MS:-15000}
STOP_GRACE_MS=${ISLANSIA_STOP_GRACE_MS:-5000}
WATCHDOG_ENABLED=${ISLANSIA_WATCHDOG:-0}
RECORD='' RECORD_PID='' RECORD_START='' READY_MS=''
CHILD_PID='' CHILD_START='' CHILD_RECORD=''
# P3-6 : captures à la naissance pour le manifeste (instant mural unix ms,
# binaire vivant /proc/<pid>/exe) et socket IPC attendu de la scène.
CHILD_AT='' CHILD_BIN='' PONT_AT='' PONT_BIN='' TARGET_SOCKET=''
TARGET_DISPLAY='' TARGET_BUS=''
# P2-9 (passe 41) : pont CAVA démarré par launch — record « pid start cible »
# 0600 dans le même dossier d'état que pleamar.pid.
PONT_PID_FILE="$STATE_HOME/pont.pid"
PONT_PID='' PONT_START='' PONT_CIBLE='' PONT_RECORD='' PONT_ARRETE=0
# P3-6 (passe 46) : manifeste d'instance RuntimeInstance ($STATE_HOME/
# instance.json, 0600) — vue GROUPÉE de l'état (pids, instants, binaires,
# scène, socket attendu, référence du pointeur de génération, sortie du pont,
# environnement minimal capturé). Les records pleamar.pid / pont.pid restent
# l'AUTORITÉ des pid ; le manifeste ne fait que les refléter (miroir écrit à
# la même capture) et sert de vue de diagnostic + filet de réconciliation au
# stop. Écrit par le CLI Rust (`islansia instance write`, écriture atomique
# 0600 du noyau) — un échec est un constat, jamais un échec de lancement.
INSTANCE_FILE="$STATE_HOME/instance.json"
MANIFEST_PLEAMAR='' MANIFEST_PONT=''
fail() { printf 'islansia: %s\n' "$1" >&2; exit 2; }
not_ready() { printf 'islansia: %s\n' "$1" >&2; exit 3; }
# M18 (suite) : la sélection par ISLANSIA_SCENE_FILE est validée ICI (après la
# définition de fail) — nom de fichier SIMPLE uniquement, sans séparateur de
# chemin : la scène vit dans SCENE_DIR et le stem porte socket/records/pont.
if [[ -n ${ISLANSIA_SCENE_FILE:-} ]]; then
    if [[ ! $ISLANSIA_SCENE_FILE =~ ^[A-Za-z0-9][A-Za-z0-9._-]*\.plm$ ]]; then
        fail "ISLANSIA_SCENE_FILE invalide: nom de fichier simple attendu (*.plm, sans séparateur de chemin)"
    fi
    SCENE_FILE=$ISLANSIA_SCENE_FILE
    SCENE_NAME=${SCENE_FILE%.plm}
fi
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
# === Passe 41 (Phase 2 P2-9) : pont islansia-cava par le chemin officiel ===
# Cible tmpfs du Color Engine + lien symbolique state → tmpfs : la MÊME
# mécanique que session-manuelle.sh:84-98 (colors.json SORT du disque
# persistant, passe 23). session-manuelle.sh délègue désormais tout le pont
# à launch : la mécanique vit ICI, en un seul endroit. Imprime le chemin de
# sortie du pont ; avertit si le dossier state existe déjà comme dossier
# réel (repli honnête assumé, comme session-manuelle).
preparer_cible_cava() {  # $1 = stem de la scène → chemin colors.json sur stdout
    local stem=$1
    local data_home=${XDG_DATA_HOME:-"$HOME/.local/share"}
    local runtime_base=${XDG_RUNTIME_DIR:-"/run/user/$(id -u)"}
    local cava_runtime=$runtime_base/islansia-cava
    local state_dir=$data_home/pleamar/$stem/state
    mkdir -p -- "$cava_runtime"
    chmod 700 -- "$cava_runtime"
    if [[ ! -e $state_dir && ! -L $state_dir ]]; then
        mkdir -p -- "$(dirname -- "$state_dir")"
        ln -s -- "$cava_runtime" "$state_dir"
    fi
    if [[ ! -L $state_dir ]]; then
        printf 'islansia: %s existe déjà comme dossier réel — tmpfs non appliqué (repli honnête).\n' "$state_dir" >&2
    fi
    printf '%s\n' "$state_dir/colors.json"
}
# Binaire du pont : ISLANSIA_CAVA explicite (honoré même cassé → code 2,
# jamais un repli silencieux derrière une surcharge), puis target/release,
# puis PATH. Codes : 0 trouvé, 1 absent, 2 surcharge explicite cassée.
resoudre_cava() {
    if [[ -n ${ISLANSIA_CAVA:-} ]]; then
        [[ -x $ISLANSIA_CAVA ]] || return 2
        printf '%s\n' "$ISLANSIA_CAVA"
        return 0
    fi
    if [[ -x "$ROOT/target/release/islansia-cava" ]]; then
        printf '%s\n' "$ROOT/target/release/islansia-cava"
        return 0
    fi
    command -v islansia-cava >/dev/null 2>&1 || return 1
    command -v islansia-cava
}
# Le record de pont désigne le même processus : pid + instant de démarrage
# (/proc) suffisent, comme pour le superviseur (pids jamais réutilisés à
# l'aveugle) ; un zombie n'est plus vivant (proc_start_time le refuse).
pont_vivant() {
    [[ $1 =~ ^[0-9]+$ && $2 =~ ^[0-9]+$ ]] || return 1
    running_since "$1" "$2"
}
lire_pont_record() {
    PONT_PID='' PONT_START='' PONT_CIBLE=''
    [[ -f $PONT_PID_FILE ]] || return 1
    local ligne
    { ligne=$(< "$PONT_PID_FILE"); } 2>/dev/null || return 1
    [[ $ligne =~ ^([0-9]+)\ ([0-9]+)\ (.+)$ ]] || return 1
    PONT_PID=${BASH_REMATCH[1]} PONT_START=${BASH_REMATCH[2]} PONT_CIBLE=${BASH_REMATCH[3]}
}
retirer_pont_record_si() {
    local current
    { current=$(< "$PONT_PID_FILE"); } 2>/dev/null || return 0
    if [[ $current == "$1" ]]; then rm -f -- "$PONT_PID_FILE"; fi
}
# === P3-6 (passe 46) : manifeste d'instance RuntimeInstance ===
# Vue brute des identités du manifeste, au format des records (« pid start »),
# via le CLI Rust (UN seul schéma JSON, porté par islansia-core — le bash ne
# parse jamais le JSON). Codes du CLI : 0 manifeste présent (lignes émises),
# 1 manifeste absent (vue vide), 2 manifeste illisible. Un CLI absent ou une
# vue vide : aucun état déduit — les records restent la seule source.
lire_manifeste_pids() {  # MANIFEST_PLEAMAR='pid start' MANIFEST_PONT='pid start' ; 0 si vue lue
    MANIFEST_PLEAMAR='' MANIFEST_PONT=''
    local executable out ligne cle pid start
    executable=$(find_cli) || return 1
    { out=$("$executable" instance pids 2>/dev/null); } || return 1
    while IFS= read -r ligne; do
        cle='' pid='' start=''
        IFS=' ' read -r cle pid start <<< "$ligne" || true
        case $cle in
            pleamar) MANIFEST_PLEAMAR="$pid $start" ;;
            pont)    MANIFEST_PONT="$pid $start" ;;
        esac
    done <<< "$out"
    [[ -n $MANIFEST_PLEAMAR || -n $MANIFEST_PONT ]]
}
# Retrait CONDITIONNEL : le manifeste n'est retiré que s'il décrit encore
# cette identité (même sémantique que remove_record_if) — le manifeste d'un
# autre lanceur, d'une autre instance ou illisible n'est jamais effacé.
retirer_manifeste_si_identite() {
    local identite=$1
    lire_manifeste_pids || return 0
    [[ $MANIFEST_PLEAMAR == "$identite" ]] || return 0
    rm -f -- "$INSTANCE_FILE"
}
# Nettoyage conservateur au launch : un manifeste dont l'île n'est plus
# vivante (identité /proc vérifiée) décrit une instance morte — retiré. Un
# manifeste dont l'île est VIVANTE n'est jamais touché ici (pas d'autorité
# nouvelle au lancement) ; il sera remplacé par l'écriture de cette instance
# après readiness, ou restera honnêtement visible comme « vivante ».
nettoyer_manifeste_perime() {
    lire_manifeste_pids || return 0
    local pid start
    IFS=' ' read -r pid start <<< "$MANIFEST_PLEAMAR" || return 0
    [[ $pid =~ ^[0-9]+$ && $start =~ ^[0-9]+$ ]] || { rm -f -- "$INSTANCE_FILE"; return 0; }
    running_since "$pid" "$start" || rm -f -- "$INSTANCE_FILE"
    return 0
}
# Écriture du manifeste APRÈS la readiness (et le pont) : l'identité est la
# MÊME capture que le record pleamar.pid (pid + instant /proc) ; l'instant
# mural est celui de la naissance (CHILD_AT) ; le binaire est la vérité
# vivante /proc/<pid>/exe quand lisible. Le pont est porté quand CE lanceur
# l'a démarré ou adopté (PONT_* renseignés par demarrer_pont). Best-effort :
# un CLI absent ou en échec est un constat stderr, jamais un échec de launch.
manifester_instance() {
    local executable
    executable=$(find_cli) || {
        printf "islansia: manifeste d'instance non écrit : CLI absente.\n" >&2
        return 0
    }
    local -a args=(
        instance write --launcher launch
        --scene "$SCENE_FILE" --stem "$SCENE_NAME"
        --pleamar-pid "$CHILD_PID" --pleamar-start "$CHILD_START"
        --pleamar-at "${CHILD_AT:-0}" --pleamar-binary "${CHILD_BIN:-pleamar}"
    )
    if [[ -n $TARGET_SOCKET ]]; then args+=(--socket "$TARGET_SOCKET"); fi
    if [[ -n $PONT_PID && -n $PONT_START ]]; then
        args+=(
            --pont-pid "$PONT_PID" --pont-start "$PONT_START"
            --pont-at "${PONT_AT:-0}" --pont-binary "${PONT_BIN:-islansia-cava}"
            --pont-cible "$PONT_CIBLE"
        )
    fi
    if ! "$executable" "${args[@]}" 2>/dev/null; then
        printf "islansia: manifeste d'instance non écrit (état des records inchangé).\n" >&2
    fi
}
# Arrêt du pont : TERM puis KILL après un délai court (2000 ms) ; le record
# n'est retiré que s'il désigne toujours ce pont (jamais celui d'un pont
# plus récent). Sans record : no-op propre. PONT_ARRETE=1 seulement quand un
# pont VIVANT a été terminé (un record périmé retiré n'est pas un arrêt).
arreter_pont() {
    PONT_ARRETE=0
    if ! lire_pont_record; then
        # P3-6 : record absent — le manifeste peut désigner le pont vivant
        # (identité /proc complète vérifiée avant tout signal). Le manifeste
        # n'est PAS réécrit ici : la vue du pont reste celle de son écrivain.
        if lire_manifeste_pids && [[ -n $MANIFEST_PONT ]]; then
            local m_pid m_start
            IFS=' ' read -r m_pid m_start <<< "$MANIFEST_PONT"
            if [[ $m_pid =~ ^[0-9]+$ && $m_start =~ ^[0-9]+$ ]] && pont_vivant "$m_pid" "$m_start"; then
                terminate pont_vivant "$m_pid" "$m_start" 2000 || true
                PONT_ARRETE=1
                printf "islansia: pont réconcilié par le manifeste d'instance (pid %s) arrêté.\n" "$m_pid" >&2
            fi
        fi
        return 0
    fi
    if pont_vivant "$PONT_PID" "$PONT_START"; then
        terminate pont_vivant "$PONT_PID" "$PONT_START" 2000 || true
        PONT_ARRETE=1
    fi
    retirer_pont_record_si "$PONT_PID $PONT_START $PONT_CIBLE"
}
# État du pont pour doctor (stdout JSON — status, lui, reste exact sur stdout
# et rapporte le pont sur stderr : le banc vérifie ses sorties au mot près).
etat_pont_json() {
    if ! lire_pont_record; then
        printf '{"pont":{"recorded":false}}\n'
        return 0
    fi
    local cible=${PONT_CIBLE//\\/\\\\} etat
    cible=${cible//\"/\\\"}
    if pont_vivant "$PONT_PID" "$PONT_START"; then etat=true; else etat=false; fi
    printf '{"pont":{"recorded":true,"running":%s,"pid":%s,"cible":"%s"}}\n' \
        "$etat" "$PONT_PID" "$cible"
}
# Démarrage du pont APRÈS la readiness de pleamar : cible préparée, record
# 0600 « pid start cible », fenêtre de 500 ms pour attraper un refus immédiat
# (exit 6 = pont déjà actif sur la cible, détenu hors de ce lanceur : constat,
# PAS un échec de launch — l'île tourne et les couleurs continuent). Tous les
# constats vont sur stderr : stdout de launch reste exactement {"ready":…}.
# Survie : enfant d'arrière-plan du lanceur, sortie détachée (règle passe 18) ;
# un enfant non-interactif ne reçoit aucun SIGHUP à la mort du lanceur — il
# reste tracé par son record et arrêté par stop ou par le prochain launch.
demarrer_pont() {
    local cava cible code=0 rc=0 attendu=0
    cava=$(resoudre_cava) || rc=$?
    if (( rc != 0 )); then
        if (( rc == 2 )); then
            printf 'islansia: pont cava non lancé : ISLANSIA_CAVA désigne un binaire non exécutable.\n' >&2
        else
            printf 'islansia: pont cava non lancé : binaire islansia-cava absent (compilez crates/islansia-cava).\n' >&2
        fi
        return 0
    fi
    cible=$(preparer_cible_cava "$SCENE_NAME")
    if lire_pont_record && pont_vivant "$PONT_PID" "$PONT_START"; then
        printf 'islansia: pont cava déjà actif (enregistré ici : pid %s, cible %s) — démarrage inutile.\n' \
            "$PONT_PID" "$PONT_CIBLE" >&2
        # P3-6 : le pont ADOPTÉ est porté par le manifeste de cette instance
        # (vue exacte de l'état en marche, binaire vivant quand lisible).
        PONT_AT=$(now_ms)
        PONT_BIN=$(readlink -- "/proc/$PONT_PID/exe" 2>/dev/null) || PONT_BIN="$cava"
        return 0
    fi
    if lire_pont_record; then
        retirer_pont_record_si "$PONT_PID $PONT_START $PONT_CIBLE"
        printf 'islansia: enregistrement de pont périmé retiré sans envoyer de signal.\n' >&2
    fi
    "$cava" --output "$cible" >/dev/null 2>&1 &
    PONT_PID=$!
    PONT_START=$(proc_start_time "$PONT_PID") || PONT_START=''
    PONT_CIBLE=$cible
    PONT_RECORD="$PONT_PID $PONT_START $cible"
    # P3-6 : captures à la naissance (instant mural + binaire vivant).
    PONT_AT=$(now_ms)
    PONT_BIN=$(readlink -- "/proc/$PONT_PID/exe" 2>/dev/null) || PONT_BIN="$cava"
    if [[ -n $PONT_START ]]; then
        (umask 077 && printf '%s\n' "$PONT_RECORD" > "$PONT_PID_FILE.tmp")
        mv -f -- "$PONT_PID_FILE.tmp" "$PONT_PID_FILE"
    fi
    while pont_vivant "$PONT_PID" "$PONT_START" && (( attendu < 500 )); do
        sleep 0.05
        attendu=$(( attendu + 50 ))
    done
    if ! pont_vivant "$PONT_PID" "$PONT_START"; then
        { wait "$PONT_PID"; } 2>/dev/null || code=$?
        retirer_pont_record_si "$PONT_RECORD"
        if (( code == 6 )); then
            printf 'islansia: pont cava déjà actif sur la cible (détenu hors de ce lanceur) — île lancée sans pont propre.\n' >&2
        else
            printf 'islansia: pont cava terminé aussitôt (code %s) — île lancée sans pont.\n' "$code" >&2
        fi
        PONT_PID='' PONT_START='' PONT_CIBLE='' PONT_RECORD='' PONT_AT='' PONT_BIN=''
    fi
}
# === Passe 45 (Phase 3 P3-5) : propriétaire de org.freedesktop.Notifications ===
# Le preneur du nom reste l'amont épinglé (notifications.rs:277-278 —
# AllowReplacement | ReplaceExisting, file d'attente à :285) : le dépôt
# n'AJOUTE que la visibilité et l'orchestration, jamais la prise du nom.
# La vérification est une LECTURE sur le bus concerné (le bus de session de
# ce lanceur — celui auquel pleamar se connectera) par une méthode du
# CONDUCTEUR (org.freedesktop.DBus) : jamais d'appel à l'interface
# notifications, jamais de signal envoyé à un tiers, jamais de kill. Trois
# états au launch : nom LIBRE → proceed ; détenu par NOTRE île (pid du
# record pleamar.pid) ou par une île pleamar de ce dépôt → proceed normal
# (constat) ; détenu par un TIERS → PROCEED quand même (l'île doit tourner)
# avec comportement DÉGRADÉ EXPLICITE — constat sur stderr, marquage
# status/doctor, « île en file » : l'amont attend derrière le tiers
# (notifications.rs:285) et ne lui prend JAMAIS le nom de force.
# Au stop : la restitution est vérifiée en lecture seule — libre ou repassé
# au détenteur suivant (file d'attente amont, mesurée passe 39) — et un
# tiers détenteur à cet instant est un constat clair (ce n'est pas notre
# fuite).
NOTIF_NAME=org.freedesktop.Notifications
NOTIF_PID='' NOTIF_ETAT='' NOTIF_RAISON='' NOTIF_CLASSE=''
NOTIF_OUR_PID='' NOTIF_BASE='' NOTIF_BASE_PID=''
# Propriétaire du nom, LECTURE SEULE : GetConnectionUnixProcessID demandé au
# conducteur du bus (jamais au service notifications). busctl d'abord, gdbus
# en repli ; délai de 5 s pour borner un bus bloqué. Le pid du propriétaire
# est obtenu directement (busctl status donne PID=N, gdbus GetNameOwner le
# nom unique — la forme choisie évite un second aller-retour). Une sentinelle
# GetNameOwner sur le nom du conducteur distingue un nom SANS propriétaire
# (réponse d'erreur variable selon le courtier : « The connection does not
# exist » chez dbus-broker, « no such name » chez dbus-daemon) d'un bus
# INJOIGNABLE — la classification ne dépend d'aucun libellé.
notifications_proprietaire() {
    NOTIF_PID='' NOTIF_ETAT='' NOTIF_RAISON=''
    local busctl_bin gdbus_bin out rc
    busctl_bin=$(command -v busctl 2>/dev/null) || busctl_bin=''
    gdbus_bin=$(command -v gdbus 2>/dev/null) || gdbus_bin=''
    if [[ -z $busctl_bin && -z $gdbus_bin ]]; then
        NOTIF_ETAT=indetermine NOTIF_RAISON='outil de lecture du bus absent (busctl et gdbus)'
        return 0
    fi
    if [[ -n $busctl_bin ]]; then
        out=$(timeout 5 "$busctl_bin" --user call org.freedesktop.DBus /org/freedesktop/DBus \
            org.freedesktop.DBus GetConnectionUnixProcessID s "$NOTIF_NAME" 2>&1) && rc=0 || rc=$?
        if (( rc == 0 )); then
            if [[ $out =~ ^u\ ([0-9]+)$ ]]; then
                NOTIF_PID=${BASH_REMATCH[1]} NOTIF_ETAT=detenu
            else
                NOTIF_ETAT=indetermine NOTIF_RAISON='sortie du bus illisible'
            fi
            return 0
        fi
        if timeout 5 "$busctl_bin" --user call org.freedesktop.DBus /org/freedesktop/DBus \
            org.freedesktop.DBus GetNameOwner s org.freedesktop.DBus >/dev/null 2>&1; then
            NOTIF_ETAT=libre NOTIF_RAISON='nom sans propriétaire (le bus répond)'
        else
            NOTIF_ETAT=indetermine NOTIF_RAISON='bus de session injoignable'
        fi
    else
        out=$(timeout 5 "$gdbus_bin" call --session --dest org.freedesktop.DBus \
            --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.GetConnectionUnixProcessID \
            "$NOTIF_NAME" 2>&1) && rc=0 || rc=$?
        if (( rc == 0 )); then
            if [[ $out =~ \(uint32\ ([0-9]+),\) ]]; then
                NOTIF_PID=${BASH_REMATCH[1]} NOTIF_ETAT=detenu
            else
                NOTIF_ETAT=indetermine NOTIF_RAISON='sortie du bus illisible'
            fi
            return 0
        fi
        if timeout 5 "$gdbus_bin" call --session --dest org.freedesktop.DBus \
            --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.GetNameOwner \
            org.freedesktop.DBus >/dev/null 2>&1; then
            NOTIF_ETAT=libre NOTIF_RAISON='nom sans propriétaire (le bus répond)'
        else
            NOTIF_ETAT=indetermine NOTIF_RAISON='bus de session injoignable'
        fi
    fi
    return 0
}
# L'île visée par ce lanceur — le profil d'instance_alive sans l'instant de
# démarrage (le propriétaire du nom est connu par son pid seul) : même
# dossier de scènes et même scène principale en cmdline.
notifications_profil_ile() {
    [[ $1 =~ ^[0-9]+$ ]] || return 1
    local cwd cmdline
    cwd=$(readlink -- "/proc/$1/cwd" 2>/dev/null) || return 1
    [[ $cwd == "$SCENE_DIR" ]] || return 1
    { cmdline=$(tr '\0' '\n' < "/proc/$1/cmdline"); } 2>/dev/null || return 1
    grep -Fqx -- "$SCENE_FILE" <<< "$cmdline"
}
# Classe du propriétaire : libre | notre_ile (pid du record de ce lanceur) |
# ile_pleamar (pleamar de ce dépôt sur la scène principale, hors de ce
# lanceur) | tiers | indetermine.
notifications_classe() {
    local enregistre=${1:-}
    case $NOTIF_ETAT in
        detenu)
            if [[ -n $enregistre && $NOTIF_PID == "$enregistre" ]]; then
                NOTIF_CLASSE=notre_ile
            elif notifications_profil_ile "$NOTIF_PID"; then
                NOTIF_CLASSE=ile_pleamar
            else
                NOTIF_CLASSE=tiers
            fi ;;
        libre) NOTIF_CLASSE=libre ;;
        *) NOTIF_CLASSE=indetermine ;;
    esac
    return 0
}
# Launch, AVANT de démarrer l'île : constat sur stderr, dans TOUS les états —
# le lancement poursuit toujours (stdout de launch reste exactement
# {"ready":…}). NOTIF_OUR_PID est le pid du record lu avant son retrait.
notifications_constat_avant_island() {
    notifications_proprietaire
    notifications_classe "$NOTIF_OUR_PID"
    case $NOTIF_CLASSE in
        libre)
            printf "islansia: notifications : nom libre sur le bus — l’île prendra %s.\n" "$NOTIF_NAME" >&2 ;;
        notre_ile)
            printf "islansia: notifications : nom déjà détenu par l’île enregistrée (pid %s) — reprise normale.\n" "$NOTIF_PID" >&2 ;;
        ile_pleamar)
            printf "islansia: notifications : nom détenu par une île pleamar de ce dépôt (pid %s, hors de ce lanceur) — reprise normale.\n" "$NOTIF_PID" >&2 ;;
        tiers)
            printf "islansia: notifications détenues par un tiers (pid %s) — île en file : aucune notification ne parviendra à l’île tant que le tiers ne se retire pas ; aucune action ne sera entreprise contre lui.\n" "$NOTIF_PID" >&2 ;;
        indetermine)
            printf "islansia: notifications : propriétaire non vérifiable (%s) — l’île démarre sans constat de propriétaire.\n" "$NOTIF_RAISON" >&2 ;;
    esac
    return 0
}
# status — même lecture, constat sur stderr (le stdout de status reste EXACT,
# contrat banc). $1 = pid de l'île enregistrée vivante ('' sinon).
notifications_constat_etat() {
    notifications_proprietaire
    notifications_classe "$1"
    case $NOTIF_CLASSE in
        libre)
            printf "islansia: notifications : nom libre sur le bus.\n" >&2 ;;
        notre_ile)
            printf "islansia: notifications détenues par l’île enregistrée (pid %s).\n" "$NOTIF_PID" >&2 ;;
        ile_pleamar)
            printf "islansia: notifications détenues par une île pleamar de ce dépôt (pid %s).\n" "$NOTIF_PID" >&2 ;;
        tiers)
            printf "islansia: notifications détenues par un tiers (pid %s) — île en file.\n" "$NOTIF_PID" >&2 ;;
        indetermine)
            printf "islansia: notifications : état indéterminé (%s).\n" "$NOTIF_RAISON" >&2 ;;
    esac
    return 0
}
# doctor — ligne JSON ADDITIVE (patron {"pont":…} de P2-9), codes de sortie
# préservés. $1 = pid de l'île enregistrée vivante ('' sinon).
notifications_etat_json() {
    notifications_proprietaire
    notifications_classe "$1"
    case $NOTIF_CLASSE in
        libre) printf '{"notifications":{"etat":"libre"}}\n' ;;
        notre_ile) printf '{"notifications":{"etat":"detenu_par_ile","pid":%s}}\n' "$NOTIF_PID" ;;
        ile_pleamar|tiers) printf '{"notifications":{"etat":"tiers","pid":%s}}\n' "$NOTIF_PID" ;;
        indetermine) printf '{"notifications":{"etat":"indetermine","raison":"%s"}}\n' "$NOTIF_RAISON" ;;
    esac
    return 0
}
# Stop, AVANT de tuer l'île : qui détient le nom à cet instant (l'état avant
# l'arrêt dit si l'île détenait le nom ou attendait en file).
notifications_constat_avant_arret() {
    NOTIF_BASE='' NOTIF_BASE_PID=''
    notifications_proprietaire
    NOTIF_BASE=$NOTIF_ETAT NOTIF_BASE_PID=$NOTIF_PID
    case $NOTIF_ETAT in
        detenu)
            if [[ $NOTIF_PID == "${1:-}" ]]; then
                printf "islansia: notifications détenues par l’île (pid %s) — restitution attendue à l’arrêt.\n" "$1" >&2
            else
                printf "islansia: notifications détenues par un tiers (pid %s) — l’île était en file.\n" "$NOTIF_PID" >&2
            fi ;;
        libre)
            printf "islansia: notifications : nom libre avant l’arrêt (l’île ne détenait pas le nom).\n" >&2 ;;
        indetermine)
            printf "islansia: notifications : état avant arrêt non vérifiable (%s).\n" "$NOTIF_RAISON" >&2 ;;
    esac
    return 0
}
# Stop, APRÈS la mort de l'île : le nom est LIBRE ou revenu à un autre (la
# file d'attente amont rend le nom à la mort du titulaire — passe 39) ;
# un tiers détenteur à cet instant est un constat clair (ce n'est pas notre
# fuite). Un nom toujours détenu par le pid de l'île arrêtée (réessai inclus)
# est annoncé comme anomalie.
notifications_constat_apres_arret() {
    local pid_island=${1:-}
    notifications_proprietaire
    if [[ $NOTIF_ETAT == detenu && $NOTIF_PID == "$pid_island" ]]; then
        sleep 0.3
        notifications_proprietaire
        if [[ $NOTIF_ETAT == detenu && $NOTIF_PID == "$pid_island" ]]; then
            sleep 0.3
            notifications_proprietaire
        fi
    fi
    case $NOTIF_ETAT in
        detenu)
            if [[ $NOTIF_PID == "$pid_island" ]]; then
                printf "islansia: notifications : le nom apparaît encore détenu par l’île arrêtée (pid %s) — anomalie à inspecter.\n" "$pid_island" >&2
            elif [[ $NOTIF_BASE == detenu && $NOTIF_BASE_PID == "$pid_island" ]]; then
                printf "islansia: notifications restituées : le nom est repassé au détenteur suivant (pid %s) — file d’attente du bus, pas une fuite de l’île.\n" "$NOTIF_PID" >&2
            elif [[ -z $NOTIF_BASE ]]; then
                printf "islansia: notifications : le nom est détenu par un autre détenteur (pid %s) — l’île arrêtée ne le détient plus.\n" "$NOTIF_PID" >&2
            else
                printf "islansia: notifications : le nom est détenu par un tiers (pid %s) — l’île n’a jamais détenu les notifications ; rien n’a fui.\n" "$NOTIF_PID" >&2
            fi ;;
        libre)
            if [[ -n $NOTIF_BASE && $NOTIF_BASE != detenu ]]; then
                printf "islansia: notifications : nom libre après l’arrêt (l’île ne détenait pas le nom).\n" >&2
            else
                printf "islansia: notifications restituées : nom libre sur le bus.\n" >&2
            fi ;;
        indetermine)
            printf "islansia: notifications : restitution non vérifiable (%s).\n" "$NOTIF_RAISON" >&2 ;;
    esac
    return 0
}
# SIGTERM, puis SIGKILL après le délai de grâce ; `check` dit si la cible est toujours la même.
# Le 4ᵉ argument (facultatif) raccourcit le délai : le pont CAVA meurt par signal
# dès son TERM (passe 33) — 2000 ms ne s'appliquent qu'à un pont figé.
terminate() {
    local check=$1 pid=$2 start=$3 grace=${4:-$STOP_GRACE_MS} waited=0 killed=0
    "$check" "$pid" "$start" || return 0
    kill -TERM "$pid" 2>/dev/null || return 0
    while "$check" "$pid" "$start"; do
        if (( waited >= grace + 2000 )); then return 1; fi
        if (( !killed && waited >= grace )); then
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
    # P2-9 : le pont d'abord — jamais une île vivante sans pont pendant la
    # fenêtre d'arrêt.
    arreter_pont
    if [[ -n $CHILD_START ]]; then
        # P3-5 : l'état du nom AVANT la mort de l'île (détenait-elle, ou était-
        # elle en file ?) — la restitution est constatée après coup.
        notifications_constat_avant_arret "$CHILD_PID"
        terminate running_since "$CHILD_PID" "$CHILD_START" || true
    fi
    reap_child || true
    remove_record_if "$CHILD_RECORD"
    # P3-6 : le manifeste de l'instance arrêtée est retiré avec son record
    # (retrait conditionnel — le manifeste d'une autre instance n'est jamais
    # effacé, un manifeste non écrit pour cette tentative ne l'est pas non plus).
    retirer_manifeste_si_identite "$CHILD_PID $CHILD_START"
    if [[ -n $CHILD_START ]]; then
        # P3-5 : restitution du nom vérifiée en lecture seule.
        notifications_constat_apres_arret "$CHILD_PID"
    fi
}
on_launcher_signal() {
    trap - HUP INT TERM
    stop_child
    exit "$1"
}
launch_shell() {
    local pleamar_bin
    pleamar_bin=$(command -v pleamar) || fail "pleamar est absent ; aucune installation automatique ne sera faite."
    [[ -f "$SCENE_DIR/$SCENE_FILE" ]] || fail "scène principale absente."
    [[ $READY_TIMEOUT_MS =~ ^[0-9]+$ && $STOP_GRACE_MS =~ ^[0-9]+$ ]] || fail "délai d’attente invalide."
    install -d -m 700 "$STATE_HOME"
    # P3-6 : socket IPC attendu de la scène (convention amont pleamar :
    # $XDG_RUNTIME_DIR/pleamar/<stem>.sock) — sans XDG_RUNTIME_DIR, aucune
    # attente n'est écrite dans le manifeste.
    TARGET_SOCKET=${XDG_RUNTIME_DIR:+${XDG_RUNTIME_DIR%/}/pleamar/$SCENE_NAME.sock}
    if read_record; then
        if instance_alive "$RECORD_PID" "$RECORD_START"; then
            fail "Islansia est déjà lancé par ce lanceur ; utilisez status ou stop."
        fi
        NOTIF_OUR_PID=$RECORD_PID
        rm -f -- "$PID_FILE"
        printf 'islansia: enregistrement périmé retiré sans envoyer de signal.\n' >&2
    fi
    # P3-6 : un manifeste décrivant une instance MORTE est retiré avant le
    # spawn (un manifeste d'île vivante n'est jamais touché ici — pas
    # d'autorité nouvelle au lancement).
    nettoyer_manifeste_perime
    # Sans adaptateur capable de suspendre les surfaces natives, l’existant ne peut pas être
    # enregistré automatiquement : seul l’utilisateur peut confirmer le vide.
    if [[ ! -e "$STATE_HOME/preexisting.json" ]]; then
        printf '%s\n' "islansia: inventaire de l’existant non enregistré : la roue figée reste interdite tant que le vide n’est pas confirmé (islansia.sh inventory status)." >&2
    fi
    check_no_shell_conflict
    (cd -- "$SCENE_DIR" && pleamar --check "$SCENE_FILE" >/dev/null) \
        || fail "scène refusée par le vérificateur pleamar."
    # P3-5 : le propriétaire du nom notifications est vérifié AVANT de démarrer
    # l'île (lecture seule) — constat sur stderr, le lancement poursuit dans
    # tous les états.
    notifications_constat_avant_island
    local t0 status=0
    t0=$(now_ms)
    (cd -- "$SCENE_DIR" && exec pleamar --scene "$SCENE_FILE" --no-hud) &
    CHILD_PID=$!
    CHILD_START=$(proc_start_time "$CHILD_PID") || CHILD_START=''
    CHILD_RECORD="$CHILD_PID $CHILD_START"
    # P3-6 : captures à la naissance (instant mural unix ms, binaire vivant).
    CHILD_AT=$(now_ms)
    CHILD_BIN=$(readlink -- "/proc/$CHILD_PID/exe" 2>/dev/null) || CHILD_BIN="$pleamar_bin"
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
    # P2-9 : le pont démarre APRÈS la readiness — prêt annoncé une fois le
    # pont tranché (record posé ou constat sur stderr).
    demarrer_pont
    # P3-6 : le manifeste d'instance est écrit APRÈS la readiness et le pont
    # (vue exacte de l'état en marche) — best-effort, jamais bloquant.
    manifester_instance
    printf '{"ready":true,"readiness_ms":%s}\n' "$READY_MS"
    reap_child || status=$?
    # L'île s'est arrêtée d'elle-même : le pont ne survit pas à son lanceur.
    # P3-5 : constat du nom après coup — l'état avant l'arrêt n'est pas
    # mesurable (mort spontanée, hors de tout stop), les constats neutres
    # s'appliquent.
    notifications_constat_apres_arret "$CHILD_PID"
    arreter_pont
    remove_record_if "$CHILD_RECORD"
    retirer_manifeste_si_identite "$CHILD_PID $CHILD_START"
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
# Un superviseur vivant est identifié par son enregistrement PID (pid + instant
# de démarrage de /proc) : jamais par un motif de nom — pkill -f tuerait ce
# shell appelant.
superviseur_vivant() {
    local record pid start
    { record=$(< "$SUPERVISOR_PID_FILE"); } 2>/dev/null || return 1
    [[ $record =~ ^([0-9]+)\ ([0-9]+)$ ]] || return 1
    pid=${BASH_REMATCH[1]} start=${BASH_REMATCH[2]}
    running_since "$pid" "$start"
}
# Après le drapeau d'arrêt : le superviseur arrête son instance (ou le shell de
# reprise N1) sans relancer et sort. Il est attendu jusqu'à sa sortie ; TERM
# puis KILL par PID connu en dernier recours s'il est bloqué.
attendre_superviseur() {
    local record pid start waited=0
    { record=$(< "$SUPERVISOR_PID_FILE"); } 2>/dev/null || return 0
    [[ $record =~ ^([0-9]+)\ ([0-9]+)$ ]] || return 0
    pid=${BASH_REMATCH[1]} start=${BASH_REMATCH[2]}
    while running_since "$pid" "$start"; do
        if (( waited >= STOP_GRACE_MS + 2000 )); then
            kill -TERM "$pid" 2>/dev/null || true
            sleep 0.2
            if running_since "$pid" "$start"; then
                kill -KILL "$pid" 2>/dev/null || true
            fi
            break
        fi
        sleep 0.05
        waited=$(( waited + 50 ))
    done
    if [[ $(< "$SUPERVISOR_PID_FILE") == "$record" ]]; then rm -f -- "$SUPERVISOR_PID_FILE"; fi
}
# Arrêt explicite : l'instance ET le superviseur. Le drapeau est posé d'abord —
# le superviseur le vérifie avant chaque relance, plus aucune relance ne peut
# partir ensuite — puis l'instance enregistrée est terminée, et le superviseur
# (réveillé par le drapeau ou par la mort de son enfant) est attendu jusqu'à sa
# sortie. Sans superviseur, le comportement du stop simple est préservé.
stop_islansia() {
    install -d -m 700 "$STATE_HOME"
    (umask 077 && : > "$STOP_FLAG")
    local superviseur=0
    if superviseur_vivant; then superviseur=1; fi
    # P2-9 : le pont d'abord (le drapeau est déjà posé : aucune relance ne
    # peut partir) — puis l'instance.
    arreter_pont
    if ! read_record; then
        # P3-6 : réconciliation — le record manque mais le manifeste peut
        # désigner l'île vivante (identité /proc complète : instant + profil
        # cwd/cmdline d'instance_alive, vérifiés AVANT tout signal). Le
        # manifeste ne crée jamais une autorité nouvelle : un manifeste
        # absent, illisible ou périmé laisse le comportement des records
        # seuls EXACTEMENT inchangé.
        if reconcilier_ile_par_manifeste; then
            attendre_superviseur
            rm -f -- "$STOP_FLAG"
            printf '{"stopped":true}\n'
            return 0
        fi
        attendre_superviseur
        rm -f -- "$STOP_FLAG"
        if (( superviseur )); then
            printf '{"stopped":false,"supervisor_stopped":true}\n'
            return 0
        fi
        if (( PONT_ARRETE )); then
            printf '{"stopped":false,"pont_stopped":true}\n'
            return 0
        fi
        fail "aucune instance enregistrée par ce lanceur."
    fi
    if ! instance_alive "$RECORD_PID" "$RECORD_START"; then
        rm -f -- "$PID_FILE"
        # P3-6 : un manifeste décrivant la même identité morte est retiré
        # avec son record (retrait conditionnel — identité comparée).
        retirer_manifeste_si_identite "$RECORD_PID $RECORD_START"
        attendre_superviseur
        rm -f -- "$STOP_FLAG"
        printf '{"stopped":false,"stale_record_removed":true}\n'
        return 0
    fi
    # P3-5 : l'état du nom AVANT la mort de l'île (détenait-elle, ou était-elle
    # en file ?) — la restitution est constatée après coup.
    notifications_constat_avant_arret "$RECORD_PID"
    terminate instance_alive "$RECORD_PID" "$RECORD_START" \
        || fail "l’instance enregistrée ne s’est pas arrêtée ; enregistrement conservé."
    remove_record_if "$RECORD"
    # P3-6 : le manifeste de l'instance arrêtée est retiré avec son record.
    retirer_manifeste_si_identite "$RECORD_PID $RECORD_START"
    # P3-5 : restitution du nom vérifiée en lecture seule — libre ou repassé
    # au détenteur suivant ; un tiers détenteur est un constat clair.
    notifications_constat_apres_arret "$RECORD_PID"
    attendre_superviseur
    rm -f -- "$STOP_FLAG"
    printf '{"stopped":true}\n'
}
# Réconciliation du stop par le manifeste (P3-6) : l'île désignée est arrêtée
# seulement si son identité /proc complète correspond (pid + instant de
# démarrage + profil instance_alive). Rend 0 si une île a été arrêtée.
reconcilier_ile_par_manifeste() {
    lire_manifeste_pids || return 1
    local pid start
    IFS=' ' read -r pid start <<< "$MANIFEST_PLEAMAR" || return 1
    [[ $pid =~ ^[0-9]+$ && $start =~ ^[0-9]+$ ]] || return 1
    instance_alive "$pid" "$start" || return 1
    printf "islansia: instance réconciliée par le manifeste d'instance (pid %s, record absent).\n" "$pid" >&2
    # P3-5 : mêmes constats que le chemin du record.
    notifications_constat_avant_arret "$pid"
    terminate instance_alive "$pid" "$start" \
        || fail "l’instance réconciliée par le manifeste ne s’est pas arrêtée ; manifeste conservé."
    notifications_constat_apres_arret "$pid"
    retirer_manifeste_si_identite "$pid $start"
    return 0
}
status_shell() {
    if read_record && instance_alive "$RECORD_PID" "$RECORD_START"; then
        printf '{"recorded_running":true}\n'
    else
        printf '{"recorded_running":false}\n'
    fi
    # P2-9 : état du pont sur STDERR — le stdout de status reste EXACT
    # (contrat vérifié au mot près par le banc : A1b/A1k/A3c/A5/A5d).
    if lire_pont_record; then
        if pont_vivant "$PONT_PID" "$PONT_START"; then
            printf 'islansia: pont enregistré : pid %s vivant, cible %s\n' "$PONT_PID" "$PONT_CIBLE" >&2
        else
            printf 'islansia: pont enregistré périmé : pid %s absent, cible %s\n' "$PONT_PID" "$PONT_CIBLE" >&2
        fi
    fi
    # P3-5 : état du propriétaire notifications sur STDERR (lecture seule) —
    # même contrat de stdout.
    if instance_alive "$RECORD_PID" "$RECORD_START"; then
        notifications_constat_etat "$RECORD_PID"
    else
        notifications_constat_etat ''
    fi
    # P3-6 : vue groupée du manifeste d'instance sur STDERR (le stdout de
    # status reste EXACT — contrat banc). La vivacité est vérifiée ici même
    # contre /proc : le manifeste n'est jamais cru sur parole.
    if lire_manifeste_pids; then
        local m_pid m_start m_etat ligne_instance
        IFS=' ' read -r m_pid m_start <<< "$MANIFEST_PLEAMAR" || return 0
        if [[ $m_pid =~ ^[0-9]+$ && $m_start =~ ^[0-9]+$ ]] && running_since "$m_pid" "$m_start"; then
            m_etat=vivante
        else
            m_etat=périmée
        fi
        ligne_instance="île pid $m_pid ($m_etat)"
        if [[ -n $MANIFEST_PONT ]]; then
            local p_pid p_start p_etat
            IFS=' ' read -r p_pid p_start <<< "$MANIFEST_PONT"
            if [[ $p_pid =~ ^[0-9]+$ && $p_start =~ ^[0-9]+$ ]] && pont_vivant "$p_pid" "$p_start"; then
                p_etat=vivant
            else
                p_etat=périmé
            fi
            ligne_instance+=", pont pid $p_pid ($p_etat)"
        fi
        printf "islansia: manifeste d'instance : %s.\n" "$ligne_instance" >&2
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
# Supervision (ISLANSIA_WATCHDOG=1) : le lanceur délègue TOUT à la CLI Rust
# (« islansia supervise ») — une seule machine N0/N1/N2 (RecoveryMachine) y
# détient le backoff, la fenêtre de crashs, la cascade N1→N2, la readiness
# après chaque relance et l'arrêt explicite par drapeau. Le bash ne réimplémente
# rien : ni bc, ni horodatage, ni niveaux.
# P2-9 : la voie supervisée ne démarre PAS le pont — la readiness y est gérée
# côté Rust après exec, jamais côté bash ; un record de pont laissé par un
# launch précédent reste réconcilié par stop/status/doctor.
launch_watchdog() {
    [[ -f "$SCENE_DIR/$SCENE_FILE" ]] || fail "scène principale absente."
    install -d -m 700 "$STATE_HOME"
    if read_record; then
        if instance_alive "$RECORD_PID" "$RECORD_START"; then
            fail "Islansia est déjà lancé par ce lanceur ; utilisez status ou stop."
        fi
        NOTIF_OUR_PID=$RECORD_PID
        rm -f -- "$PID_FILE"
        printf 'islansia: enregistrement périmé retiré sans envoyer de signal.\n' >&2
    fi
    rm -f -- "$STOP_FLAG"
    # P3-6 : un manifeste décrivant une instance MORTE est retiré avant la
    # délégation (l'écriture de la voie supervisée le remplacera de toute
    # façon après readiness ; le nettoyage couvre les échecs avant spawn).
    nettoyer_manifeste_perime
    if [[ ! -e "$STATE_HOME/preexisting.json" ]]; then
        printf '%s\n' "islansia: inventaire de l’existant non enregistré : la roue figée reste interdite tant que le vide n’est pas confirmé (islansia.sh inventory status)." >&2
    fi
    check_no_shell_conflict
    (cd -- "$SCENE_DIR" && pleamar --check "$SCENE_FILE" >/dev/null) \
        || fail "scène refusée par le vérificateur pleamar."
    # P3-5 : même vérification AVANT de déléguer à la voie supervisée — la
    # relance par le superviseur (Rust) suit quelques instants plus tard ;
    # l'intervalle est documenté comme limite (fenêtre TOCTOU plus large).
    notifications_constat_avant_island
    local executable
    executable=$(find_cli) || fail "CLI Rust absente ; compilez d’abord le workspace."
    exec "$executable" supervise --scene-dir "$SCENE_DIR" --scene "$SCENE_FILE"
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
# === Passe 40 (Phase 2 P2-8) : doctor vérifie RÉELLEMENT la version pleamar ===
# `accepted_only_after_version_verification` n'était qu'une affirmation : le
# doctor ne comparait rien (feuille de route l.1006 — contraire à §20.1 r.4 :
# la promesse dépasse le code). Doctor reste un diagnostic LECTURE SEULE :
# `pleamar --version` ne change aucun état ; la lecture du lock est passive.
#   match        → accepted_only_after_version_verification, valeurs verbatim
#                  (exit 0) — l'acceptation n'est annoncée qu'APRÈS une
#                  comparaison effective et réussie
#   mismatch     → refused_version_mismatch, valeurs verbatim (exit 2 : refus,
#                  même famille que fail ; décision documentée passe 40)
#   indéterminé  → version_verification_indeterminate + raison (exit 2 : refus
#                  fail-closed — jamais « vérifié » sans comparaison)
#   binaire absent → not_validated_pleamar_absent (exit 0, inchangé : constat)
# Limites : le COMMIT épinglé n'est pas comparable (la sortie réelle de
# --version est « pleamar 0.4.31 · language 0.4 », sans commit) ;
# language_version est comparée quand les DEUX sources la déclarent.
# Précédent de lecture du lock : session_jetable.sh:609-611.
versions_lock_champ() {  # $1 = section, $2 = champ → valeur ; return 1 si absent
    local section=$1 champ=$2 valeur
    [[ -f $ROOT/versions.lock ]] || return 1
    valeur=$(sed -n "/^\\[$section\\]/,/^\\[/s/^$champ = \"\\(.*\\)\"$/\\1/p" "$ROOT/versions.lock")
    [[ -n $valeur ]] || return 1
    printf '%s\n' "$valeur"
}
version_declaree_pleamar() {  # $1 = binaire → PLEAMAR_RT / PLEAMAR_LANG globaux
    local out
    out=$(timeout 5 "$1" --version 2>/dev/null) || return 1
    [[ $out =~ ^pleamar[[:space:]]+([0-9]+\.[0-9]+\.[0-9]+) ]] || return 1
    PLEAMAR_RT=${BASH_REMATCH[1]}
    PLEAMAR_LANG=''
    if [[ $out =~ language[[:space:]]+([0-9]+\.[0-9]+) ]]; then
        PLEAMAR_LANG=${BASH_REMATCH[1]}
    fi
}
doctor_version_pleamar() {  # $1 = binaire résolu par `command -v pleamar`
    local rt_attendu lang_attendu
    rt_attendu=$(versions_lock_champ pleamar runtime_version) || {
        printf '{"scene_syntax":"version_verification_indeterminate","reason":"versions.lock absent ou runtime_version illisible"}\n'
        return 2
    }
    lang_attendu=$(versions_lock_champ pleamar language_version) || lang_attendu=''
    version_declaree_pleamar "$1" || {
        printf '{"scene_syntax":"version_verification_indeterminate","reason":"pleamar --version non conforme ou sans réponse (délai 5 s)"}\n'
        return 2
    }
    if [[ $PLEAMAR_RT != "$rt_attendu" || -n $PLEAMAR_LANG && -n $lang_attendu && $PLEAMAR_LANG != "$lang_attendu" ]]; then
        printf '{"scene_syntax":"refused_version_mismatch","version_found":"%s","version_expected":"%s"' \
            "$PLEAMAR_RT" "$rt_attendu"
        if [[ -n $PLEAMAR_LANG && -n $lang_attendu ]]; then
            printf ',"language_found":"%s","language_expected":"%s"' "$PLEAMAR_LANG" "$lang_attendu"
        fi
        printf '}\n'
        return 2
    fi
    printf '{"scene_syntax":"accepted_only_after_version_verification","version_found":"%s","version_expected":"%s"' \
        "$PLEAMAR_RT" "$rt_attendu"
    if [[ -n $PLEAMAR_LANG && -n $lang_attendu ]]; then
        printf ',"language_found":"%s","language_expected":"%s"' "$PLEAMAR_LANG" "$lang_attendu"
    else
        printf ',"language_version_compared":false'
    fi
    printf '}\n'
}
# doctor — ligne JSON ADDITIVE de l'état du manifeste d'instance (patron
# {"pont":…} de P2-9), insérée AVANT la ligne notifications (qui reste la
# dernière, passe 45). Vivacité vérifiée ici même contre /proc : le
# manifeste n'est jamais cru sur parole. Aucune valeur privée n'y entre
# (ni socket, ni environnement, ni chemin — même règle que la détection).
etat_instance_json() {
    if ! lire_manifeste_pids; then
        printf '{"instance":{"recorded":false}}\n'
        return 0
    fi
    local m_pid m_start ile_vivant pont_json=''
    IFS=' ' read -r m_pid m_start <<< "$MANIFEST_PLEAMAR" || { printf '{"instance":{"recorded":false}}\n'; return 0; }
    if [[ $m_pid =~ ^[0-9]+$ && $m_start =~ ^[0-9]+$ ]] && running_since "$m_pid" "$m_start"; then
        ile_vivant=true
    else
        ile_vivant=false
    fi
    if [[ -n $MANIFEST_PONT ]]; then
        local p_pid p_start p_vivant
        IFS=' ' read -r p_pid p_start <<< "$MANIFEST_PONT"
        if [[ $p_pid =~ ^[0-9]+$ && $p_start =~ ^[0-9]+$ ]] && pont_vivant "$p_pid" "$p_start"; then
            p_vivant=true
        else
            p_vivant=false
        fi
        pont_json=",\"pont\":{\"pid\":$p_pid,\"running\":$p_vivant}"
    else
        pont_json=',"pont":{"recorded":false}'
    fi
    printf '{"instance":{"recorded":true,"ile":{"pid":%s,"running":%s}%s}}\n' \
        "$m_pid" "$ile_vivant" "$pont_json"
}
case ${1:-help} in
    launch) [[ $# -eq 1 ]] || fail "usage : islansia.sh launch"; launch "$@" ;;
    stop) [[ $# -eq 1 ]] || fail "usage : islansia.sh stop"; stop_islansia ;;
    status) status_shell ;;
    detect|capabilities) cli detect ;;
    default-config) cli default-config ;;
    check-config) [[ $# -eq 2 ]] || fail "usage : islansia.sh check-config FICHIER"; cli check-config "$2" ;;
    doctor)
        cli doctor
        # P2-9 : l'état du pont est annoncé en dernière ligne JSON, sans
        # toucher aux sorties existantes ; le code de sortie de la
        # vérification de version est préservé (0 match, 2 refus).
        doctor_code=0
        if binaire_pleamar=$(command -v pleamar 2>/dev/null); then
            (cd -- "$SCENE_DIR" && pleamar --check "$SCENE_FILE" >/dev/null)
            doctor_version_pleamar "$binaire_pleamar" || doctor_code=$?
        else
            printf '{"scene_syntax":"not_validated_pleamar_absent"}\n'
        fi
        etat_pont_json
        # P3-6 : état du manifeste d'instance en ligne JSON additive (patron
        # {"pont":…}) — la ligne notifications de la passe 45 reste dernière.
        etat_instance_json
        # P3-5 : l'état du propriétaire notifications en DERNIÈRE ligne JSON
        # additive — les codes de sortie de la vérification de version sont
        # préservés.
        read_record || true
        if instance_alive "$RECORD_PID" "$RECORD_START"; then
            notifications_etat_json "$RECORD_PID"
        else
            notifications_etat_json ''
        fi
        exit "$doctor_code"
        ;;
    focus-workspace)
        [[ $# -eq 2 ]] || fail "usage : islansia.sh focus-workspace ID"
        cli focus-workspace "$2"
        ;;
    list-workspaces) cli list-workspaces ;;
    session-manuelle) "$ROOT/scripts/session-manuelle.sh" ;;
    debug-report) cli debug-report ;;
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
                               « prêt » annoncé après réponse IPC et première image.
                               launch démarre aussi le pont CAVA (islansia-cava) après
                               la readiness — cible tmpfs + lien state, record pont.pid
                               0600 ; un pont déjà actif sur la cible est un constat, pas
                               un échec ; stop arrête le pont AVANT l'instance ;
                               status/doctor rapportent l'état du pont enregistré.
                               launch écrit aussi le manifeste d'instance (instance.json
                               0600 : vue groupée des pids, instants, binaires, scène,
                               socket attendu, génération, sortie du pont et
                               environnement de session non-secret) ; stop le retire avec
                               l'instance et peut réconcilier une île dont le record a
                               disparu ; status/doctor l'affichent.
                               Le propriétaire de org.freedesktop.Notifications est
                               vérifié en LECTURE SEULE avant le démarrage (libre /
                               notre île / tiers — constat sur stderr, « île en file »
                               et comportement dégradé explicite si un tiers détient ;
                               jamais d'action contre lui) et la restitution est
                               vérifiée au stop ; status et doctor rapportent l'état.
                               Avec ISLANSIA_WATCHDOG=1, launch délègue la supervision à
                               la CLI Rust (islansia supervise : machine N0/N1/N2 unique,
                               readiness après chaque relance) et stop arrête l'instance
                               ET le superviseur ; la voie supervisée ne démarre pas le
                               pont.
  detect | capabilities       Rapport de capacités sans identifiants privés
  doctor                      Diagnostic adaptateur + syntaxe de scène (lecture seule)
  debug-report                Rapport de diagnostic filtré : markdown sur stdout,
                              copie 0600 dans l'état, aucun presse-papier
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
