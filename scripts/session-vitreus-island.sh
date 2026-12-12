#!/usr/bin/env bash
# session-vitreus-island.sh — sessions temporaires de TEST de la refonte Vitreus
# (île `vitreus-island.plm` livrée sur la copie ~/Téléchargements/Islansia-vitreus-ui).
#
# PRINCIPE : le VRAI cycle `islansia.sh launch/stop` sur un DÉPÔT JETABLE copié
# par session (islansia.sh + versions.lock + shell/ complet + binaire du pont),
# la scène sélectionnée par ISLANSIA_SCENE_FILE. Rien n'est installé dans le
# système : la session réelle, l'île réelle et la copie du dépôt ne sont JAMAIS
# contactées —
#   - KWin virtuel dédié par session (--socket vit-<n>), invisible ;
#   - bus D-Bus PRIVÉ (dbus-daemon à config custom, servicedir vide — aucune
#     activation système, mécanique passe 51) ;
#   - HOME, XDG_* et XDG_RUNTIME_DIR sandboxés sous /tmp (chemin ASCII :
#     dbus-daemon refuse une adresse unix:path portant des octets non-ASCII) ;
#   - pont islansia-cava RÉEL alimenté par un faux cava (ISLANSIA_CAVA_PROGRAM,
#     surcharge officielle — trames ascii espacées ≥ 100 ms, throttle du pont) ;
#   - app Paramètres = STUB (le spawn est prouvé au journal ; une vraie fenêtre
#     s'ouvrirait sur l'écran virtuel invisible).
#
# Test = IPC + notifications + captures + journaux (l'écran virtuel est
# invisible) : dire / notifier / capture / journal. Pour du visuel réel, c'est
# le banc d'intégration et la session réelle qui font foi, pas ce script.
#
# usage :
#   session-vitreus-island.sh lancer <n> [scène.plm] [--visible]
#                                                      # n = 1..10 ; défaut vitreus-island.plm
#                                                      # (toute *.plm de shell/ de la copie :
#                                                      #  island.plm = A/B avec l'ancienne UI)
#                                                      # --visible : affichage DIRECT sur ta
#                                                      # session réelle (Wayland + bus réels,
#                                                      # disque sandboxé ; shells réels suspendus
#                                                      # pendant la session, réveillés à l'arrêt ;
#                                                      # une seule à la fois)
#   session-vitreus-island.sh dire <n> "<commande>"    # --say dans la session (get / describe / press / emit)
#   session-vitreus-island.sh notifier <n> "<titre>" ["<corps>"]
#   session-vitreus-island.sh capture <n> [nom]        # spectacle → captures/<nom>.png
#   session-vitreus-island.sh journal <n> [fichier]    # launch.out|launch.err|kwin.log|spawn-settings.log
#   session-vitreus-island.sh etat <n>
#   session-vitreus-island.sh liste
#   session-vitreus-island.sh arreter <n>
#   session-vitreus-island.sh arreter-tout
set -u

REPO=${ISLANSIA_VITREUS_UI:-/home/a2er7y/Téléchargements/Islansia-vitreus-ui}
PLEAMAR=${ISLANSIA_PLEAMAR:-/home/a2er7y/Téléchargements/Islansia-amont/pleamar/target/release/pleamar}
BANC=${ISLANSIA_ISLAND_BANC:-/tmp/islansia-vitreus-island/sessions}
MAX_SESSIONS=10

fail() { printf 'session-vitreus-island: %s\n' "$1" >&2; exit 2; }

# Le script ne doit JAMAIS tourner en root : les sandbox /tmp appartiendraient
# à root, l'arrêt par identité /proc et les records seraient faussés.
(( EUID == 0 )) && fail "à lancer comme UTILISATEUR, jamais avec sudo — rien à installer dans le système, tout vit sous /tmp et dans ce dossier"

[[ -x $PLEAMAR ]] || fail "pleamar épinglé introuvable : $PLEAMAR"
[[ -d $REPO ]] || fail "copie du dépôt absente : $REPO"
[[ -f $REPO/islansia.sh ]] || fail "islansia.sh absent de la copie : $REPO"

# --- primitives --------------------------------------------------------------

instant() { # instant de démarrage d'un pid (champ 22 de /proc), X s'il n'existe plus
    local stat
    { stat=$(< "/proc/$1/stat"); } 2>/dev/null || { printf 'X\n'; return 0; }
    stat=${stat##*) }
    local -a champs
    read -r -a champs <<< "$stat"
    printf '%s\n' "${champs[19]}"
}
vivant() { # <pid> <instant> : le processus existe ET porte cet instant
    [[ $(instant "$1") == "$2" ]]
}
attendre() { # attendre <limite_ms> <condition…> — réessayé à chaque tour
    local limite
    limite=$(( $(date +%s%3N) + $1 ))
    shift
    until eval "$*"; do
        (( $(date +%s%3N) < limite )) || return 1
        sleep 0.1
    done
}

# --- état d'une session ------------------------------------------------------
# Registre $T/pids : lignes « nom pid instant » (dbus, kwin, launch-bash).
# L'AUTORITÉ de l'île et du pont = records pleamar.pid / pont.pid écrits par
# launch dans $XDG_STATE_HOME/islansia/ (identité /proc complète à la lecture).

T='' STEM='' ENV_FICHIER='' PIDS_FICHIER=''

charger_session() { # charger_session <n> — exige une session déjà amorcée
    if [[ ! ${1:-} =~ ^[0-9]+$ ]] || [[ ${#1} -gt 3 ]] \
        || ! (( 1 <= 10#$1 && 10#$1 <= MAX_SESSIONS )); then
        fail "n doit être un numéro de 1 à $MAX_SESSIONS"
    fi
    T=$BANC/session-$1
    ENV_FICHIER=$T/env
    PIDS_FICHIER=$T/pids
    [[ -f $ENV_FICHIER ]] || fail "session $1 inexistante — lance-la d'abord : session-vitreus-island.sh lancer $1"
}
env_session() { # charge l'environnement de la session dans le shell courant
    # shellcheck disable=SC1090
    source "$ENV_FICHIER"
}
ligne_registre() { grep "^$1 " "$PIDS_FICHIER" 2>/dev/null | tail -n 1; }
reste_vivant() { # réimprime les entrées encore vivantes du registre
    [[ -f $PIDS_FICHIER ]] || return 0
    local nom pid insta
    while read -r nom pid insta; do
        [[ -n ${nom:-} ]] || continue
        vivant "$pid" "$insta" && printf '%s %s %s\n' "$nom" "$pid" "$insta"
    done < "$PIDS_FICHIER" 2>/dev/null
}
enregistrer() { # enregistrer <nom> <pid> — l'instant est capturé à l'écriture
    printf '%s %s %s\n' "$1" "$2" "$(instant "$2")" >> "$PIDS_FICHIER"
}
ile_vivante() { # record pleamar.pid + identité /proc (cwd = shell du dépôt jetable, cmdline = scène)
    local f=$T/state/islansia/pleamar.pid pid cwd cmd
    [[ -f $f ]] || return 1
    pid=$(awk '{print $1}' "$f")
    [[ $pid =~ ^[0-9]+$ ]] || return 1
    [[ $(instant "$pid") == X ]] && return 1
    cwd=$(readlink "/proc/$pid/cwd" 2>/dev/null)
    cmd=$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null)
    [[ $cwd == "$ISLAND_DEPOT/shell" && $cmd == *"$ISLAND_SCENE_FILE"* ]]
}
pont_vivant() {
    local f=$T/state/islansia/pont.pid pid
    [[ -f $f ]] || return 1
    pid=$(awk '{print $1}' "$f")
    [[ $pid =~ ^[0-9]+$ ]] && [[ $(instant "$pid") != X ]]
}
registre_vide() { [[ -z $(reste_vivant) ]]; }
arrester_registre() { # TERM → attente bornée → KILL, identité vérifiée à chaque pas.
    # Ordre : launch-bash (ses traps nettoient l'île si le stop a échoué)
    # AVANT kwin AVANT le bus (l'île meurt avant la fin de son bus).
    [[ -f $PIDS_FICHIER ]] || return 0
    local nom n p
    for nom in launch-bash kwin dbus; do
        while read -r n p _; do
            [[ $n == "$nom" ]] && kill -TERM "$p" 2>/dev/null
        done < <(reste_vivant)
    done
    attendre 6000 registre_vide || true
    while read -r n p _; do
        kill -KILL "$p" 2>/dev/null
    done < <(reste_vivant)
}

# --- lancer -------------------------------------------------------------------

cmd_lancer() {
    local n scene stem visible=0 a
    local -a args=()
    for a in "$@"; do
        if [[ $a == --visible ]]; then visible=1
        elif [[ $a == -* ]]; then fail "option inconnue : $a (--visible seul supporté)"
        else args+=("$a"); fi
    done
    set -- ${args[@]+"${args[@]}"}
    [[ $# -ge 1 ]] || fail "usage : session-vitreus-island.sh lancer <n> [scène.plm] [--visible]"
    n=$1; scene=${2:-vitreus-island.plm}
    if [[ ! $n =~ ^[0-9]+$ ]] || [[ ${#n} -gt 3 ]] \
        || ! (( 1 <= 10#$n && 10#$n <= MAX_SESSIONS )); then
        fail "n doit être un numéro de 1 à $MAX_SESSIONS"
    fi
    # Même validation qu'islansia.sh (M18) : nom de fichier simple, sans séparateur.
    [[ $scene =~ ^[A-Za-z0-9][A-Za-z0-9._-]*\.plm$ ]] || fail "scène invalide : $scene (nom simple *.plm attendu)"
    [[ -f $REPO/shell/$scene ]] || fail "scène absente de la copie : $REPO/shell/$scene"
    stem=${scene%.plm}

    T=$BANC/session-$n STEM=$stem
    ENV_FICHIER=$T/env PIDS_FICHIER=$T/pids
    mkdir -p "$T" || fail "impossible de créer $T"
    local verrou=$T/lancement
    mkdir "$verrou" 2>/dev/null || fail "lancement de la session $n déjà en cours"

    # Une session déjà lancée = île vivante (record) OU processus du registre vivant.
    if ( env_session && ile_vivante ) 2>/dev/null || [[ -n $(reste_vivant) ]]; then
        rmdir "$verrou" 2>/dev/null
        fail "session $n déjà lancée — « arreter $n » d'abord"
    fi

    : > "$PIDS_FICHIER"
    mkdir -p "$T"/{journal,runtime,home,config,data,state,cache,tmp,services,bin,captures} \
        "$T/depot/shell" "$T/depot/target/release"
    chmod 700 "$T/runtime"

    # Dépôt jetable de la session : islansia.sh + versions.lock + TOUT shell/
    # (un fixture sélectif casse le test de repli island : « scène principale
    # absente » sans bug produit) + binaire du pont au chemin relatif attendu.
    cp -- "$REPO/islansia.sh" "$T/depot/islansia.sh"
    cp -- "$REPO/versions.lock" "$T/depot/versions.lock" 2>/dev/null || true
    cp -a "$REPO/shell/." "$T/depot/shell/"
    if (( visible )); then
        # VISIBLE : PAS de pont ni de faux cava — rien ne « joue » dans ce test,
        # l'île s'affiche au silence (verre sombre, spectre éteint) au lieu de
        # pulser des couleurs synthétiques qui n'existent pas chez toi.
        # Le dépôt jetable est réutilisé entre deux lancer : le pont copié par
        # une session précédente DOIT être retiré explicitement (fichier précis).
        rm -f -- "$T/depot/target/release/islansia-cava" "$T/fake_cava.sh"
        echo "INFO : mode visible — pont CAVA volontairement absent (île au silence)"
    elif [[ -x $REPO/crates/islansia-cava/target/release/islansia-cava ]]; then
        cp "$REPO/crates/islansia-cava/target/release/islansia-cava" "$T/depot/target/release/"
    else
        echo "INFO : pont islansia-cava absent de la copie — launch continuera sans pont (couleurs muettes)"
    fi

    # Binaires du PATH de session : pleamar épinglé + STUB settings + gdbus.
    ln -sf "$(readlink -f -- "$PLEAMAR")" "$T/bin/pleamar"
    cat > "$T/bin/islansia-settings" <<'EOF'
#!/usr/bin/env bash
# stub de session : le spawn de l'île est prouvé par la ligne au journal
# (une vraie fenêtre s'ouvrirait sur l'écran virtuel invisible).
printf 'SPAWN-SETTINGS pid=%s\n' "$$" >> "${ISLAND_JOURNAL:?}/spawn-settings.log"
EOF
    chmod +x "$T/bin/islansia-settings"
    ln -sf /usr/bin/gdbus "$T/bin/gdbus" 2>/dev/null || true

    # Faux cava de session (trames ascii réelles espacées ≥ 100 ms — throttle du
    # pont) : l'île affiche des couleurs VIVANTES ; le vrai CAVA/PipeWire de la
    # session réelle n'est jamais contacté. Contrôle de silence comme au banc.
    cat > "$T/fake_cava.sh" <<'EOF'
#!/usr/bin/env bash
CTL="${ISLAND_TMP:?}/cava-silence"
while [[ ! -e $CTL ]]; do
    printf '35;42;18;60;55;48;30;22;40;52;44;28;36;50;41;25\n'
    sleep 0.15
done
fin=$(date +%s%N)
while :; do
    maintenant=$(date +%s%N)
    (( maintenant - fin > 1000000000 )) && break
    printf '0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0\n'
    sleep 0.15
done
exit 0
EOF
    chmod +x "$T/fake_cava.sh"

    # Sockets périmés d'une exécution précédente → ECONNREFUSED : retirés AVANT
    # la relance (fichiers précis, jamais de rm récursif).
    rm -f -- "$T/runtime/islansia-cava/colors.json"
    if (( visible )); then
        # Une île du même stem répond déjà sur la session réelle → refus franc
        # (deux îles de même stem sur le même XDG_RUNTIME_DIR = IPC ambiguë).
        if "$PLEAMAR" --say "$STEM" hello 2>/dev/null | grep -q ' pid '; then
            echec_lancement "une île $STEM est déjà visible sur ta session — « arreter $n » d'abord"
        fi
        rm -f -- "$XDG_RUNTIME_DIR/pleamar/$STEM.sock"
    else
        rm -f -- "$T/runtime/pleamar/$STEM.sock" "$T/runtime/vit-$n" \
            "$T/runtime/session-bus"
    fi

    # Filet de sortie : installé AVANT le premier spawn ; INT/TERM → exit → trap EXIT.
    local NETTOYER=1
    nettoyer() {
        # l'île AVANT le bus : stop par records (best-effort), puis registre
        if [[ ${ISLAND_DEPOT:-} != '' && ${ISLAND_SCENE_FILE:-} != '' ]]; then
            ( cd "$ISLAND_DEPOT" && timeout 40 bash islansia.sh stop ) >/dev/null 2>&1 || true
        fi
        # shells réels suspendus par le mode --visible → réveillés quoi qu'il arrive
        if [[ -n ${T:-} && -f $T/suspended ]]; then
            local nom
            while read -r nom; do
                if [[ -n $nom ]]; then pkill -CONT -x "$nom" 2>/dev/null || true; fi
            done < "$T/suspended"
            rm -f -- "$T/suspended"
        fi
        [[ ${NETTOYER:-0} == 1 ]] && arrester_registre
        [[ -n ${T:-} ]] && rmdir "$T/lancement" 2>/dev/null
        return 0
    }
    trap 'nettoyer' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM

    echec_lancement() {
        printf 'session-vitreus-island: ECHEC lancement session %s : %s\n' "$n" "$1" >&2
        tail -n 5 "$T/journal/launch.err" 2>/dev/null >&2
        tail -n 5 "$T/journal/kwin.log" 2>/dev/null >&2
        tail -n 5 "$T/journal/dbus.err" 2>/dev/null >&2
        exit 1   # le trap EXIT arrête l'île puis le registre et retire le verrou
    }

    local BUS_ADDR=''
    if (( visible )); then
        # VISIBLE : affichage DIRECT sur la session réelle — Wayland + bus réels,
        # disque sandboxé seulement. launch constate lui-même le propriétaire des
        # notifications (mécanique P3-5) et dégrade proprement si un tiers le tient.
        [[ -n ${WAYLAND_DISPLAY:-} ]] \
            || echec_lancement "mode --visible hors session Wayland (WAYLAND_DISPLAY absent) — lance-le depuis un terminal de ta session"
        [[ -n ${DBUS_SESSION_BUS_ADDRESS:-} ]] \
            || echec_lancement "mode --visible hors session (DBUS_SESSION_BUS_ADDRESS absent) — lance-le depuis un terminal de ta session"
        BUS_ADDR=$DBUS_SESSION_BUS_ADDRESS
    else
        # Bus privé à config custom (zéro activation système, mécanique passe 51).
        cat > "$T/dbus.conf" <<EOF
<busconfig>
  <type>session</type>
  <listen>unix:path=$T/runtime/session-bus</listen>
  <servicedir>$T/services</servicedir>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow receive_sender="*" eavesdrop="true"/>
    <allow own="*"/>
    <allow user="*"/>
  </policy>
</busconfig>
EOF
        dbus-daemon --nopidfile --print-address --config-file="$T/dbus.conf" \
            > "$T/journal/dbus.addr" 2> "$T/journal/dbus.err" &
        enregistrer dbus $!
        # la condition est ré-évaluée par attendre (eval) — d'où les single quotes
        # shellcheck disable=SC2016
        attendre 8000 '[[ -s "$T/journal/dbus.addr" ]]' \
            || echec_lancement "adresse du bus privé absente (journal : $T/journal/dbus.err)"
        BUS_ADDR=$(head -n1 "$T/journal/dbus.addr")
    fi

    # Environnement de la session — écrit pour les invocations suivantes
    # (dire/notifier/capture/journal/etat/arreter le chargent), puis chargé ici.
    local RT WL
    if (( visible )); then RT=$XDG_RUNTIME_DIR WL=$WAYLAND_DISPLAY; else RT=$T/runtime WL=vit-$n; fi
    cat > "$ENV_FICHIER" <<EOF
export XDG_RUNTIME_DIR="$RT"
export XDG_DATA_HOME="$T/data"
export XDG_CONFIG_HOME="$T/config"
export XDG_STATE_HOME="$T/state"
export XDG_CACHE_HOME="$T/cache"
export HOME="$T/home"
export TMPDIR="$T/tmp"
export WAYLAND_DISPLAY="$WL"
export DBUS_SESSION_BUS_ADDRESS="$BUS_ADDR"
export PATH="$T/bin:/usr/bin:/bin"
export LANG=C.UTF-8
export PLEAMAR_BIN="$(readlink -f -- "$PLEAMAR")"
export ISLAND_SESSION="$n"
export ISLAND_VISIBLE="$visible"
export ISLAND_STEM="$STEM"
export ISLAND_SCENE_FILE="$scene"
export ISLAND_DEPOT="$T/depot"
export ISLAND_REPO="$REPO"
export ISLAND_TMP="$T/tmp"
export ISLAND_JOURNAL="$T/journal"
export ISLANSIA_CLI="$REPO/target/release/islansia"
export ISLANSIA_PLEAMAR="$(readlink -f -- "$PLEAMAR")"
export ISLANSIA_SCENE_FILE="$scene"
export ISLANSIA_CAVA_PROGRAM="$T/fake_cava.sh"
EOF
    env_session

    if (( ! visible )); then
        # KWin virtuel dédié (le socket Wayland naît dans le XDG_RUNTIME_DIR sandboxé).
        kwin_wayland --virtual --socket "vit-$n" --width 1920 --height 1080 \
            --no-lockscreen --no-global-shortcuts --no-kactivities \
            > "$T/journal/kwin.log" 2>&1 &
        enregistrer kwin $!
        attendre 15000 "[[ -S '$T/runtime/vit-$n' ]]" \
            || echec_lancement "socket KWin absent en 15 s"
    fi

    if (( visible )); then
        # Inventaire préexistant confirmé (session sandboxée — précédent
        # session-manuelle.sh:85), puis shells réels suspendus (mécanique
        # session-manuelle : les gardes de launch refusent le double lancement
        # tant que quickshell occupe la session ; retour automatique à l'arrêt).
        ( cd "$ISLAND_DEPOT" && bash islansia.sh inventory confirm-empty ) >/dev/null 2>&1 || true
        local -a suspendus=()
        local nom
        for nom in quickshell ags ignis eww waybar pleamar; do
            pgrep -x "$nom" >/dev/null 2>&1 && suspendus+=("$nom")
        done
        if (( ${#suspendus[@]} > 0 )); then
            printf '%s\n' "${suspendus[@]}" > "$T/suspended"
            for nom in "${suspendus[@]}"; do
                pkill -STOP -x "$nom" 2>/dev/null || true
            done
            printf "  shells réels suspendus (retour auto à l'arrêt) : %s\n" "${suspendus[*]}"
        fi
    fi

    # VRAI launch — EN ARRIÈRE-PLAN (sorties vers fichiers, JAMAIS les tubes du
    # lanceur) : il imprime {"ready":true} puis REPREND son enfant (reap_child),
    # il reste vivant tant que l'île vit. L'arrêt passe par islansia.sh stop.
    ( cd "$ISLAND_DEPOT" && bash islansia.sh launch \
        > "$T/journal/launch.out" 2> "$T/journal/launch.err" ) &
    enregistrer launch-bash $!
    # shellcheck disable=SC2016
    attendre 30000 'grep -q "\"ready\":true" "$T/journal/launch.out" 2>/dev/null' \
        || echec_lancement "launch non prêt en 30 s (voir journal/launch.out)"

    # Île + pont : records = autorité, identité /proc vérifiée, puis l'île répond.
    ile_vivante || echec_lancement "record pleamar.pid absent ou identité /proc divergente"
    local ile_pid pont_txt=''
    ile_pid=$(awk '{print $1}' "$T/state/islansia/pleamar.pid")
    if pont_vivant; then
        pont_txt=" · pont pid $(awk '{print $1}' "$T/state/islansia/pont.pid") (faux cava)"
    fi
    # shellcheck disable=SC2016
    attendre 10000 '"$PLEAMAR_BIN" --say "$STEM" hello 2>/dev/null | grep -q " pid "' \
        || echec_lancement "l'île ne répond pas à l'IPC (--say hello)"

    NETTOYER=0
    trap - EXIT INT TERM
    rmdir "$verrou" 2>/dev/null
    if (( visible )); then
        printf 'Session %s lancée VISIBLE sur ta session — scène %s (île pid %s%s)\n' "$n" "$scene" "$ile_pid" "$pont_txt"
    else
        printf 'Session %s lancée — scène %s (île pid %s%s)\n' "$n" "$scene" "$ile_pid" "$pont_txt"
    fi
    printf '  versions  : %s\n' "$("$PLEAMAR_BIN" --version)"
    printf '  dépôt jetable : %s/depot/shell/ (hot-reload .plm/.luau ; à recopier vers\n' "$T"
    printf '                  %s/shell/ si un changement est à garder)\n' "$REPO"
    printf '  dire      : session-vitreus-island.sh dire %s "get mode"\n' "$n"
    printf '  notifier  : session-vitreus-island.sh notifier %s "Titre"\n' "$n"
    printf '  capture   : session-vitreus-island.sh capture %s\n' "$n"
    printf '  journaux  : %s/journal/{launch.out,launch.err,kwin.log,spawn-settings.log}\n' "$T"
    printf '  arrêt     : session-vitreus-island.sh arreter %s\n' "$n"
}

# --- dire / notifier / capture / journal / etat / liste / arrêt ---------------

cmd_dire() {
    [[ $# -ge 2 ]] || fail 'usage : session-vitreus-island.sh dire <n> "<commande>"'
    charger_session "$1"
    env_session
    exec "$PLEAMAR_BIN" --say "$ISLAND_STEM" "$2"
}

cmd_notifier() { # timeout 0 : n'expire jamais (une lecture après 5 s ne valide jamais l'expiration)
    [[ $# -ge 2 ]] || fail 'usage : session-vitreus-island.sh notifier <n> "<titre>" ["<corps>"]'
    charger_session "$1"
    env_session
    gdbus call --session --dest org.freedesktop.Notifications \
        --object-path /org/freedesktop/Notifications \
        --method org.freedesktop.Notifications.Notify \
        "Vitreus" 0 "" "$2" "${3:-}" "[]" "{}" 0 >/dev/null \
        || fail "Notify refusé sur le bus de la session $1"
}

cmd_capture() { # l'écran virtuel est invisible : spectacle capture SON contenu
    [[ $# -ge 1 ]] || fail "usage : session-vitreus-island.sh capture <n> [nom]"
    charger_session "$1"
    env_session
    local nom=${2:-capture-$(date +%H%M%S)}
    [[ $nom =~ ^[A-Za-z0-9._-]+$ ]] || fail "nom de capture invalide : $nom"
    mkdir -p "$T/captures"
    spectacle -b -n -f -o "$T/captures/$nom.png" >/dev/null 2>&1 \
        && [[ -s "$T/captures/$nom.png" ]] \
        || fail "capture échouée (spectacle absent ou session morte)"
    printf '%s\n' "$T/captures/$nom.png"
}

cmd_journal() {
    [[ $# -ge 1 ]] || fail "usage : session-vitreus-island.sh journal <n> [fichier] [lignes]"
    charger_session "$1"
    local fichier=${2:-launch.out} lignes=${3:-40}
    [[ $fichier =~ ^[A-Za-z0-9._-]+$ ]] || fail "nom de journal invalide : $fichier"
    [[ -f $T/journal/$fichier ]] || fail "journal absent : $T/journal/$fichier"
    tail -n "$lignes" "$T/journal/$fichier"
}

cmd_etat() {
    [[ $# -ge 1 ]] || fail "usage : session-vitreus-island.sh etat <n>"
    charger_session "$1"
    env_session
    local etat='arrêtée'
    if ( ile_vivante ) 2>/dev/null; then
        etat="lancée (île pid $(awk '{print $1}' "$T/state/islansia/pleamar.pid"))"
        [[ ${ISLAND_VISIBLE:-0} == 1 ]] && etat+=' · VISIBLE sur ta session'
    fi
    printf 'Session %s : %s\n' "$1" "$etat"
    printf '  scène     : %s (dépôt jetable : %s/depot/shell/)\n' "$ISLAND_SCENE_FILE" "$T"
    pont_vivant && printf '  pont      : pid %s (faux cava, contrôle : %s/cava-silence)\n' \
        "$(awk '{print $1}' "$T/state/islansia/pont.pid")" "$ISLAND_TMP"
    printf '  journaux  : %s/journal/ · captures : %s/captures/\n' "$T" "$T"
    printf '  dire      : session-vitreus-island.sh dire %s "describe json"\n' "$1"
}

cmd_liste() {
    local d n stem etat
    printf '%-4s %-22s %-10s %s\n' 'n' 'scène' 'état' 'session'
    for d in "$BANC"/session-*; do
        [[ -d $d ]] || continue
        n=${d##*session-}
        stem=$(sed -n 's/^export ISLAND_SCENE_FILE="\(.*\)"/\1/p' "$d/env" 2>/dev/null)
        stem=${stem:-?}
        if ( charger_session "$n" && env_session && ile_vivante ) >/dev/null 2>&1; then
            etat='lancée'
        else
            etat='arrêtée'
        fi
        printf '%-4s %-22s %-10s %s\n' "$n" "$stem" "$etat" "$d"
    done
}

cmd_arreter() {
    [[ $# -ge 1 ]] || fail "usage : session-vitreus-island.sh arreter <n>"
    charger_session "$1"
    if [[ -z $(reste_vivant) ]] && ! ( env_session && ile_vivante ) 2>/dev/null; then
        printf 'Session %s : rien à arrêter (déjà arrêtée).\n' "$1"
        return 0
    fi
    env_session
    local sortie=$T/journal/stop.out
    ( cd "$ISLAND_DEPOT" && timeout 40 bash islansia.sh stop ) > "$sortie" 2>&1 || true
    arrester_registre
    if [[ -f $T/suspended ]]; then
        local -a reveiller=()
        local nom
        while read -r nom; do
            [[ -n $nom ]] && reveiller+=("$nom")
        done < "$T/suspended"
        rm -f -- "$T/suspended"
        for nom in "${reveiller[@]}"; do
            pkill -CONT -x "$nom" 2>/dev/null || true
        done
        printf '  shells réels réveillés : %s\n' "${reveiller[*]}"
    fi
    if ( ile_vivante ) 2>/dev/null || [[ -n $(reste_vivant) ]]; then
        printf 'session-vitreus-island: session %s : processus encore vivants après arrêt :\n%s\n' \
            "$1" "$( ( env_session && ile_vivante && printf 'île pid %s\n' "$(awk '{print $1}' "$T/state/islansia/pleamar.pid")" ) 2>/dev/null; reste_vivant )" >&2
        exit 1
    fi
    printf 'Session %s arrêtée (%s).\n' "$1" "$(tail -n 1 "$sortie" 2>/dev/null || echo 'stop OK')"
}

cmd_arreter_tout() {
    local d n
    for d in "$BANC"/session-*; do
        [[ -f $d/pids || -f $d/env ]] || continue
        n=${d##*session-}
        if grep -q . "$d/pids" 2>/dev/null \
            || ( charger_session "$n" && env_session && ile_vivante ) >/dev/null 2>&1; then
            cmd_arreter "$n"
        fi
    done
}

usage() {
    cat <<'EOF'
usage : session-vitreus-island.sh <commande> [arguments]

  lancer <n> [scène.plm] [--visible]
                             session temporaire n=1..10 (défaut vitreus-island.plm ;
                             toute *.plm de shell/ de la copie — island.plm = ancienne UI).
                             --visible : île affichée DIRECTEMENT sur ta session réelle
                             (Wayland + bus réels ; disque sandboxé ; shells réels
                             suspendus pendant la session et réveillés à l'arrêt ;
                             une seule à la fois)
  dire <n> "<commande>"      IPC --say dans la session (get / describe / press / emit)
  notifier <n> "<titre>" ["<corps>"]
                             notification sur le bus privé de la session
  capture <n> [nom]          capture spectacle → <session>/captures/<nom>.png
  journal <n> [fichier] [lignes]
                             launch.out | launch.err | kwin.log | spawn-settings.log
  etat <n>                   état + chemins de la session
  liste                      sessions existantes
  arreter <n>                arrêt (islansia.sh stop + registre, identité /proc)
  arreter-tout               arrêt de toutes les sessions
  aide                       cette aide

Exemples :
  ./session-vitreus-island.sh lancer 1
  ./session-vitreus-island.sh dire 1 "get color_avg"
  ./session-vitreus-island.sh capture 1 essai
  ./session-vitreus-island.sh arreter 1
EOF
}

case ${1:-} in
    lancer) shift; cmd_lancer "$@" ;;
    dire) shift; cmd_dire "$@" ;;
    notifier) shift; cmd_notifier "$@" ;;
    capture) shift; cmd_capture "$@" ;;
    journal) shift; cmd_journal "$@" ;;
    etat) shift; cmd_etat "$@" ;;
    liste) cmd_liste ;;
    arreter) shift; cmd_arreter "$@" ;;
    arreter-tout) cmd_arreter_tout ;;
    aide|help|-h|--help) usage ;;
    '') usage >&2; exit 2 ;;
    *) fail "commande inconnue : $1 — « ./session-vitreus-island.sh aide » liste les commandes." ;;
esac
