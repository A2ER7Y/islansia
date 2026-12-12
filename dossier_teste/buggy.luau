-- Fichier Luau avec des bugs volontaires pour test d'IA

local function calculerMoyenne(notes: {number}): number
	local somme = 0
	for i = 0, #notes do  -- BUG 1: les tableaux Luau commencent à 1, pas 0
		somme = somme + notes[i]
	end
	return somme / #notes  -- BUG 2: division par zéro si le tableau est vide
end

local function trouverMax(liste: {number}): number
	local max = 0  -- BUG 3: devrait être -math.huge ou liste[1]
	for _, v in ipairs(liste) do
		if v > max then
			max = v
		end
	end
	return max
end

local function concatenerNoms(noms: {string}): string
	local resultat = ""
	for i = 1, #noms do
		resultat = resultat .. noms[i] .. ", "  -- BUG 4: virgule finale en trop
	end
	return resultat
end

local compteur = 0
local function incrementer(): number
	compteur = compteur + 1
	return compteur
end

-- BUG 5: variable globale non déclarée (fuite de portée)
function resetCompteur()
	compteur = 0
end

-- Tests (certains vont échouer)
print("Moyenne:", calculerMoyenne({10, 15, 20}))
print("Max:", trouverMax({-5, -2, -10}))  -- Devrait retourner -2, retourne 0
print("Noms:", concatenerNoms({"Alice", "Bob"}))
print("Incrément:", incrementer())
resetCompteur()
