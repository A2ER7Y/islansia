#!/usr/bin/env bash
# test_moteur_titre.sh — harnais d'assertions du moteur de titre (passe 14 :
# boucle infinie à sens unique) exécuté À TRAVERS pleamar.
#
# Le dépôt n'a pas d'interpréteur Luau autonome (luau/lua absents) : la logique
# du titre vit dans shell/island.luau (fonction de phase) et dans les
# expressions shell/island.plm (title_span/title_shift) — le seul exécuteur
# disponible est pleamar lui-même. Ce harnais génère une sonde instrumentée
# sous /tmp (le dépôt n'est jamais modifié), la lance sur un bus D-Bus PRIVÉ
# (aucun lecteur MPRIS réel ne réécrit le titre) et asserte les contrats :
#   T1 seuil    : un titre qui tient -> phase immobile à 0.5 (compact ET étendu)
#   T2 fenêtre  : title_clip_px == min(avail−marge, avail−2·(gap+len·scale))
#   T3 fondu    : title_fade_px == min(max(win·6%, 0.8%·W), 1.04%·W)
#   T4 formule  : phase == ((t−t0)·v/span + 0.5) % 1 aux instants t = 0,
#                 0.5·période, 1·période et 2.3·période (pont Luau, sans IPC)
#   T5 bornes   : 0 ≤ phase < 1 sur toute la fenêtre d'observation
#   T6 vitesse  : moyenne ≈ 90 px/s (±8) — pont Luau, horloge réelle
#   T7 wrap     : au moins un retour de boucle observé (phase repasse sous 0.5
#                 par le haut après avoir dépassé ~1)
#   T8 pause    : media.playing == 0 (aucun lecteur) pendant toute la fenêtre
#                 et la phase avance pourtant à vitesse nominale
#
# usage : scripts/test_moteur_titre.sh
# env   : ISLANSIA_PLEAMAR (binaire pleamar), WAYLAND_DISPLAY/XDG_RUNTIME_DIR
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
[[ -f $ROOT/shell/island.plm ]] || { echo "ECHEC: shell/island.plm absent"; exit 1; }

# Session Wayland réelle (défauts du projet, cf. scripts/session-manuelle.sh) :
# le bus D-Bus est PRIVÉ (dbus-run-session), le rendu passe par wayland-0.
export WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-wayland-0}
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}

T=$(mktemp -d /tmp/test_moteur_titre.XXXXXX)
trap 'rm -rf -- "$T"; [[ -n ${SONDE_PID:-} ]] && kill "$SONDE_PID" 2>/dev/null' EXIT
cp "$ROOT/shell/island.plm" "$T/sonde_test_titre.plm"
cp "$ROOT/shell/island.luau" "$T/sonde_test_titre.luau"
cp "$ROOT/shell/palette.plm" "$T/palette.plm"

# Sonde : nom unique + deux ponts de test (le .plm/.luau du dépôt n'exposent
# pas ces points — ajouts STRICTEMENT dans les copies générées).
# UNE SEULE copie (--screen) : le store de facts est GLOBAL entre les copies
# de `screens: each` (dernier écrivain gagnant, mesuré passe 13).
TEST_SCREEN=${ISLANSIA_TEST_SCREEN:-HDMI-A-2}
python3 - "$T/sonde_test_titre.plm" <<'PYEOF'
import sys
p = sys.argv[1]
src = open(p).read()
src = src.replace('scene Islansia {', 'scene SondeTestTitre {', 1)
old = '    let title_win_w = min(avail_w_title - screen.width * 1.04% - cov_w, title_win_bars)'
assert src.count(old) == 1, 'ancre title_win_w (passe 15 : fenêtre réduite de cov_w)'
src = src.replace(old, old + '\n    fact t_avail_px = 0\n    on change avail_w_title { t_avail_px = avail_w_title }', 1)
facts = '    fact title_fade_px = 0'
assert src.count(facts) == 1, 'ancre facts'
src = src.replace(facts, facts + '''
    fact tp_go = 0
    fact tp_done = 0
    fact tp_err = 1
    fact tp_lo = 0
    fact tp_hi = 0
    fact tp_speed = 0
    fact tp_wraps = 0
    fact tp_span = 0''', 1)
open(p, 'w').write(src)
PYEOF

cat >> "$T/sonde_test_titre.luau" <<'EOF'

-- ==== Pont de test (copie sonde uniquement — JAMAIS dans le dépôt) ====
-- Vérifie la fonction de phase publiée par la logique réelle ci-dessus :
-- échantillonnage à every(16) (aucun --say : chaque --say gèlerait la logique
-- 600 ms et fausserait la mesure), déclenché par fact.tp_go (posé par le
-- harnais APRÈS ses lectures de géométrie, pour une fenêtre d'observation
-- silencieuse).
local TP_V = 90
local tp_started = false
local tp_armed = false
local tp_t0 = nil              -- dernier instant où la phase observée valait 0.5
local tp_span = nil
local tp_checks = {}
local tp_lo, tp_hi = 1, 0
local tp_px, tp_dt, tp_wraps = 0, 0, 0
local tp_prev, tp_prev_t = nil, nil
every(16, function()
    local p = fact.title_phase
    if not tp_started then
        if fact.tp_go == 1 then
            tp_started = true
            last_title = nil           -- force un redémarrage propre du cycle
            restart_title()
        end
        return
    end
    if not tp_armed then
        if p == 0.5 then
            tp_t0 = os.clock()         -- le DERNIER 0.5 avant le mouvement = le départ
        else
            tp_armed = true
            tp_span = (fact.title_w_px or 0) + (fact.title_clip_px or 0) + 4 * (fact.title_fade_px or 0)
            if tp_t0 == nil or tp_span <= 1 then return end
            local T = tp_span / TP_V
            -- instants demandés : t = 0, 0.5T, 1T, 2.3T (relatifs au départ)
            local offs = { { 1, 0.0 }, { 2, 0.5 * T }, { 3, 1.0 * T }, { 4, 2.3 * T } }
            for _, o in ipairs(offs) do
                after(math.max(1, o[2] * 1000), function()
                    local got = fact.title_phase
                    local want = (((os.clock() - tp_t0) * TP_V / tp_span) + 0.5) % 1
                    tp_checks[o[1]] = { got = got, want = want }
                end)
            end
            after((2.3 * T + 0.4) * 1000, function()
                fact.tp_done = 0
                fact.tp_err = 0
                for i = 1, 4 do
                    local c = tp_checks[i]
                    if c == nil then
                        fact.tp_err = 1
                    else
                        fact.tp_done = fact.tp_done + 1
                        local d = math.abs(c.got - c.want)
                        if d > 0.5 then d = 1 - d end
                        if d > fact.tp_err then fact.tp_err = d end
                    end
                end
                fact.tp_lo = tp_lo
                fact.tp_hi = tp_hi
                fact.tp_speed = tp_dt > 0 and (tp_px / tp_dt) or 0
                fact.tp_wraps = tp_wraps
                fact.tp_span = tp_span
            end)
        end
        return
    end
    -- fenêtre d'observation : bornes, vitesse (horloge réelle), wraps
    if tp_prev ~= nil then
        local dt = os.clock() - tp_prev_t
        if dt > 0 then
            local dp = p - tp_prev
            if dp < -0.5 then
                dp = dp + 1            -- wrap avant : le mouvement reste avant
                tp_wraps = tp_wraps + 1
            end
            if dp >= -0.5 and dp < 0.5 then
                tp_px = tp_px + dp * tp_span
                tp_dt = tp_dt + dt
            end
        end
    end
    tp_prev = p
    tp_prev_t = os.clock()
    if p < tp_lo then tp_lo = p end
    if p > tp_hi then tp_hi = p end
end)
EOF

"$PLEAMAR" --check "$T/sonde_test_titre.plm" >/dev/null || { echo "ECHEC: --check sonde"; exit 1; }

rm -f "${XDG_RUNTIME_DIR:-/run/user/1000}/pleamar/sonde_test_titre.sock"
dbus-run-session -- "$PLEAMAR" --scene "$T/sonde_test_titre.plm" --no-hud \
    --screen "$TEST_SCREEN" --seconds 120 \
    > "$T/journal.log" 2>&1 &
SONDE_PID=$!
for _ in $(seq 1 40); do
    grep -q "running in" "$T/journal.log" 2>/dev/null && break
    sleep 0.25
done
sleep 1

FAILS=0
say()  { "$PLEAMAR" --say sonde_test_titre "$@" >/dev/null 2>&1; }
get()  { "$PLEAMAR" --say sonde_test_titre "get $1" 2>/dev/null | tail -1; }
check() { # check <nom> <obtenu> <attendu> <tolerance>
    local ok
    ok=$(python3 -c "print('OK' if abs(($2)-($3)) <= $4 else 'KO')")
    if [[ $ok == OK ]]; then echo "PASS $1 (=$2)"; else echo "FAIL $1: obtenu=$2 attendu=$3"; FAILS=$((FAILS+1)); fi
}

LONG='Un titre de test suffisamment long pour deborder de la fenetre du titre (fin)'
SHORT='Mme Pavoshko'
sleep 1
say "fact mode 1"; sleep 0.7

# ---- T1 en compact : un titre qui tient est immobile au centre ----
say "text media.title $SHORT"; sleep 1.5
P1=$(get title_phase)
sleep 1.2
P2=$(get title_phase)
check "T1a seuil compact (phase immobile à 0.5)" "$P1" 0.5 0.01
check "T1b immobilité dans le temps" "$P2" "$P1" 0.001

# ---- T2 + T3 en compact : fenêtre (règle cava) et fondu ----
say "text media.title $LONG"; sleep 3
WIN=$(get title_clip_px); FADE=$(get title_fade_px); AV=$(get t_avail_px); SW=$(get screen.width)
check "T2a fenêtre compacte = règle cava" "$WIN" \
    "$(python3 -c "print(min($AV-$SW*0.0104, $AV-2*($SW*0.001+$SW*0.015*0.45+$SW*0.001)))")" 0.5
check "T3a fondu compact = min(max(win·6%, 0.8%·W), 1.04%·W)" "$FADE" \
    "$(python3 -c "print(min(max($WIN*0.06, $SW*0.008), $SW*0.0104))")" 0.5

# ---- T4..T8 : fenêtre d'observation silencieuse (aucun --say) ----
say "fact tp_go 1"
sleep 22
DONE=$(get tp_done); ERR=$(get tp_err); LO=$(get tp_lo); HI=$(get tp_hi)
SPD=$(get tp_speed); WRAPS=$(get tp_wraps); SPAN=$(get tp_span); PLAYING=$(get media.playing)
if [[ "$DONE" == 4 ]]; then echo "PASS T4a 4 instants échantillonnés (t=0, 0.5T, 1T, 2.3T)"; else echo "FAIL T4a: tp_done=$DONE"; FAILS=$((FAILS+1)); fi
check "T4b phase == ((t−t0)·v/span + 0.5) % 1 aux 4 instants (err max)" "$ERR" 0 0.02
if python3 -c "exit(0 if $LO >= 0 and $HI < 1 else 1)"; then
    echo "PASS T5 bornes (phase $LO..$HI dans [0,1[)"
else
    echo "FAIL T5 bornes: phase $LO..$HI"; FAILS=$((FAILS+1))
fi
check "T6 vitesse moyenne (px/s)" "$SPD" 90 8
if [[ $WRAPS -ge 1 ]]; then echo "PASS T7 wrap observé ($WRAPS retour(s) de boucle, span=$SPAN)"; else echo "FAIL T7: aucun wrap"; FAILS=$((FAILS+1)); fi
if [[ "$PLAYING" == 0 || "$PLAYING" == false ]]; then
    echo "PASS T8 aucun état de lecture (media.playing=$PLAYING) et vitesse nominale"
else
    echo "FAIL T8: media.playing=$PLAYING sur le bus privé"; FAILS=$((FAILS+1))
fi

# ---- T1/T2/T3 en développé ----
say "fact expanded true"; sleep 2.5
say "text media.title $SHORT"; sleep 1.5
P1=$(get title_phase)
sleep 1.2
P2=$(get title_phase)
check "T1c seuil étendu (phase immobile à 0.5)" "$P1" 0.5 0.01
check "T1d immobilité dans le temps (étendu)" "$P2" "$P1" 0.001
say "text media.title $LONG"; sleep 3
WIN=$(get title_clip_px); FADE=$(get title_fade_px); AV=$(get t_avail_px)
check "T2b fenêtre étendue = règle cava" "$WIN" \
    "$(python3 -c "print(min($AV-$SW*0.0104, $AV-2*($SW*0.001+$SW*0.015+$SW*0.001)))")" 0.5
check "T3b fondu étendu = min(max(win·6%, 0.8%·W), 1.04%·W)" "$FADE" \
    "$(python3 -c "print(min(max($WIN*0.06, $SW*0.008), $SW*0.0104))")" 0.5
say "fact expanded false"

say "quit"; sleep 1
grep -q "runtime error" "$T/journal.log" && { echo "FAIL erreur runtime Luau"; FAILS=$((FAILS+1)); }

echo "----"
if [[ $FAILS -eq 0 ]]; then echo "test_moteur_titre : TOUT PASSE"; exit 0
else echo "test_moteur_titre : $FAILS échec(s)"; exit 1; fi
