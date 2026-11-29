# Performances (T801)

Mesure : `cargo run --release -p s16-core --example bench` (3600 trames, pièce à la trame 900,
start à la trame 960). Objectif : 120 trames/s au moins (la borne tourne à 60,05 trames/s).

| Machine | Jeu | Trames/s | Part du rendu | CRC trame 3600 |
|---|---|---|---|---|
| PC de développement (Windows, Rust 1.98.1) | shinobi | 157,1 | 27,6 % | 9BDE569B |
| PC de développement (Windows, Rust 1.98.1) | shinobi5 | 143,9 | 26,2 % | 9BDE569B |
| Conteneur Linux 2 cœurs (Rust 1.97.0) | shinobi | 86,0 | 28,2 % | 9BDE569B |
| Conteneur Linux 2 cœurs (Rust 1.97.0) | shinobi5 | 82,3 | 27,1 % | 9BDE569B |

- Objectif atteint sur le PC. Il ne l'est pas sur la machine lente (conteneur) : la marge
  dépend du processeur. Pas de carte d'optimisation tant que le PC suffit.
- Le rendu pèse un peu plus du quart du temps ; le reste va aux processeurs et au son.
  Le rendu est refait à part pour être chronométré : la part affichée est une estimation.
- Le CRC est identique entre deux passes et entre les deux machines. Les deux jeux donnent la
  même image à la trame 3600.
