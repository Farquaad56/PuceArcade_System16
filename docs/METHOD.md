# Méthode (reprise de PuceArcade CPS1, éprouvée sur ~85 cartes)
| Problème d'un petit modèle | Réponse |
|---|---|
| Contexte 135k | Une carte = une session ; lectures listées par plages ; budget calculé dans chaque en-tête |
| Hallucination matérielle | docs/spec digérées par Claude depuis MAME 0.287 ; sources dans ref/ |
| Interfaces qui dérivent | s16-common et les types de romsets écrits en amont ; signatures gelées dans ARCHITECTURE.md ; Cargo.toml déjà complets |
| « Ça compile donc c'est bon » | Valeurs de test exactes dans les cartes ; golden MAME |
| Réécriture de gros fichiers | Réutilisation par Copy-Item des modules validés du CPS1 (ref/cps1/) |
| Oubli entre sessions | STATE.md, cases à cocher |
## Leçons du CPS1 intégrées aux cartes
Frontières de trame absolues (T401) ; rendu AVANT l'IRQ (T402) ; vecteurs de reset des tests en 0/4 (T401) ;
vérifier que les tests d'un nouveau module s'exécutent ; une carte d'oracle n'est done que si sa commande passe ;
dérivations serde dès la création des structures (sinon la carte savestate explose).
## Découpage
≤ ~250 lignes de Rust écrites à la main par carte, ≤ 4 sous-tâches compilables seules. Une carte trop grosse : `Txxx` + `Txxxb`.
