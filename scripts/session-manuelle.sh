#!/usr/bin/env bash
# Lance Islansia sandboxé dans une fenêtre visible sur le bureau Plasma.
# HOME, XDG_* et XDG_RUNTIME_DIR restent temporaires : aucune config réelle
# n'est touchée. Si un autre shell est détecté dans la session, le script
# propose de le désactiver temporairement.
#
# Usage : ./scripts/session-manuelle.sh
# Répondre 'o' pour suspendre le shell existant et lancer Islansia.

set -euo pipefail
IFS=$'\n\t'

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
TARGET=${CARGO_TARGET_DIR:-"$ROOT/target"}
CLI=${ISLANSIA_CLI:-"$TARGET/debug/islansia"}
SETTINGS=${ISLANSIA_SETTINGS:-"$ROOT/crates/islansia-settings/target/debug/islansia-settings"}
PLEAMAR=${ISLANSIA_PLEAMAR:-""}

fail() { printf 'session-manuelle: %s\n' "$1" >&2; exit 2; }

[[ -x $CLI ]] || fail "compilez d'abord la CLI : cargo build -p islansia-cli"
[[ -x $SETTINGS ]] || fail "compilez d'abord Paramètres : cd crates/islansia-settings && cargo build"

if [[ -n $PLEAMAR ]]; then
    [[ -x $PLEAMAR ]] || fail "ISLANSIA_PLEAMAR n'est pas exécutable : $PLEAMAR"
else
    for candidat in \
        "$ROOT/../Islansia-amont/pleamar/target/release/pleamar" \
        "$HOME/Téléchargements/Islansia-amont/pleamar/target/release/pleamar" \
        "$HOME/Islansia-amont/pleamar/target/release/pleamar" \
        "$HOME/.local/bin/pleamar" \
        /usr/local/bin/pleamar \
        /usr/bin/pleamar
    do
        if [[ -x $candidat ]]; then
            PLEAMAR=$candidat
            break
        fi
    done
fi

[[ -n $PLEAMAR ]] || fail "indiquez le binaire pleamar : ISLANSIA_PLEAMAR=/chemin/vers/pleamar"

T=$(mktemp -d "${TMPDIR:-/tmp}/islansia-manuel.XXXXXX")
mkdir -p "$T"/{home,config,data,state,cache,runtime,tmp,bin}
chmod 700 "$T/runtime"
ln -sf "$(readlink -f -- "$PLEAMAR")" "$T/bin/pleamar"
# App Paramètres sur le PATH du sandbox : le bouton de l'île la lance via
# `spawn("islansia-settings")` (passe 15) — sans ce lien, l'app n'est pas
# trouvée (le répertoire target/ de la crate n'est pas sur le PATH).
ln -sf "$(readlink -f -- "$SETTINGS")" "$T/bin/islansia-settings"

printf 'Session sandboxée : %s\n' "$T"
printf '\nLe shell pleamar apparaît sur ton bureau.\n'
printf 'Ctrl+C pour arrêter et tout nettoyer.\n\n'

# Sandbox : dossiers temporaires. Affichage : WAYLAND_DISPLAY réel = wayland-0.
export HOME="$T/home"
export XDG_CONFIG_HOME="$T/config"
export XDG_DATA_HOME="$T/data"
export XDG_STATE_HOME="$T/state"
export XDG_CACHE_HOME="$T/cache"
# XDG_RUNTIME_DIR reste celui de la session réelle : le socket Wayland
# wayland-0 s'y trouve, pleamar en a besoin pour s'afficher.
export WAYLAND_DISPLAY=wayland-0
export ISLANSIA_CLI="$CLI"
export ISLANSIA_SETTINGS="$SETTINGS"
export PATH="$ROOT:$T/bin:/usr/bin:/bin"
export LANG=C.UTF-8

# Color Engine CAVA (P2-9, passe 41) : le pont n'est PLUS lancé ici. Le
# lancement officiel `islansia.sh launch` démarre désormais islansia-cava
# APRÈS la readiness (cible tmpfs $XDG_RUNTIME_DIR/islansia-cava + lien
# symbolique state→tmpfs, record pont.pid 0600, arrêt par stop avant
# l'instance) — la mécanique tmpfs+symlink vit dans islansia.sh
# (preparer_cible_cava), en un seul endroit. colors.json SORT toujours du
# disque persistant (passe 23) : pleamar 0.4.31 ne propose AUCUN déplacement
# du dossier files (files.rs:13-23) ; son watcher mtime (files.rs:166-186)
# et files.read SUIVENT les liens symboliques, et write_atomic du pont reste
# atomique de part et d'autre — mesuré par scripts/test_cava_tmpfs.sh.
# L'île réelle en marche n'est jamais manipulée par ce script : son bac à
# sable est le sien.

# Confirme le vide (session sandboxée)
"$ROOT/islansia.sh" inventory confirm-empty 2>/dev/null || true

# Détecte les shells dans cette session (même wayland-0)
SUSPENDED=()
for name in quickshell ags ignis eww waybar pleamar; do
    while IFS= read -r pid; do
        if [[ -n $pid ]]; then
            SUSPENDED+=("$name")
        fi
    done < <(pgrep -x "$name" || true)
done

if (( ${#SUSPENDED[@]} > 0 )); then
    printf '⚠  Shell(s) détecté(s) dans cette session : %s\n' "${SUSPENDED[*]}"
    printf 'Voulez-vous les suspendre temporairement pour le test ? [o/N] '
    read -r reponse
    if [[ $reponse == [oO] || $reponse == [oO]ui ]]; then
        for name in "${SUSPENDED[@]}"; do
            printf 'Suspension de %s…\n' "$name"
            pkill -STOP -x "$name" 2>/dev/null || true
        done
        # Réactiver à la sortie
        trap 'for name in ${SUSPENDED[@]}; do pkill -CONT -x "$name" 2>/dev/null || true; done; rm -rf -- "$T"; printf "Session terminée.\n"' EXIT
        printf 'Shells suspendus. Lancement…\n\n'
    else
        printf 'Lancement annulé.\n'
        exit 0
    fi
else
    trap 'rm -rf -- "$T"; printf "Session terminée.\n"' EXIT
fi

# Lance le shell — le processus pleamar s'affiche sur wayland-0
exec "$ROOT/islansia.sh" launch
