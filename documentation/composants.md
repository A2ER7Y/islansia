# Registre des composants créés pour le projet (v1.0.a — non vérifié)

> R2 : version `.a` = non vérifiée par l'utilisateur. Les noms proposés suivent la
> convention de la famille (suffixe `-tia`, comme settia/omnitia/androitia) ; leur
> validation revient à l'utilisateur.
>
> Deux buts : ① repérer ce qui peut partir dans un GitHub à part (outil réutilisable
> hors Islansia, contribution amont, licence autonome) ; ② nommer chaque composant.

| Nom proposé | Composant | Chemin | Nature | Rôle | GitHub à part ? | Statut |
|---|---|---|---|---|---|---|
| **Captia** | Outil de mesure pixel d'écran | `tools/screen-pixel/` (Rust, cargo) | Outil autonome | mean/std/luma par rect/grille + `--save` PNG via l'API KWin ScreenShot2 (pipe fd, brut RGBA8888) | **Oui** — générique, utile à tout projet KDE/Wayland, zéro dépendance Islansia | livré, mesures faites (12/12) |
| **Kwinshot** | Backend capture KWin de pleamar | `pleamar/src/platform/kwin_screenshot.rs` (+ fallback `wayland.rs`, `capture.rs`) | Patch amont pleamar | capture backdrop (lens) + repli `capture.pixel` via D-Bus ScreenShot2 quand wlr-screencopy/ext-image-copy-capture absents | **Oui, comme PR amont** — corrige une lacune de pleamar sur Plasma, bénéficie à tous les utilisateurs de pleamar sous KDE | livré et mesuré (lens vivant, capture.pixel ok) |
| **Bantia** | Banc de sondes | `shell/probe_audio.plm` · `probe_notifications.{plm,luau}` · `probe_blur.{plm,luau}` · `probe_stripes.plm` | Bancs de test | vérification par exécution des services (audio, notifs, blur) et mires de mesure | Non — outillage interne du projet | livré |
| settia | App Paramètres | `settia/` (Rust/iced 0.14) | App | réglages de l'île, persistance JSON, sync « Fusion glass » → BlurStrength DX, voile/blur/coins arrondis | Possible un jour (déjà un crate autonome) | existant, enrichi 12/12 |
| — (scène, pas un composant) | Île | `shell/island.{plm,luau}` | Scène pleamar + logique | shell : horloge, lecteur (L1), notifs, halo, verre | Non — c'est le produit lui-même | en cours |

## Notes de nommage

- **Captia** : *capture* + `-tia`. Pair naturel de settia (l'un règle, l'autre mesure).
- **Kwinshot** : *KWin* + *screenshot*. Nom court du backend ; reste dans pleamar en
  attendant la PR amont.
- **Bantia** : *banc* (de test) + `-tia`. Regroupe les sondes actuelles et futures.
- Les sondes restent des fichiers internes : le nom sert à les désigner collectivement
  (« le banc Bantia »), pas à créer un dépôt.

## Règles associées

- Tout nouveau composant créé est ajouté ici au moment de sa création (nom, chemin,
  nature, rôle, sortabilité GitHub, statut).
- Un composant « GitHub à part = Oui » doit être buildable/testable seul (son propre
  `cargo test` ou protocole de mesure documenté) avant extraction.
- Aucun composant n'est publié ou extrait sans accord explicite de l'utilisateur.
