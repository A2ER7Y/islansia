#!/usr/bin/env bash
# Tests réels du lanceur et de l’application Paramètres dans une session Wayland jetable :
# KWin imbriqué sans fenêtre (--virtual), bus D-Bus privé sans activation de services,
# HOME, XDG_* et XDG_RUNTIME_DIR temporaires. Rien n’est installé ; rien n’est écrit hors du
# dossier temporaire, supprimé à la fin sauf avec --garder.
#
# Usage : ISLANSIA_PLEAMAR=/chemin/pleamar scripts/session_jetable.sh [--garder] [--captures DOSSIER]
# ISLANSIA_CLI et ISLANSIA_SETTINGS désignent les binaires compilés s’ils ne sont pas dans
# ${CARGO_TARGET_DIR:-target}/debug. ISLANSIA_SETTINGS_ENV (« VARIABLE=valeur … ») n’est
# transmis qu’à l’application Paramètres, après le scénario B0 qui s’en passe toujours.
# Aucune capture sans --captures : Spectacle tourne alors dans la session jetable et ne voit
# que son KWin imbriqué, jamais l’écran réel.
set -euo pipefail
IFS=$'\n\t'
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
SELF="$ROOT/scripts/session_jetable.sh"
TITRE_PARAMETRES='Islansia — Paramètres'
T='' MODE='' LANCEUR='' CODE='' GARDER=0 CAPTURES='' CAPTURE_PARAMETRES=''
GPU_PARAMETRES=()

fail() { printf 'session_jetable: %s\n' "$1" >&2; exit 2; }
now_ms() {
    local micros=${EPOCHREALTIME//[!0-9]/}
    printf '%s\n' "$(( 10#$micros / 1000 ))"
}
attendre() {
    local limite
    limite=$(( $(now_ms) + $1 ))
    shift
    until "$@"; do
        (( $(now_ms) < limite )) || return 1
        sleep 0.1
    done
}
# État d’un processus (Z pour un zombie), X s’il n’existe plus.
etat() {
    local stat
    { stat=$(< "/proc/$1/stat"); } 2>/dev/null || { printf 'X\n'; return 0; }
    stat=${stat##*) }
    printf '%s\n' "${stat%% *}"
}
termine() { [[ $(etat "$1") == [ZX] ]]; }
proc_debut() {
    local stat
    local -a champs
    stat=$(< "/proc/$1/stat")
    stat=${stat##*) }
    IFS=' ' read -r -a champs <<< "$stat"
    printf '%s\n' "${champs[19]}"
}

# --- Dans la session imbriquée -------------------------------------------------------------

consigner() {
    local obtenu=${4//[$'\t\n']/ }
    printf '%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$obtenu" "$5" >> "$T/resultats.tsv"
}
verifier() {
    if [[ $3 == "$4" ]]; then consigner "$1" "$2" "$3" "$4" ok
    else consigner "$1" "$2" "$3" "$4" ECHEC; fi
}
contient() {
    local id=$1 scenario=$2 motif=$3
    shift 3
    if grep -qF -- "$motif" "$@" 2>/dev/null; then consigner "$id" "$scenario" "« $motif »" présent ok
    else consigner "$id" "$scenario" "« $motif »" absent ECHEC; fi
}
kwin_script() {
    local id
    id=$(gdbus call --session --dest org.kde.KWin --object-path /Scripting \
        --method org.kde.kwin.Scripting.loadScript "$1" "$2") || return 1
    [[ $id =~ ([0-9]+) ]] || return 1
    gdbus call --session --dest org.kde.KWin --object-path "/Scripting/Script${BASH_REMATCH[1]}" \
        --method org.kde.kwin.Script.run >/dev/null || return 1
    sleep 0.3
    gdbus call --session --dest org.kde.KWin --object-path /Scripting \
        --method org.kde.kwin.Scripting.unloadScript "$2" >/dev/null
}
# Fenêtres et surfaces vues par KWin : « classe|titre|x|y|largeur|hauteur|sortie ».
kwin_fenetres() {
    local etiquette="sonde$RANDOM$RANDOM"
    cat > "$T/tmp/$etiquette.js" <<EOF
var liste = workspace.windowList();
for (var i = 0; i < liste.length; ++i) {
    var w = liste[i], g = w.frameGeometry;
    print("$etiquette " + [String(w.resourceClass), String(w.caption), g.x, g.y, g.width, g.height, w.output ? String(w.output.name) : ""].join("|"));
}
EOF
    kwin_script "$T/tmp/$etiquette.js" "$etiquette" || return 0
    grep -a "$etiquette " "$T/journal/kwin-$MODE.log" | sed "s/.*$etiquette //" || true
}
kwin_fermer() {
    local etiquette="fermeture$RANDOM$RANDOM"
    cat > "$T/tmp/$etiquette.js" <<EOF
var liste = workspace.windowList();
for (var i = 0; i < liste.length; ++i) {
    if (String(liste[i].caption) === "$1") liste[i].closeWindow();
}
EOF
    kwin_script "$T/tmp/$etiquette.js" "$etiquette" || true
}
# Capture de l’écran du KWin imbriqué, recadrée sur GÉOMÉTRIE (« LxH+X+Y ») si elle est donnée.
capturer() {
    [[ -n ${ISLANSIA_CAPTURES:-} ]] || return 0
    local nom=$1 geometrie=${2:-}
    sleep 0.5
    if ! spectacle -b -n -f -o "$T/tmp/$nom.png" > "$T/journal/capture-$nom.log" 2>&1; then
        consigner "K-$nom" "Capture $nom" capturée "échec de Spectacle" ECHEC
        return 0
    fi
    if [[ -n $geometrie ]]; then
        magick "$T/tmp/$nom.png" -crop "$geometrie" +repage "$ISLANSIA_CAPTURES/$nom.png"
    else
        cp -- "$T/tmp/$nom.png" "$ISLANSIA_CAPTURES/$nom.png"
    fi
    consigner "K-$nom" "Capture $nom (session jetable seulement)" capturée "$nom.png ${geometrie:-écran entier}" ok
}
lanceur() { "$ROOT/islansia.sh" "$@"; }
lancer_depuis() {
    local racine=$1 nom=$2
    shift 2
    env "$@" "$racine/islansia.sh" launch > "$T/journal/$nom.out" 2> "$T/journal/$nom.err" &
    LANCEUR=$!
}
lancer() { lancer_depuis "$ROOT" "$@"; }
pret() { grep -q '"ready":true' "$T/journal/$1.out"; }
# Attend la fin d’un enfant de ce shell (tué après 20 s) ; son code est placé dans CODE.
fin_de() {
    CODE=0
    if ! attendre 20000 termine "$1"; then kill -KILL "$1" 2>/dev/null || true; fi
    { wait "$1"; } 2>/dev/null || CODE=$?
}
arreter() {
    lanceur stop >/dev/null 2>&1 || true
    fin_de "$LANCEUR"
}
pid_enregistre() {
    local enregistrement
    enregistrement=$(< "$T/state/islansia/pleamar.pid")
    printf '%s\n' "${enregistrement%% *}"
}
enregistrement() {
    if [[ -e $T/state/islansia/pleamar.pid ]]; then printf 'présent\n'; else printf 'absent\n'; fi
}
ecrire_enregistrement() {
    install -d -m 700 "$T/state/islansia"
    printf '%s\n' "$1" > "$T/state/islansia/pleamar.pid"
}
scene_repond() {
    local reponse
    reponse=$(pleamar --say island hello 2>/dev/null) || return 1
    [[ $reponse == *' pid '* ]]
}
aucune_scene() { if scene_repond; then printf 'une scène répond\n'; else printf 'aucune\n'; fi; }
copier_arbre() {
    mkdir -p "$1/shell"
    cp -- "$ROOT/islansia.sh" "$1/"
    cp -- "$ROOT"/shell/*.plm "$ROOT"/shell/*.luau "$1/shell/"
}
echec_pret() {
    consigner "$1" "$2" '{"ready":true,…}' "$(tail -c 200 "$T/journal/$3.err")" ECHEC
    kill -TERM "$LANCEUR" 2>/dev/null || true
    fin_de "$LANCEUR"
}
etat_surface() { if [[ $1 == 0 ]]; then printf 'aucune\n'; else printf '%s surface(s)\n' "$1"; fi; }

scenario_nominal() {
    local pid ligne premier surfaces autres
    autres=$(pgrep -cx 'quickshell|ags|ignis|eww|waybar' || true)
    lancer a1
    if ! attendre 20000 pret a1; then echec_pret A1 "launch : état prêt mesuré par le lanceur" a1; return; fi
    ligne=$(grep '"ready"' "$T/journal/a1.out")
    consigner A1 "launch : état prêt mesuré par le lanceur" '{"ready":true,"readiness_ms":N}' "$ligne" ok
    if (( autres > 0 )); then
        consigner A1a "Shells d’autres sessions actifs pendant A1, sans refus" "≥ 1, lancement prêt" "$autres processus" ok
    else
        consigner A1a "Shells d’autres sessions actifs pendant A1, sans refus" "≥ 1, lancement prêt" "aucun : non applicable" info
    fi
    pid=$(pid_enregistre)
    verifier A1b "status pendant l’exécution" '{"recorded_running":true}' "$(lanceur status)"
    surfaces=$(kwin_fenetres | grep '^pleamar|' | sort | tr '\n' ' ')
    verifier A1c "Surface layer-shell vue par KWin (classe|titre|x|y|l|h|sortie)" 'pleamar||0|0|1920|128|Virtual-0 ' "$surfaces"
    capturer ile-compacte 800x140+560+0
    premier=$(grep -o 'first frame [0-9]* ms after starting' "$T/journal/a1.out" | head -1 || true)
    if [[ -n $premier ]]; then consigner A1d "Première image annoncée par pleamar" présente "$premier" ok
    else consigner A1d "Première image annoncée par pleamar" présente absente ECHEC; fi
    contient A1e "Logique Luau chargée par le moteur" "island.luau running in" "$T/journal/a1.out"
    pleamar --say island "emit toggle" >/dev/null 2>&1 || true
    if attendre 5000 grep -qF 'island expanded: true' "$T/journal/a1.out"; then
        consigner A1f "Gestionnaire Luau exécuté après « emit toggle »" "journal « island expanded: true »" présent ok
    else
        consigner A1f "Gestionnaire Luau exécuté après « emit toggle »" "journal « island expanded: true »" absent ECHEC
    fi
    verifier A1g "Fait expanded après toggle" true "$(pleamar --say island 'get expanded' 2>/dev/null)"
    capturer ile-etendue 800x140+560+0
    verifier A1h "stop" '{"stopped":true}' "$(lanceur stop)"
    fin_de "$LANCEUR"
    verifier A1i "Code de sortie du lanceur après stop" 0 "$CODE"
    verifier A1j "Processus pleamar après stop" X "$(etat "$pid")"
    verifier A1k "status après stop" '{"recorded_running":false}' "$(lanceur status)"
    verifier A1l "Enregistrement après stop" absent "$(enregistrement)"
    verifier A1m "Surfaces pleamar restantes dans KWin" aucune "$(etat_surface "$(kwin_fenetres | grep -c '^pleamar|' || true)")"
}

scenario_double_lancement() {
    local pid code=0
    lancer a2
    if ! attendre 20000 pret a2; then echec_pret A2 "Double lancement" a2; return; fi
    pid=$(pid_enregistre)
    timeout 30 "$ROOT/islansia.sh" launch > "$T/journal/a2-bis.out" 2> "$T/journal/a2-bis.err" || code=$?
    verifier A2 "Second launch dans la même session : code" 2 "$code"
    contient A2b "Motif du refus" "déjà lancé" "$T/journal/a2-bis.err"
    verifier A2c "Première instance toujours prête" "pid $pid" "$(pleamar --say island hello 2>/dev/null | grep -o "pid $pid")"
    arreter
}

scenario_scene_tuee() {
    local pid
    lancer a3
    if ! attendre 20000 pret a3; then echec_pret A3 "Scène tuée" a3; return; fi
    pid=$(pid_enregistre)
    kill -KILL "$pid"
    fin_de "$LANCEUR"
    verifier A3 "Scène tuée par SIGKILL : code du lanceur" 137 "$CODE"
    verifier A3b "Enregistrement retiré par le lanceur" absent "$(enregistrement)"
    verifier A3c "status" '{"recorded_running":false}' "$(lanceur status)"
}

scenario_lanceur_tue() {
    local pid socket
    lancer a4
    if ! attendre 20000 pret a4; then echec_pret A4 "Lanceur tué" a4; return; fi
    pid=$(pid_enregistre)
    kill -KILL "$LANCEUR"
    fin_de "$LANCEUR"
    verifier A4 "Lanceur tué : la scène continue" '{"recorded_running":true}' "$(lanceur status)"
    kill -KILL "$pid"
    attendre 5000 termine "$pid" || true
    verifier A4b "Scène ensuite absente : status" '{"recorded_running":false}' "$(lanceur status)"
    verifier A4c "stop sur enregistrement périmé" '{"stopped":false,"stale_record_removed":true}' "$(lanceur stop)"
    if [[ -S $T/runtime/pleamar/island.sock ]]; then socket=présent; else socket=absent; fi
    consigner A4d "Socket IPC laissé par le SIGKILL" constat "$socket" info
    lancer a4b
    if attendre 20000 pret a4b; then
        consigner A4e "Relance après enregistrement et socket orphelins" '{"ready":true,…}' "$(grep '"ready"' "$T/journal/a4b.out")" ok
    else
        echec_pret A4e "Relance après enregistrement et socket orphelins" a4b
        return
    fi
    arreter
}

scenario_pid_reutilise() {
    local etranger imposteur debut
    sleep 300 &
    etranger=$!
    ecrire_enregistrement "$etranger $(proc_debut "$etranger")"
    verifier A5 "PID réutilisé par un autre programme : status" '{"recorded_running":false}' "$(lanceur status)"
    verifier A5b "PID réutilisé par un autre programme : stop" '{"stopped":false,"stale_record_removed":true}' "$(lanceur stop)"
    verifier A5c "Programme étranger épargné (état)" S "$(etat "$etranger")"
    kill -KILL "$etranger"
    wait "$etranger" 2>/dev/null || true
    (cd -- "$ROOT/shell" && exec pleamar --scene island.plm --no-hud) > "$T/journal/a5.out" 2>&1 &
    imposteur=$!
    attendre 20000 scene_repond || true
    debut=$(proc_debut "$imposteur")
    ecrire_enregistrement "$imposteur $(( debut + 1 ))"
    verifier A5d "Même scène, autre instant de démarrage : status" '{"recorded_running":false}' "$(lanceur status)"
    verifier A5e "Même scène, autre instant de démarrage : stop" '{"stopped":false,"stale_record_removed":true}' "$(lanceur stop)"
    verifier A5f "Instance non enregistrée épargnée" "pid $imposteur" "$(pleamar --say island hello 2>/dev/null | grep -o "pid $imposteur")"
    kill -TERM "$imposteur"
    fin_de "$imposteur"
}

scenario_scene_invalide() {
    local copie="$T/copie-invalide" code=0
    copier_arbre "$copie"
    printf '\nscene {\n' >> "$copie/shell/island.plm"
    timeout 30 "$copie/islansia.sh" launch > "$T/journal/a6.out" 2> "$T/journal/a6.err" || code=$?
    verifier A6 "Scène invalide : code de launch" 2 "$code"
    contient A6b "Motif du refus" "scène refusée par le vérificateur pleamar" "$T/journal/a6.err"
    verifier A6c "Aucune scène lancée" aucune "$(aucune_scene)"
    verifier A6d "Aucun enregistrement" absent "$(enregistrement)"
}

scenario_autre_shell() {
    local faux code=0
    cp -- "$(command -v sleep)" "$T/bin/waybar"
    "$T/bin/waybar" 300 &
    faux=$!
    timeout 30 "$ROOT/islansia.sh" launch > "$T/journal/a7.out" 2> "$T/journal/a7.err" || code=$?
    verifier A7 "Autre shell dans cette session : code de launch" 2 "$code"
    contient A7b "Motif du refus" "un autre shell (waybar) est actif dans cette session" "$T/journal/a7.err"
    verifier A7c "Shell existant ni remplacé ni arrêté (état)" S "$(etat "$faux")"
    verifier A7d "Aucune scène lancée" aucune "$(aucune_scene)"
    kill -KILL "$faux"
    wait "$faux" 2>/dev/null || true
    cp -- "$(command -v sleep)" "$T/bin/eww"
    env -u WAYLAND_DISPLAY "$T/bin/eww" 300 &
    faux=$!
    code=0
    timeout 30 "$ROOT/islansia.sh" launch > "$T/journal/a7-bis.out" 2> "$T/journal/a7-bis.err" || code=$?
    verifier A7e "Shell dont l’affichage n’est pas établi : code de launch" 2 "$code"
    kill -KILL "$faux"
    wait "$faux" 2>/dev/null || true
}

scenario_jamais_pret() {
    local code=0
    timeout 30 env ISLANSIA_READY_TIMEOUT_MS=1 "$ROOT/islansia.sh" launch \
        > "$T/journal/a8.out" 2> "$T/journal/a8.err" || code=$?
    verifier A8 "État prêt non atteint (délai de 1 ms) : code" 3 "$code"
    contient A8b "Message" "n’a pas atteint l’état prêt" "$T/journal/a8.err"
    verifier A8c "Instance arrêtée" aucune "$(aucune_scene)"
    verifier A8d "Enregistrement" absent "$(enregistrement)"
}

scenario_rechargement_invalide() {
    local copie="$T/copie-rechargement" repond
    copier_arbre "$copie"
    lancer_depuis "$copie" a9
    if ! attendre 20000 pret a9; then echec_pret A9 "Rechargement invalide" a9; return; fi
    cp -- "$copie/shell/island.plm" "$T/tmp/island.plm.valide"
    printf '\nscene {\n' >> "$copie/shell/island.plm"
    sleep 2
    repond=$(pleamar --say island hello describe 2>/dev/null | grep -c 'panel 1920×128' || true)
    verifier A9 "Scène rendue invalide pendant l’exécution : l’ancienne reste affichée" 1 "$repond"
    consigner A9b "Dernière ligne d’erreur de pleamar" constat "$(tail -n 1 "$T/journal/a9.err")" info
    cp -- "$T/tmp/island.plm.valide" "$copie/shell/island.plm"
    "$copie/islansia.sh" stop >/dev/null 2>&1 || true
    fin_de "$LANCEUR"
    verifier A9c "Arrêt après le rechargement refusé : code du lanceur" 0 "$CODE"
}

scenario_lanceur_interrompu() {
    local pid
    lancer a10
    if ! attendre 20000 pret a10; then echec_pret A10 "SIGTERM au lanceur" a10; return; fi
    pid=$(pid_enregistre)
    kill -TERM "$LANCEUR"
    fin_de "$LANCEUR"
    verifier A10 "SIGTERM au lanceur : code" 143 "$CODE"
    verifier A10b "Scène arrêtée avec le lanceur" X "$(etat "$pid")"
    verifier A10c "Enregistrement" absent "$(enregistrement)"
}

surface_pleamar_visible() { [[ -n $(kwin_fenetres | grep '^pleamar|' || true) ]]; }
proc_env_valeur() { tr '\0' '\n' < "/proc/$1/environ" 2>/dev/null | sed -n "s/^$2=//p"; }
# La roue figée marea-plm n’est pas chargée : la scène locale shell/safe-mode.plm, lancée par le
# pleamar épinglé, la remplace dans ces deux scénarios.
roue_de_substitution() {
    mkdir -p "$T/roue"
    cp -- "$ROOT/shell/safe-mode.plm" "$T/roue/"
}

scenario_secours_inventaire_inconnu() {
    local code=0
    roue_de_substitution
    rm -f -- "$T/state/islansia/preexisting.json"
    timeout 30 env ISLANSIA_FROZEN_PLEAMAR="$T/bin/pleamar" ISLANSIA_FROZEN_MAREA="$T/roue/safe-mode.plm" \
        "$ROOT/islansia.sh" safe-mode > "$T/journal/a11.out" 2> "$T/journal/a11.err" || code=$?
    verifier A11 "safe-mode, inventaire inconnu : rapport N2" 4 "$code"
    contient A11b "Rapport N2 affiché" "# Islansia — niveau N2" "$T/journal/a11.out"
    contient A11c "Roue figée refusée sans vide confirmé" "absence de configuration préexistante non confirmée" "$T/journal/a11.out"
    verifier A11d "Surfaces pleamar" aucune "$(etat_surface "$(kwin_fenetres | grep -c '^pleamar|' || true)")"
    verifier A11e "Rapport N2 écrit en 0600" 600 "$(stat -c %a "$T/state/islansia/n2-report.md" 2>/dev/null)"
}

scenario_secours_roue_figee() {
    local secours pid
    roue_de_substitution
    verifier A12 "inventory confirm-empty dans la session vide" '{"preexisting":"absent"}' "$(lanceur inventory confirm-empty 2>&1)"
    env ISLANSIA_FROZEN_PLEAMAR="$T/bin/pleamar" ISLANSIA_FROZEN_MAREA="$T/roue/safe-mode.plm" \
        "$ROOT/islansia.sh" safe-mode > "$T/journal/a12.out" 2> "$T/journal/a12.err" &
    secours=$!
    if ! attendre 20000 surface_pleamar_visible; then
        consigner A12b "Roue figée affichée" "surface 640×150 au centre" absente ECHEC
        kill -TERM "$secours" 2>/dev/null || true
        fin_de "$secours"
        return
    fi
    verifier A12b "Roue figée affichée (classe|titre|x|y|l|h|sortie)" 'pleamar||640|465|640|150|Virtual-0 ' \
        "$(kwin_fenetres | grep '^pleamar|' | tr '\n' ' ')"
    capturer roue-figee 660x170+630+455
    pid=$(pleamar --say safe-mode hello 2>/dev/null | grep -o 'pid [0-9]*' | cut -d ' ' -f 2)
    verifier A12c "Roue figée sans relance automatique (PLEAMAR_NO_RELAUNCH)" 1 "$(proc_env_valeur "$pid" PLEAMAR_NO_RELAUNCH)"
    contient A12d "Route annoncée par safe-mode" '"route":"frozen_marea_plm"' "$T/journal/a12.out"
    pleamar --say safe-mode quit >/dev/null 2>&1 || true
    fin_de "$secours"
    verifier A12e "Roue figée quittée proprement : code de safe-mode" 0 "$CODE"
    verifier A12f "Surfaces pleamar après la sortie" aucune "$(etat_surface "$(kwin_fenetres | grep -c '^pleamar|' || true)")"
}

fenetre_parametres() { kwin_fenetres | grep -F "|$TITRE_PARAMETRES|" | head -n 1 || true; }
fenetre_visible() { [[ -n $(fenetre_parametres) ]]; }
fenetre_ou_fin() { fenetre_visible || termine "$1"; }
# Ouvre l’application (avec les variables de GPU_PARAMETRES), attend sa fenêtre ou sa fin,
# ferme la fenêtre par KWin ; affiche « fenêtre<TAB>code ».
ouvrir_parametres() {
    local nom=$1 pid fenetre=absente
    shift
    env "${GPU_PARAMETRES[@]}" "$ISLANSIA_SETTINGS" "$@" > "$T/journal/$nom.out" 2> "$T/journal/$nom.err" &
    pid=$!
    attendre 20000 fenetre_ou_fin "$pid" || true
    fenetre=$(fenetre_parametres)
    if [[ -n $fenetre ]]; then
        if [[ -n $CAPTURE_PARAMETRES ]]; then
            local x y largeur hauteur
            IFS='|' read -r _ _ x y largeur hauteur _ <<< "$fenetre"
            capturer "$CAPTURE_PARAMETRES" "${largeur}x${hauteur}+${x}+${y}"
        fi
        kwin_fermer "$TITRE_PARAMETRES"
    else
        fenetre=absente
    fi
    fin_de "$pid"
    printf '%s\t%s\n' "$fenetre" "$CODE"
}
visible() { if [[ $1 == absente ]]; then printf 'absente'; else printf 'visible'; fi; }
empreinte() { sha256sum < "$1" | cut -d ' ' -f 1; }
# « vendeur:périphérique » d’une carte PCI, au format de MESA_VK_DEVICE_SELECT.
carte_pci() {
    local vendeur peripherique
    vendeur=$(< "/sys/bus/pci/devices/$1/vendor")
    peripherique=$(< "/sys/bus/pci/devices/$1/device")
    printf '%s:%s\n' "${vendeur#0x}" "${peripherique#0x}"
}
cartes_de_rendu() {
    local noeud
    for noeud in /sys/class/drm/renderD*; do basename "$(readlink -f "$noeud/device")"; done
}
ouvrir_avec_carte() {
    local resultat
    GPU_PARAMETRES=("MESA_VK_DEVICE_SELECT=$(carte_pci "$3")" MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE=1)
    resultat=$(ouvrir_parametres "${1,,}" --config "$T/parametres/absente.json" --page general)
    verifier "$1" "$2" "$4" "$(visible "${resultat%%$'\t'*}"), code ${resultat##*$'\t'}"
}
# Carte du compositeur imbriqué selon pleamar (A1), puis une autre carte si la machine en a une.
scenarios_carte_graphique() {
    local compositeur autre
    compositeur=$(grep -o 'paints on the card at [0-9a-f:.]*' "$T/journal/a1.out" | head -n 1 || true)
    compositeur=${compositeur##* }
    autre=$(cartes_de_rendu | grep -vxF -- "$compositeur" | head -n 1 || true)
    if [[ -z $compositeur || -z $autre ]]; then
        consigner B6 "Carte imposée qui n’affiche pas l’écran" constat "une seule carte de rendu : non applicable" info
        return
    fi
    ouvrir_avec_carte B6 "Carte imposée qui n’affiche pas l’écran ($(carte_pci "$autre")) : échec signalé" "$autre" "absente, code 1"
    contient B6b "Message d’échec de l’application" "la fenêtre s’est fermée sans demande de fermeture" "$T/journal/b6.err"
    ouvrir_avec_carte B7 "Carte du compositeur imposée explicitement ($(carte_pci "$compositeur"))" "$compositeur" "visible, code 0"
}

scenarios_parametres() {
    local dossier="$T/parametres" page resultat fenetre code fichier avant mode
    mkdir -p "$dossier"
    GPU_PARAMETRES=()
    resultat=$(ouvrir_parametres b0 --config "$dossier/absente.json" --page general)
    fenetre=${resultat%%$'\t'*} code=${resultat##*$'\t'}
    verifier B0 "Paramètres sans variable de carte (choix automatique) : fenêtre puis fermeture" "visible, code 0" "$(visible "$fenetre"), code $code"
    consigner B0b "Sortie d’erreur de l’application" constat "$(head -n 1 "$T/journal/b0.err")" info
    scenarios_carte_graphique
    IFS=' ' read -r -a GPU_PARAMETRES <<< "${ISLANSIA_SETTINGS_ENV:-}"
    consigner B0c "Variables imposées à l’application pour les scénarios suivants" constat "${ISLANSIA_SETTINGS_ENV:-aucune}" info
    for page in general privacy compositor advanced; do
        CAPTURE_PARAMETRES="parametres-$page"
        resultat=$(ouvrir_parametres "b1-$page" --config "$dossier/absente.json" --page "$page")
        CAPTURE_PARAMETRES=''
        fenetre=${resultat%%$'\t'*} code=${resultat##*$'\t'}
        verifier "B1-$page" "Paramètres --page $page, configuration absente : fenêtre puis fermeture" "visible, code 0" "$(visible "$fenetre"), code $code"
        verifier "B1-$page-f" "Configuration absente : aucun fichier créé" absent "$( [[ -e $dossier/absente.json ]] && echo présent || echo absent)"
    done
    consigner B1-g "Fenêtre vue par KWin (classe|titre|x|y|l|h|sortie)" constat "$fenetre" info
    cp -- "$ROOT/config/default.json" "$dossier/valide.json"
    printf '{"schema_version": 1, "island": ' > "$dossier/tronquee.json"
    sed '0,/{/s//{"command": "refused", /' "$ROOT/config/default.json" > "$dossier/champ_inconnu.json"
    sed 's/"schema_version": *1/"schema_version": 2/' "$ROOT/config/default.json" > "$dossier/schema_futur.json"
    cp -- "$ROOT/config/default.json" "$dossier/lecture_seule.json"
    chmod 0400 "$dossier/lecture_seule.json"
    for fichier in valide tronquee champ_inconnu schema_futur lecture_seule; do
        avant=$(empreinte "$dossier/$fichier.json")
        mode=$(stat -c %a "$dossier/$fichier.json")
        if [[ $fichier == tronquee ]]; then CAPTURE_PARAMETRES=parametres-configuration-invalide; fi
        resultat=$(ouvrir_parametres "b2-$fichier" --config "$dossier/$fichier.json" --page general)
        CAPTURE_PARAMETRES=''
        fenetre=${resultat%%$'\t'*} code=${resultat##*$'\t'}
        verifier "B2-$fichier" "Configuration $fichier : fenêtre puis fermeture" "visible, code 0" "$(visible "$fenetre"), code $code"
        verifier "B2-$fichier-f" "Configuration $fichier : contenu et mode inchangés" "$avant $mode" "$(empreinte "$dossier/$fichier.json") $(stat -c %a "$dossier/$fichier.json")"
    done
    code=0
    timeout 10 "$ISLANSIA_SETTINGS" --config > "$T/journal/b3.out" 2> "$T/journal/b3.err" || code=$?
    verifier B3 "--config sans fichier : refus" 2 "$code"
    code=0
    timeout 10 "$ISLANSIA_SETTINGS" --page inconnue > "$T/journal/b3-bis.out" 2> "$T/journal/b3-bis.err" || code=$?
    verifier B3b "--page inconnue : refus" 2 "$code"
    resultat=$(ouvrir_parametres b4 --page privacy)
    fenetre=${resultat%%$'\t'*} code=${resultat##*$'\t'}
    verifier B4 "Sans --config (chemin XDG isolé) : fenêtre puis fermeture" "visible, code 0" "$(visible "$fenetre"), code $code"
    verifier B4b "Aucune configuration créée sans Enregistrer" absent "$( [[ -e $XDG_CONFIG_HOME/islansia ]] && echo présent || echo absent)"
    verifier B5 "Panique dans les journaux de l’application" 0 "$(cat "$T"/journal/b*.err | grep -c panicked || true)"
}

controle_chemins_personnels() {
    verifier C1 "Chemin personnel dans les journaux du lanceur, de pleamar et des Paramètres" 0 \
        "$(cat "$T"/journal/[ab]*.out "$T"/journal/[ab]*.err | grep -cF -- "$ISLANSIA_VRAI_HOME" || true)"
}

scenario_deux_sorties() {
    local surfaces panneaux
    lancer s1
    if ! attendre 20000 pret s1; then echec_pret S1 "Deux sorties" s1; return; fi
    surfaces=$(kwin_fenetres | grep '^pleamar|' | sort)
    verifier S1 "Une surface par écran (screens: each), deux sorties virtuelles" 2 "$(grep -c '|1920|128|Virtual-' <<< "$surfaces" || true)"
    capturer ile-deux-sorties 3840x140+0+0
    consigner S1b "Surfaces vues par KWin" constat "$(tr '\n' ' ' <<< "$surfaces")" info
    panneaux=$(pleamar --say island describe 2>/dev/null | grep -c 'panel 1920×128' || true)
    verifier S1c "Panneaux composés selon pleamar" 2 "$panneaux"
    arreter
}

dedans() {
    T=$1 MODE=$2
    set +e
    export PATH="$T/bin:/usr/bin:/bin"
    if [[ $MODE == cycle ]]; then
        "$ISLANSIA_CLI" detect > "$T/journal/detect.json" 2>&1
        scenario_nominal
        scenario_double_lancement
        scenario_scene_tuee
        scenario_lanceur_tue
        scenario_pid_reutilise
        scenario_scene_invalide
        scenario_autre_shell
        scenario_jamais_pret
        scenario_rechargement_invalide
        scenario_lanceur_interrompu
        scenario_secours_inventaire_inconnu
        scenario_secours_roue_figee
        scenarios_parametres
        controle_chemins_personnels
    else
        scenario_deux_sorties
    fi
    local -a restants
    mapfile -t restants < <(jobs -p)
    if (( ${#restants[@]} )); then kill -KILL "${restants[@]}" 2>/dev/null; fi
    return 0
}

# --- Hors de la session --------------------------------------------------------------------

# Empreinte des emplacements réels que pleamar ou Islansia pourraient toucher.
sentinelles() {
    local chemin config=${XDG_CONFIG_HOME:-"$HOME/.config"}
    for chemin in "$HOME/.claude/skills/pleamar" "$HOME/.claude/skills/pleamar-desktop" \
        "$HOME/.codex/skills/pleamar" "$HOME/.codex/skills/pleamar-desktop" \
        "$config/opencode/skill/pleamar" "$config/pleamar" "$config/islansia" \
        "${XDG_STATE_HOME:-"$HOME/.local/state"}/islansia" "${XDG_RUNTIME_DIR:-/nonexistent}/pleamar"; do
        if [[ -e $chemin ]]; then
            printf '%s\n' "$(find "$chemin" -printf '%P %s %T@\n' 2>/dev/null | sort | sha256sum | cut -d ' ' -f 1)"
        else
            printf 'absent\n'
        fi
    done
}
session() {
    local sorties=$1 mode=$2 code=0
    printf '#!/bin/bash\nexec %q --dedans %q %q\n' "$SELF" "$T" "$mode" > "$T/session-$mode.sh"
    chmod +x "$T/session-$mode.sh"
    env -i PATH=/usr/bin:/bin HOME="$T/home" XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/data" \
        XDG_STATE_HOME="$T/state" XDG_CACHE_HOME="$T/cache" XDG_RUNTIME_DIR="$T/runtime" TMPDIR="$T/tmp" \
        LANG=C.UTF-8 XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland \
        QT_FORCE_STDERR_LOGGING=1 QT_LOGGING_RULES='kwin_scripting.debug=true;js.debug=true;qml.debug=true' \
        ISLANSIA_CLI="$CLI" ISLANSIA_SETTINGS="$SETTINGS" ISLANSIA_VRAI_HOME="$HOME" \
        ISLANSIA_SETTINGS_ENV="${ISLANSIA_SETTINGS_ENV:-}" ISLANSIA_CAPTURES="$CAPTURES" \
        timeout 900 dbus-run-session --config-file="$T/bus.conf" -- \
        kwin_wayland --virtual --socket islansia-session --width 1920 --height 1080 \
        --output-count "$sorties" --no-lockscreen --no-global-shortcuts --no-kactivities \
        --exit-with-session "$T/session-$mode.sh" > "$T/journal/kwin-$mode.log" 2>&1 || code=$?
    if [[ $code != 0 ]]; then
        printf 'S0-%s\tSession KWin imbriquée (%s sortie(s))\tcode 0\tcode %s\tECHEC\n' "$mode" "$sorties" "$code" >> "$T/resultats.tsv"
    fi
}
nettoyer() {
    if (( GARDER )); then printf 'Dossier conservé : %s\n' "$T" >&2
    else rm -rf -- "$T"; fi
}
dehors() {
    local pleamar=${ISLANSIA_PLEAMAR:-} version attendue outil restes echecs
    while (( $# )); do
        case $1 in
            --garder) GARDER=1 ;;
            --captures) [[ -n ${2:-} ]] || fail "--captures exige un dossier."; CAPTURES=$2; shift ;;
            *) fail "argument inconnu ; voir l’en-tête du script." ;;
        esac
        shift
    done
    [[ -n $pleamar && -x $pleamar ]] || fail "ISLANSIA_PLEAMAR doit désigner le binaire pleamar épinglé."
    [[ -x $CLI && -x $SETTINGS ]] || fail "compilez d’abord la CLI et l’application Paramètres."
    for outil in kwin_wayland dbus-run-session gdbus pgrep timeout sha256sum column; do
        command -v "$outil" >/dev/null 2>&1 || fail "$outil absent ; rien ne sera installé."
    done
    if [[ -n $CAPTURES ]]; then
        for outil in spectacle magick; do
            command -v "$outil" >/dev/null 2>&1 || fail "$outil absent : captures impossibles ; rien ne sera installé."
        done
        mkdir -p -- "$CAPTURES"
        CAPTURES=$(cd -- "$CAPTURES" && pwd -P)
    fi
    version=$("$pleamar" --version)
    attendue=$(sed -n '/^\[pleamar\]/,/^\[/s/^runtime_version = "\(.*\)"$/\1/p' "$ROOT/versions.lock")
    [[ -n $attendue && $version == "pleamar $attendue · "* ]] || fail "pleamar inattendu : $version"
    T=$(mktemp -d "${TMPDIR:-/tmp}/islansia-session.XXXXXX")
    trap nettoyer EXIT
    mkdir -p "$T"/{home,config,data,state,cache,runtime,tmp,bin,journal}
    chmod 700 "$T/runtime"
    ln -s "$(readlink -f -- "$pleamar")" "$T/bin/pleamar"
    cat > "$T/bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <keep_umask/>
  <listen>unix:dir=$T/runtime</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
    sentinelles > "$T/sentinelles.avant"
    : > "$T/resultats.tsv"
    printf 'V1\tVersions\tconstat\t%s, sha256 %s ; %s\tinfo\n' "$version" "$(sha256sum < "$pleamar" | cut -d ' ' -f 1)" \
        "$(kwin_wayland --version 2>/dev/null)" >> "$T/resultats.tsv"
    session 1 cycle
    session 2 sorties
    printf 'V2\tCarte graphique annoncée par pleamar\tconstat\t%s\tinfo\n' \
        "$(grep -ho 'render · [^·]*(Vulkan)' "$T"/journal/a1.out | head -n 1)" >> "$T/resultats.tsv"
    sentinelles > "$T/sentinelles.apres"
    if cmp -s "$T/sentinelles.avant" "$T/sentinelles.apres"; then
        printf 'C2\tEmplacements réels (skills des agents, configuration et état pleamar/Islansia)\tinchangés\tinchangés\tok\n' >> "$T/resultats.tsv"
    else
        printf 'C2\tEmplacements réels (skills des agents, configuration et état pleamar/Islansia)\tinchangés\tmodifiés\tECHEC\n' >> "$T/resultats.tsv"
    fi
    restes=$( { grep -lszxF -- "XDG_RUNTIME_DIR=$T/runtime" /proc/[0-9]*/environ || true; } | wc -l)
    printf 'C3\tProcessus restants de la session jetable\t0\t%s\t%s\n' "$restes" \
        "$( [[ $restes == 0 ]] && echo ok || echo ECHEC)" >> "$T/resultats.tsv"
    printf 'C4\tFichiers écrits dans shell/ du dépôt\t0\t%s\t%s\n' \
        "$(git -C "$ROOT" status --porcelain --untracked-files=all -- shell | wc -l)" \
        "$( [[ -z $(git -C "$ROOT" status --porcelain --untracked-files=all -- shell) ]] && echo ok || echo ECHEC)" >> "$T/resultats.tsv"
    column -t -s $'\t' -o ' | ' < "$T/resultats.tsv"
    echecs=$(cut -f 5 "$T/resultats.tsv" | grep -c '^ECHEC$' || true)
    printf '\n%s ok, %s info, %s échec(s)\n' "$(cut -f 5 "$T/resultats.tsv" | grep -c '^ok$' || true)" \
        "$(cut -f 5 "$T/resultats.tsv" | grep -c '^info$' || true)" "$echecs"
    [[ $echecs == 0 ]]
}

if [[ ${1:-} == --dedans ]]; then
    shift
    dedans "$@"
else
    TARGET=${CARGO_TARGET_DIR:-"$ROOT/target"}
    CLI=${ISLANSIA_CLI:-"$TARGET/debug/islansia"}
    SETTINGS=${ISLANSIA_SETTINGS:-"$TARGET/debug/islansia-settings"}
    dehors "$@"
fi
