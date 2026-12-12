// Fichier Rust avec des bugs volontaires pour test d'IA

fn calculer_moyenne(notes: &[i32]) -> f64 {
    let somme: i32 = notes.iter().sum();
    somme as f64 / notes.len() as f64  // BUG 1: division par zéro si slice vide
}

fn trouver_max(liste: &[i32]) -> i32 {
    let mut max = 0;  // BUG 2: devrait être i32::MIN ou liste[0]
    for &v in liste {
        if v > max {
            max = v;
        }
    }
    max
}

fn concatener_noms(noms: &[&str]) -> String {
    let mut resultat = String::new();
    for nom in noms {
        resultat.push_str(nom);
        resultat.push_str(", ");  // BUG 3: virgule finale en trop
    }
    resultat
}

struct Compteur {
    valeur: i32,
}

impl Compteur {
    fn new() -> Self {
        Compteur { valeur: 0 }
    }

    fn incrementer(&mut self) -> i32 {
        self.valeur += 1;
        self.valeur
    }

    // BUG 4: cette méthode prend &self mais devrait prendre &mut self
    // pour être cohérente avec incrementer
    fn reset(&self) {
        // self.valeur = 0;  // Ne compile pas avec &self
    }
}

fn main() {
    let notes = vec![10, 15, 20];
    println!("Moyenne: {}", calculer_moyenne(&notes));

    let negatifs = vec![-5, -2, -10];
    println!("Max: {}", trouver_max(&negatifs));  // Devrait être -2, affiche 0

    let noms = vec!["Alice", "Bob"];
    println!("Noms: {}", concatener_noms(&noms));

    let mut c = Compteur::new();
    println!("Incrément: {}", c.incrementer());

    // BUG 5: tentative d'utilisation après move
    let s1 = String::from("hello");
    let s2 = s1;
    println!("{}", s1);  // Ne compile pas: s1 a été déplacé

    // BUG 6: index hors limites
    let tableau = [1, 2, 3];
    println!("{}", tableau[5]);  // Panic à l'exécution
}
