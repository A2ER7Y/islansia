-- Logique du mode sans échec : battement de cœur + journal des niveaux.
-- Aucun titre, chemin personnel, titre musical ni contenu privé n'est
-- journalisé (§20.1 règle 8) : on journalise l'état, jamais des données.
--
-- `fact.beat` avance toutes les 2 s tant que le thread logique répond.
-- Sonde du superviseur (scène vivante) :
--   pleamar --say safe-mode "get beat"   — la valeur doit avancer entre deux
--   sondes espacées ; figée deux fois de suite = logique bloquée.

local BEATS_PER_LOG = 5  -- une ligne toutes les 10 s, pas de spam de journal

local beats = 0
every(2000, function()
    beats = beats + 1
    fact.beat = beats
    if beats % BEATS_PER_LOG == 0 then
        log("safe-mode vivant (beat " .. beats .. ")")
    end
end)

on("enter_n1", function()
    log("safe-mode: niveau N1 — avertissement affiché, cascade run_n1 déjà tentée")
end)

on("enter_n2", function()
    log("safe-mode: niveau N2 — session graphique perdue, rapport TTY écrit par la CLI")
end)
