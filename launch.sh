#!/usr/bin/env bash
# Lance l'île Islansia (shell/island.plm) avec le dernier pleamar buildé.
# Stop : pleamar --say island quit        État : pleamar --say island "get w"
set -euo pipefail

PLEAMAR="${ISLANSIA_PLEAMAR:-$HOME/Téléchargements/Islansia-amont/pleamar/target/release/pleamar}"
SCENE="${ISLANSIA_SCENE_FILE:-$(cd "$(dirname "$0")" && pwd)/shell/island.plm}"
STEM="$(basename "$SCENE" .plm)"
SOCK="${XDG_RUNTIME_DIR:?}/pleamar/${STEM}.sock"
LOG="${XDG_STATE_HOME:-$HOME/.local/state}/islansia/${STEM}.log"

[ -n "${WAYLAND_DISPLAY:-}" ] || { echo "à lancer depuis la session graphique (WAYLAND_DISPLAY absent)" >&2; exit 1; }

# Jamais par-dessus une instance existante du même stem (§4.1 spec) — refuse, ne remplace pas
if pgrep -x pleamar >/dev/null && [ -S "$SOCK" ]; then
    echo "une île '$STEM' tourne déjà — stop : $PLEAMAR --say $STEM quit" >&2; exit 1
fi
rm -f "$SOCK"   # socket orphelin après crash : ECONNREFUSED sinon (cf. quirks)

# Store de réglages persistant (spec §15.4) : le fichier est la source unique ;
# island.luau l'applique au démarrage et le suit via watcher (symlink du dossier
# de la scène, recette quirks). Idempotent : n'écrase jamais un fichier existant.
CFG_DIR="$HOME/.config/islansia"; CFG="$CFG_DIR/settings.json"
DATA_DIR="$HOME/.local/share/pleamar/$STEM"
mkdir -p "$DATA_DIR" "$CFG_DIR"
[ -f "$CFG" ] || printf '{"blur_mix":0,"halo":40,"shape_rest":0,"shape_dev":6,"attached_rest":false,"attached_dev":false,"smooth":40,"notif_backend":false}\n' > "$CFG"
ln -sfn "$CFG" "$DATA_DIR/settings.json"

# Sélection wallpaper skwd-wall → visible dans le dossier de la scène (même recette
# symlink que settings.json ; la cible n'existe qu'après un premier choix skwd-wall).
SKWD_CACHE="$HOME/.cache/skwd-wall-v2"
mkdir -p "$SKWD_CACHE"
ln -sfn "$SKWD_CACHE/last-wallpaper.json" "$DATA_DIR/last-wallpaper.json"

# Symlink sans espace vers settia pour la permission `run` de l'île (la déclaration
# tokenise sur les espaces — un chemin avec espace est indéclarable).
ROOT="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$HOME/.local/bin"
ln -sfn "$ROOT/settia/target/release/settia" "$HOME/.local/bin/settia"

mkdir -p "$(dirname "$LOG")"
nohup "$PLEAMAR" --scene "$SCENE" >"$LOG" 2>&1 & PID=$!
sleep 1
kill -0 "$PID" 2>/dev/null && [ -S "$SOCK" ] || { echo "échec au démarrage — voir $LOG" >&2; tail -5 "$LOG" >&2; exit 1; }
echo "île lancée (pid $PID, log $LOG)"
