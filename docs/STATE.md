# STATE — journal de passation (garder < 150 lignes ; au-delà, résumer les entrées anciennes)
## Phase courante
P0 Fondations. Prochaine carte : T000.
## Fait
- (conception, Claude, 2026-11-28) workspace de 10 crates qui compilent ; s16-common complet (testé) ; s16-cart : romset.rs + romsets_data.rs
  généré (shinobi, shinobi1d, shinobi5, shinobi2d, shinobi6) ; specs 00-05 ; ADR 001-003 ; ref/ (MAME 0.287 tag mame0287, copies du projet CPS1) ;
  tools/gen_romsets.py, tools/check_roms.py, tools/mame_golden.ps1 ; cartes tasks/.
- (T000, rust-dev, 2026-11-28) dépôt git initialisé avec remote origin ; gate OK (fmt, clippy, tests) ; smoke tests dans les 7 crates vides ;
  tools/check_metrics.ps1 copié et testé (détection de régression vérifiée). Prochaine carte : T001.
- (T001, rust-dev, 2026-11-28) test de fumée CPU copié depuis CPS1 vers s16-core ; les 3 tests passent sans retouche (m68k reset/move/stop, m68k wait states, z80 step API). Prochaine carte : T002.
- (T002, rust-dev, 2026-11-28) s16-testkit golden.rs copié depuis CPS1 avec adaptation dimensions 320x224 ; 7 tests passent (load_png, diff_frame identique/1 pixel/taille incorrecte, write_diff_ppm, golden_dir). Gate OK. Prochaine carte : T003.
- (T003, rust-dev, 2026-11-28) s16-cart error.rs et config.rs créés depuis CPS1 avec adaptation System 16 ; CartError avec variantes spécifiques (MissingFile{set,file,crc}, BadSize, BadCrc, OutOfRegion) ; Config::parse/load avec s16.toml, DIPs dsw1/dsw2, défaut game="shinobi" ; 5 tests config passent. Gate OK. Prochaine carte : T100.
- (T100, rust-dev, 2026-11-28) s16-cart source.rs créé depuis CPS1 avec adaptation System 16 ; DirSource/ZipSource/ChainSource/sources_for implémentés ; repli CRC+taille récursif sur sous-dossiers (déterministe, tri par chemin) ; 10 tests source passent. Gate OK. Prochaine carte : T200.
- (T101, rust-dev, 2026-11-28) s16-cart regions.rs créé avec build_region(set, region, src, allow_bad_crc) ; implémente Bytes/Byte16/Continue selon spec 05 §Construction ; validation taille fichier et CRC ; erreurs OutOfRegion/BadSize/BadCrc/Config(Continue sans fichier) ; 5 tests passent. Gate OK (fmt/clippy/tests workspace). Prochaine carte : T200.
- (T102, rust-dev, 2026-11-28) s16-cart game.rs + dips.rs créés ; Game struct avec toutes les régions ; load_game(cfg, name) charge un jeu complet via sources_for et build_region ; supported_games() retourne les 5 variantes Shinobi ; dips.rs décrit les 6 switches DSW2 de Shinobi (Cabinet, Demo Sounds, Lives, Difficulty, Bullet Speed, Language) + DSW1 monnayeurs ; test ROM ignoré passe avec --include-ignored (tous les jeux chargés depuis shinobi.zip via héritage parent). Gate OK. Prochaine carte : T200.
- (T200, rust-dev, 2026-11-28) s16-bus i8255.rs créé ; PPI Intel 8255 avec mode set, BSR, mode 0 et mode 1 sortie A strobée ; structure Ppi { control, latch[3], obf, inte_a } ; write(reg,v)->PpiOut, read(reg), pc6_w(level) ; port_c_out() gère OBF/INTR en mode 1 ; 4 tests passent (mode0_port_b_and_c, mode1_output_a_strobe, bsr_bit_set_reset, mode1_inte_a_via_bsr). Gate OK. Prochaine carte : T201.
