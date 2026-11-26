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
#   T9 span     : NON-DÉSYNCHRONISATION (passe 49, P3-9 — le span a UNE source,
#                 la scène) :
#     T9a/T9b   fact.title_span_px (publié par les règles de la scène) ==
#               title_w_px + title_clip_px + 4·title_fade_px, compact ET étendu
#               — le span que consomme le Luau est bien celui de la scène ;
#     T9c       STRUCTURE : island.luau lit fact.title_span_px et ne recopie
#               AUCUNE formule de span (l'ancien `current_span()` recalculait
#               texte+fenêtre+4×fondu — double source supprimée passe 49 ;
#               divergence mesurée sonde P2 : 94.15 px/s rendus pour une scène
#               *6 vs Luau *4, invisible au harnais d'alors) ;
#     T10a/T10b AUTO-RÉPARATION du pont : title_span_px effacé (--say fact … 0)
#               → le Luau bascule title_span_req → la règle de la scène
#               republie (≤ 1 tour de poll) et le cycle repart — le pont
#               scène→Luau ne peut pas rester cassé silencieusement.
#   T11 cycle   (passe 53, P3-19) : le timer 60 Hz du titre ne tourne QUE si le
#               titre est rendu (`mode == 1 and media.length > 0`, island.plm) —
#               T11a hors piste : phase figée au centre ; T11b piste réinjectée
#               (faux MPRIS allégé : media.length via --say, le service ne
#               re-publie que sur événement) : le cycle repart ; T11c hors mode
#               lecteur : figé. RED mesuré avant lot (sonde /tmp, code d'alors) :
#               la phase AVANÇAIT à vide (0.7406→0.9184 avec length 0 ;
#               0.1482→0.3239 hors mode lecteur) — l'annulation amont existe
#               (cancel(id), pleamar logic_luau.rs:998), option (a) du lot.
#   T4/T6 sont désormais calculés avec le span CANONIQUE (fact.title_span_px) :
#   si le Luau utilisait un span différent de celui de la scène, l'erreur de
#   phase T4b explose (≈ 0.1 sur 2.3·T pour le cas *6/*4 de la sonde P2).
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
# Passe 47 — la sortie demandée est VÉRIFIÉE avant le lancement (piège passe 39 :
# un nom qui ne correspond à AUCUNE sortie lance une instance vivante 0 surface,
# « waiting for one to appear », et toutes les lectures --say rendent des valeurs
# initiales — jamais un vert mensonger). LECTURE SEULE du bureau réel.
if command -v kscreen-doctor >/dev/null 2>&1 && [[ -n ${WAYLAND_DISPLAY:-} && -n ${XDG_RUNTIME_DIR:-} && -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]; then
    # kscreen-doctor colore sa sortie (séquences ANSI constatées passe 47 :
    # « \033[01;32mOutput: \033[0;0m1 DP-3 ») — le strip doit précéder tout
    # grep, sinon « Output: [0-9]+ » ne matche jamais.
    LISTE_SORTIES=$(kscreen-doctor -o 2>&1 | sed -E 's/\x1b\[[0-9;]*m//g' | grep "Output:" || true)
    # Reprise : kscreen-doctor est parfois muet (course au démarrage de KWin,
    # constaté passe 47) — on ne refuse que s'il RÉPOND sans la sortie demandée.
    [[ -n $LISTE_SORTIES ]] || LISTE_SORTIES=$(kscreen-doctor -o 2>&1 | sed -E 's/\x1b\[[0-9;]*m//g' | grep "Output:" || true)
    if [[ -n $LISTE_SORTIES ]] && ! echo "$LISTE_SORTIES" | grep -Eq "Output: [0-9]+ ${TEST_SCREEN}([[:space:]]|$)"; then
        echo "ECHEC: sortie '$TEST_SCREEN' absente du bureau réel (kscreen-doctor -o) — harnais refusé (fail-fast, piège passe 39 : instance vivante 0 surface)"; exit 1
    fi
    # kscreen muet/illisible : pas de conclusion anticipée — la vérification
    # du journal après lancement reste l'autorité (fail-fast de toute façon).
fi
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
            restart_title()            -- redémarrage propre du cycle
                                   -- (passe 38 : la déduplication vit dans le
                                   -- diff du tick — plus de last_title)
        end
        return
    end
    if not tp_armed then
        if p == 0.5 then
            tp_t0 = os.clock()         -- le DERNIER 0.5 avant le mouvement = le départ
        else
            tp_armed = true
            -- PASSE 49 (P3-9) : le span de référence est le fact CANONIQUE
            -- publié par la scène (title_span_px) — plus la reconstruction
            -- texte+fenêtre+4×fondu, qui ne pouvait pas voir une divergence
            -- scène/Luau (auto-cohérente avec la formule du Luau, sonde P2).
            -- Si le pont est cassé (fact absent/0), le pont ne s'arme pas :
            -- tp_done reste 0 et T4a échoue — jamais de vert mensonger.
            tp_span = fact.title_span_px
            if tp_t0 == nil or tp_span == nil or tp_span <= 1 then return end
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

# Passe 47 — l'attachement est VÉRIFIÉ depuis le journal : la ligne
# « render · surface 0 on <sortie> · W×128 » est la preuve que la sonde est
# SUR la sortie demandée. Sans surface (piège passe 39) ou attachée
# ailleurs (ordre des sorties changé au retour d'un câble), le harnais
# s'arrête TOUT DE SUITE — jamais de vert mensonger sur des valeurs initiales.
SURFACE_LINE=""
for _ in $(seq 1 24); do
    SURFACE_LINE=$(grep -m1 "surface 0 on " "$T/journal.log" 2>/dev/null || true)
    [[ -n $SURFACE_LINE ]] && break
    sleep 0.25
done
if [[ -z $SURFACE_LINE ]]; then
    echo "ECHEC: aucune surface placée en 6 s — instance vivante 0 surface (piège passe 39) ; sortie demandée: $TEST_SCREEN"
    echo "---- journal ----"; tail -5 "$T/journal.log"
    exit 1
fi
if ! echo "$SURFACE_LINE" | grep -q "surface 0 on ${TEST_SCREEN} "; then
    ATTACHEE=$(echo "$SURFACE_LINE" | sed -E 's/.*surface 0 on ([^ ]+).*/\1/')
    echo "ECHEC: sonde attachée à '$ATTACHEE' au lieu de '$TEST_SCREEN' (fail-fast) — $SURFACE_LINE"
    exit 1
fi
W_JOURNAL=$(echo "$SURFACE_LINE" | sed -E 's/.*surface 0 on [^ ]+ · ([0-9]+)×[0-9]+.*/\1/')
echo "PASS T0 attachement vérifié: $SURFACE_LINE"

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
# Passe 53 (P3-19) — fausse piste : media.length injecté via --say. C'est un
# fait de service et le bus est PRIVÉ sans lecteur : le service media ne
# re-publie que sur un événement MPRIS, l'injection tient (mesuré sonde). Le
# titre n'est rendu qu'en `mode == 1 and media.length > 0` : T4..T8 exigent
# cet état visible pour que le moteur tourne ; T11 le bascule (cycle de vie).
say "fact media.length 180"; sleep 0.3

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
WPX=$(get title_w_px); SPANPX=$(get title_span_px)
# Passe 47 — cohérence largeur : la surface du journal et screen.width lu par
# --say doivent décrire le MÊME écran (store global, une seule copie).
if [[ "$W_JOURNAL" != "$SW" ]]; then
    echo "FAIL T0b cohérence largeur: journal=$W_JOURNAL vs screen.width=$SW"; FAILS=$((FAILS+1))
else
    echo "PASS T0b cohérence largeur ($SW px)"
fi
check "T2a fenêtre compacte = règle cava" "$WIN" \
    "$(python3 -c "print(min($AV-$SW*0.0104, $AV-2*($SW*0.001+$SW*0.015*0.45+$SW*0.001)))")" 0.5
check "T3a fondu compact = min(max(win·6%, 0.8%·W), 1.04%·W)" "$FADE" \
    "$(python3 -c "print(min(max($WIN*0.06, $SW*0.008), $SW*0.0104))")" 0.5
# Passe 49 (P3-9) — NON-DÉSYNCHRONISATION : le span publié par la scène est
# exactement la somme de ses composantes au même instant. Toute dérive de la
# formule de la scène (ou un pont incomplet) rend cette égalité fausse.
check "T9a NON-DÉSYNC compact: title_span_px == texte + fenêtre + 4×fondu" "$SPANPX" \
    "$(python3 -c "print($WPX + $WIN + 4*$FADE)")" 0.5

# ---- T4..T8 : fenêtre d'observation silencieuse (aucun --say) ----
# Passe 47 — la durée d'observation est DÉRIVÉE de la géométrie réelle lue ;
# PASSE 49 (P3-9) — elle l'est désormais depuis le span CANONIQUE publié par
# la scène (fact.title_span_px ; anciennement reconstruit texte+fenêtre+4×fondu,
# reconstruction aveugle à une divergence scène/Luau — sonde P2). T = span/90
# px/s ; le pont publie à 2.3·T + 0.4 s. L'ancien `sleep 22` codé en dur ne
# tenait que sur 1920 (span 828 px → 21.6 s, marge 0,43 s) ; sur 2560 (fenêtre
# 160, fondu
# 20.5 → span 888.6 px) la publication tombe à 23.1 s — c'est l'exacte cause
# des 4 échecs T4a/T4b/T6/T7 constatés après l'hotplug HDMI-A-2 (sonde alors
# épinglée DP-3 par ISLANSIA_TEST_SCREEN) : le pont, LUI, publiera tp_done=4,
# err≈0.0008, 90.0 px/s et 2 wraps à t+23 s (mesuré passe 47, diag 3).
# Passe 49 — si le span canonique n'est pas publié, FAIL-FAST (jamais de
# fenêtre d'observation sur des valeurs initiales).
ATTENTE=$(python3 - "$SPANPX" <<'PYEOF'
import sys
try:
    span = float(sys.argv[1])
except ValueError:
    sys.exit(1)
print(round(2.3 * span / 90 + 2.5))
PYEOF
) || ATTENTE=""
if [[ -z $ATTENTE || $ATTENTE -lt 6 ]]; then
    echo "ECHEC: fenêtre d'observation indéterminable (title_span_px='$SPANPX' — span canonique non publié ?)"; exit 1
fi
echo "PASS T0c fenêtre d'observation dérivée: ${ATTENTE}s (span canonique lu)"
say "fact tp_go 1"
sleep "$ATTENTE"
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
WPX=$(get title_w_px); SPANPX=$(get title_span_px)
check "T2b fenêtre étendue = règle cava" "$WIN" \
    "$(python3 -c "print(min($AV-$SW*0.0104, $AV-2*($SW*0.001+$SW*0.015+$SW*0.001)))")" 0.5
check "T3b fondu étendu = min(max(win·6%, 0.8%·W), 1.04%·W)" "$FADE" \
    "$(python3 -c "print(min(max($WIN*0.06, $SW*0.008), $SW*0.0104))")" 0.5
check "T9b NON-DÉSYNC étendu: title_span_px == texte + fenêtre + 4×fondu" "$SPANPX" \
    "$(python3 -c "print($WPX + $WIN + 4*$FADE)")" 0.5

# ---- T10 : AUTO-RÉPARATION du pont span (passe 49, P3-9) ----
# Effacement SIMULÉ du fact (l'état exact d'un premier chargement à chaud, où
# aucune règle `on change` ne tire) : sans le poke du Luau, le span resterait
# 0 et le titre resterait figé au centre jusqu'au prochain changement de
# texte/fenêtre. Attendu : advance/poll bascule title_span_req → la règle
# `on change title_span_req` de la scène republie → le cycle repart, en moins
# de deux tours de poll (~1 s).
say "fact title_span_px 0"; sleep 1.8
SPAN2=$(get title_span_px)
check "T10a span republié par la règle de requête (poke Luau)" "$SPAN2" \
    "$(python3 -c "print($WPX + $WIN + 4*$FADE)")" 0.5
PH1=$(get title_phase); sleep 1.2; PH2=$(get title_phase)
if python3 -c "
d = abs(($PH2) - ($PH1))
d = min(d, 1 - d)
exit(0 if d > 0.01 else 1)"; then
    echo "PASS T10b cycle reparti après réparation (phase $PH1 -> $PH2)"
else
    echo "FAIL T10b: phase figée ($PH1 -> $PH2) — le pont span ne se répare pas"; FAILS=$((FAILS+1))
fi

# ---- T11 : CYCLE DE VIE du timer (passe 53, P3-19) ----
# Le titre n'est rendu qu'en `mode == 1 and media.length > 0` (island.plm).
# Hors de cet état, le timer 60 Hz est ANNULÉ (cancel(id), amont) et la phase
# reste posée au centre par stop_title_scroll. RED mesuré avant lot : voir
# l'en-tête (la phase avançait à vide). T11b couvre le re-démarrage au retour
# de piste (sondage every(500) / restart_title du diff du tick passe 38) et le
# garde `if scroll_timer then return end` interdit le double départ (T4b, qui
# exige la formule exacte pendant toute la fenêtre, l'épingle de fait).
say "fact media.length 0"; sleep 1.2
PA=$(get title_phase); sleep 1.3; PB=$(get title_phase)
check "T11a hors piste: phase immobile" "$PB" "$PA" 0.001
check "T11a hors piste: repos au centre" "$PB" 0.5 0.01
say "fact media.length 180"; sleep 1.5
PC=$(get title_phase); sleep 1.3; PD=$(get title_phase)
if python3 -c "
d = abs(($PD) - ($PC))
d = min(d, 1 - d)
exit(0 if d > 0.01 else 1)"; then
    echo "PASS T11b piste injectée: cycle reparti ($PC -> $PD)"
else
    echo "FAIL T11b: phase figée ($PC -> $PD) — pas de re-démarrage au retour de piste"; FAILS=$((FAILS+1))
fi
say "fact mode 0"; sleep 1.2
PE=$(get title_phase); sleep 1.3; PF=$(get title_phase)
check "T11c hors mode lecteur: phase immobile" "$PF" "$PE" 0.001
say "fact mode 1"

# ---- T9c : STRUCTURE — une seule formule de span (passe 49, P3-9) ----
# Le Luau doit LIRE le fact canonique et ne plus recopier l'addition
# (texte+fenêtre+4×fondu) : la recopie est la double source de vérité que la
# passe 49 supprime (divergence rendue mesurable : sonde P2, 94.15 px/s).
if grep -q 'fact\.title_span_px' "$ROOT/shell/island.luau" \
   && ! grep -Eq 'title_w_px or 0\) \+ \(fact\.title_clip_px|4 \* \(fact\.title_fade_px' "$ROOT/shell/island.luau" \
   && grep -q 'fact title_span_px = 0' "$ROOT/shell/island.plm" \
   && grep -q 'title_span_px = title_span' "$ROOT/shell/island.plm"; then
    echo "PASS T9c source unique (le Luau lit fact.title_span_px, aucune formule recopiée)"
else
    echo "FAIL T9c: double source de vérité du span (formule recopiée dans island.luau ou pont absent)"; FAILS=$((FAILS+1))
fi
say "fact expanded false"

say "quit"; sleep 1
grep -q "runtime error" "$T/journal.log" && { echo "FAIL erreur runtime Luau"; FAILS=$((FAILS+1)); }

echo "----"
if [[ $FAILS -eq 0 ]]; then echo "test_moteur_titre : TOUT PASSE"; exit 0
else echo "test_moteur_titre : $FAILS échec(s)"; exit 1; fi
