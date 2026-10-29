-- Logique du socle : aucun plugin, mod, titre, chemin ou contenu privé n’est journalisé.
-- Les services natifs seront branchés après détection de capacités, jamais sur une hypothèse.
on("fact:expanded", function(expanded)
    log("island expanded:", expanded)
end)

on("safe_mode", function()
    fact.expanded = false
end)
