# STATE — journal de passation (garder < 150 lignes ; au-delà, résumer les entrées anciennes)
## Phase courante
P0 Fondations. Prochaine carte : T000.
## Fait
- (conception, Claude, 2026-11-28) workspace de 10 crates qui compilent ; s16-common complet (testé) ; s16-cart : romset.rs + romsets_data.rs
  généré (shinobi, shinobi1d, shinobi5, shinobi2d, shinobi6) ; specs 00-05 ; ADR 001-003 ; ref/ (MAME 0.287 tag mame0287, copies du projet CPS1) ;
  tools/gen_romsets.py, tools/check_roms.py, tools/mame_golden.ps1 ; cartes tasks/.
- (T000, rust-dev, 2026-11-28) dépôt git initialisé avec remote origin ; gate OK (fmt, clippy, tests) ; smoke tests dans les 7 crates vides ;
  tools/check_metrics.ps1 copié et testé (détection de régression vérifiée). Prochaine carte : T001.
