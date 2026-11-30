# STATE — journal de passation (garder < 150 lignes ; au-delà, résumer les entrées anciennes)
## Phase courante
Projet terminé : les 58 cartes sont faites. Restent les vérifications listées dans docs/QUESTIONS.md.
## Fait
- (protection MC-8123, Claude, 2026-11-30) 149 jeux jouables : shinobi3, shinobi4, altbeast2, altbeast4, aliensyn7,
  cencourt. Seul le Z80 son est chiffré (32 Ko fixes) : s16-bus/mc8123.rs (port de ref/mame-sega/mc8123.cpp) ;
  SoundIo::opcode_read sert les cycles M1 (puce-z80 non modifiée). Protection::Mc8123 ; clé dans la région « key ».
  VÉRIFIÉ : empreintes sur toutes les combinaisons, égales à celles du C++ de MAME compilé ; les 32 Ko déchiffrés
  des 5 jeux ayant un équivalent en clair se retrouvent tous dans sa ROM son ; fumée ; partie de 12 000 images
  (images et volume sonore par seconde comme l'équivalent en clair ; cencourt, prototype, n'en a pas).
  NON VÉRIFIÉ : écoute, cencourt à plusieurs en match, sauvegarde sur ces ROM, comparaison avec MAME en marche.
- (les 12 autres jeux i8751, Claude, 2026-11-29) 143 jeux jouables. 16B vrai MCU : ddux1, goldnaxe, goldnaxe2, tturfu,
  wrestwar (aucun code nouveau). Simulés comme MAME (s16-core/mcu_sim.rs, Protection::I8751Sim) : tturf, wb3 (MCU
  jamais lu), dumpmtmt. 16A vrai MCU (s16-core/mcu16a.rs ; sauvegarde HwState::Mcu16A) : bodyslam, quartet, quarteta,
  quartet2. Commandes Controls::Quartet (4 pièces dans Panel). Lecture ROM par le MCU (modes 5-7) : octets de chaque mot
  échangés, déduit de MAME. Deux défauts du cœur MCS-51 corrigés : MOVX @Ri met P2 en poids fort ; P3.2 / P3.3
  suivent INT0 / INT1 (sans cela le chrono de bodyslam restait à 3:00).
  VÉRIFIÉ : essai de fumée ; partie de 12 000 images des 12 jeux, captures regardées ; tturf identique à tturfu et
  quartet2 à quartet2a en jeu ; chrono de bodyslam proche de celui simulé de dumpmtmt ; non-régression (fumée) des 143 jeux OK ; longue partie altbeast / altbeast5d refaite après les corrections.
  NON VÉRIFIÉ : fins de niveau, quartet à plusieurs, sauvegarde sur vraie ROM (tests synthétiques), écoute, comparaison MAME.
- (i8751 d'Altered Beast, Claude, 2026-11-29) 131 jeux jouables : + altbeast, altbeastj, altbeast6. Cœur MCS-51 écrit
  d'après le jeu d'instructions Intel (s16-bus/mcs51/ ; aucune source MAME du mcs51 dans ref/, donc pas d'oracle : tests
  ciblés et table des durées ; port série et comptage sur broches non émulés). Câblage de segas16b.cpp (s16-core/mcu.rs) :
  XDATA 00-1F = 315-5195, P1 lu = port SERVICE, écriture de P1 = 68000 arrêté 20 000 horloges, INT0 = VBLANK, 8 MHz / 12.
  Le 68000 ne reçoit plus d'IRQ4 du VBLANK : seul le microcontrôleur la demande. Sauvegarde : HwState::Mcu.
  VÉRIFIÉ : essai de fumée des 3 jeux ; captures comparées à altbeast5d (même déroulement, décalages d'animation) ;
  partie de 12 000 images (pièces, score, game over, nouvelle partie) sur altbeast et altbeast5d.
  NON VÉRIFIÉ : transformation et fin de niveau, sauvegarde sur ROM i8751 (test synthétique), écoute, comparaison MAME.
- (commandes spéciales, lot 1, Claude, 2026-11-29) 128 jeux jouables : + 13 (Passing Shot 4 joueurs, SDI / Defense, Dunk Shot).
  Lectures E/S : s16-bus/special_io.rs ; panneau -> ports : s16-core/controls.rs (utilisé par s16-gui et examples/smoke.rs).
  Trackballs simulés par les directions ou les boutons (pas de 5 par trame) ; JammaInputs.analog est ajouté s'il est rempli.
  VÉRIFIÉ à l'image : viseur de SDI (16A et 16B : droite et bas), satellite (sdib), trackball de dunkshot (lettre du nom
  d'équipe), entrée des joueurs 1, 3, 4 (passsht16a, passshtj). dunkshota : on rejoint avec le bouton 2 (Start sans effet).
  NON VÉRIFIÉ : sens du trackball sur le terrain de Dunk Shot, jeu à plusieurs en cours de match, comparaison MAME.
  RESTE (commandes) : exctleag*, suprleag (positionnelles) ; hwchamp* (convertisseur MSM6253, source absente de ref/) ;
  aceattac*, sjryuko* (mah-jong), mjleague, afighter analogiques.
- (protection FD1094, Claude, 2026-11-29) 115 jeux jouables : + 40 jeux FD1094 (s16-bus/fd1094.rs ; fd1094_core.rs traduit de
  fd1094.cpp par tools/gen_fd1094.py). Instructions seules chiffrées. État suivi sans modifier puce-m68k : RTE et
  CMPI.L #,D0 lus dans cpu.regs entre deux instructions (sched.rs), interruption par int_ack. Sauvegarde : HwState::Fd1094.
  VÉRIFIÉ : 38 jeux comparés à leur version `d` : 33 aux captures identiques au pixel ; shinobi1 6/8, shinobi2 7/8,
  bullet 3/8 (29 pixels), ryukyu 4/8 (cartes distribuées différentes ; cause non établie). altbeastj1 et ryukyua : sans
  référence, contrôle visuel. Non essayés (réglages ou commandes spéciales) : aceattac*, passsht16a, passshta, passshtj,
  exctleag, suprleag, hwchampj. Savestate sur ROM FD1094 non essayé (test synthétique seulement).
- (protection FD1089, Claude, 2026-11-29) 75 jeux jouables : + 16 jeux FD1089A/B (s16-bus/fd1089.rs, tables générées depuis
  fd1089.cpp). Déchiffrement à la lecture, selon l'adresse du processeur (pas la position dans la ROM sur 16B).
  Instructions = préchargements (adresse == PC) et vecteurs de démarrage ; le reste = données (host68k.rs).
  VÉRIFIÉ : aurail1 et aurailj, captures identiques au pixel à aurail1d/aurailjd ; wb35 : 7 sur 8 identiques à wb35d.
  Outil : examples/fd1089_check.rs. afighterd et afighterf démarrent mais commandes analogiques : non activés.
  Non essayés (réglages ou commandes spéciales) : defense, sdi*, dunkshot*, sjryuko*.
- (carte 171-5797, Claude, 2026-11-29) 56 jeux jouables : + goldnaxe1d, goldnaxeud, mvpd, toryumon. ROM 512 Ko, banques de tuiles
  et de son, multiplicateur 315-5248 (math5797.rs, écrit sans la source MAME de la puce), savestate compatible.
  Puis (même jour) comparateur 315-5250 porté (compare5250.rs, segaic16_m.cpp ; minuterie non raccordée sur la 5797) :
  eswatd/eswatud/eswatjd jouables (59 jeux). ultracin démarre mais commandes non confirmées (non activé).
- (jeux jouables, Claude, 2026-11-29) 52 jeux jouables (47 nouveaux) : romsets et DIP générés depuis MAME pour toutes les machines
  sans protection à commandes standard ; cartes 5358 « small » et 5704, tuiles 16B « alternatives » (timescan), écran vertical.
  Vérifié : examples/smoke.rs (3600 trames : CPU vivant, son en jeu, commandes) et captures regardées. PAS de comparaison MAME,
  son non écouté, pas de partie complète. fantzonepr : graphismes imparfaits selon MAME ; bayroute1 : son imparfait selon MAME.
  RESTE : FD1094/FD1089 (75 jeux), i8751 (15), 5797 (11), commandes spéciales (mjleague, afighterb, afightere, sdibl, exctleagd,
  passshtad, passshtjd), Z80 chiffré, bootlegs, hwchamp, 16C.
- (liste des jeux, Claude, 2026-11-29) La fenêtre des jeux liste les 184 jeux de segas16a.cpp et segas16b.cpp, étiquetés
  System 16A (41), 16B (141) ou 16C (2). Table générée : s16-cart/catalog_data.rs (tools/gen_romsets.py, couverte par --check).
  Seuls les 5 jeux de supported_games() sont jouables (ROM vérifiées au CRC) ; les autres : « non pris en charge », présence
  de l'archive seulement. Frontal passé en v0.9.1 (filtres GPU même quand l'image dépasse la fenêtre : 60 images/s).
- (T800-T801, Claude, 2026-11-29) écran retourné (plans, texte, sprites, origines retournées de MAME -189/-1 et -184/0), vérifié à l'œil en cocktail ; golden MAME non fait. bench : 157 et 144 trames/s sur le PC (docs/PERF.md). RESTE : liste manuelle de docs/TESTING.md, son à l'oreille, captures MAME.
- (T600-T606, Claude, 2026-11-29) s16-gui complet sur puce-jamma-gui : entrées, S16Board, S16Driver, main, débogueur CPU et vidéo,
  test du contrat avec les ROMs (900 trames : images et son identiques à Machine). Fenêtre vérifiée sous écran virtuel (Linux).
  VideoCtl.layer_mask est hors savestate. Monnayeurs DSW1 complétés d'après MAME. Les jeux 16B restent « non pris en charge ».
  RESTE : la liste de contrôle manuelle de docs/TESTING.md (utilisateur). Prochaine carte : T700.
- (T508, Claude, 2026-11-29) s16-core state.rs : format S16S v1 (bincode borné, octets en trop refusés), validation avant application ;
  reprise vérifiée sur shinobi (image, audio, état identiques sur 300 trames). SUITE : T600.
- (correctif T205/T402, Claude, 2026-11-29) sprites 16A : vblank.rs passait des banques TOUTES À 0 (« identité » dans le commentaire),
  les ennemis des banques 1-7 étaient illisibles. draw_sprites_16a réécrit d'après MAME (adresses en wrapping, limite de largeur).
  Shinobi vérifié à l'œil avec les ROMs : attract, MISSION 1, niveau 1 jouable. PAS de comparaison avec des captures MAME.
- (T507, Claude, 2026-11-29) Upd7751 branché dans Machine ; dump_audio (WAV) ; tests/shinobi_audio.rs (3000 trames, pièce 600,
  START 700 : crête 0,44, DAC actif, déterministe). PIÈGE : le son était totalement muet à cause du PPI (carte T400 / spec 01
  incomplète) : Shinobi utilise le MODE 2 (contrôle 0xC0), la NMI du Z80 restait bloquée. SUITE : comparer à l'oreille avec MAME
  (-wavwrite), niveaux Q-DAC non vérifiés. Prochaine carte : T508.
- (T506, Claude, 2026-11-29) s16-bus upd7751.rs (Board7751 + i8243, reset par CT b0, INT par CT b1) ; SampleChip16A::reset ajouté.
  PIÈGE : Shinobi envoie CT=2 puis 3 (reset), la commande (ex. 0xDC), puis CT=1 puis 3 (impulsion INT).
- (T505, rust-dev, 2026-11-29) s16-mcs48 expandeur i8243 : i8243.rs créé avec I8243 { p: [u8;4], p2, p2out, opcode, prog } ; port 1:1 de MAME i8243.cpp (p2_w, prog_w) ; latch opcode sur front descendant PROG, exécution sur front montant ; opérations READ/WRITE/OR/AND selon bits 2-3 de l'opcode, port selon bits 0-1 ; p2out=0x0f à la construction et après lecture ; 5 tests unitaires (write/read/or/and port, état initial). Gate OK. Prochaine carte : T506.
- (T503, rust-dev, 2026-11-29) s16-mcs48 sauts/appels/retours : ops_jump.rs créé avec execute_jmp (JMP page N), execute_call (CALL page N), execute_ret (RET), execute_retr (RETR), execute_jmpp_a (JMPP @A), execute_djnz_r (DJNZ Rr,rel), execute_jb (JB b,rel), execute_jc/jnc (JC/JNC rel), execute_jz/jnz (JZ/JNZ rel), execute_jf0/jf1 (JF0/JF1 rel), execute_jt0/jnt0/jt1/jnt1 (JT0/JNT0/JT1/JNT1 rel), execute_jtf (JTF rel), execute_jni (JNI rel) ; pile MCS-48 : PSW bits 0-2 = SP, RAM[8..23] = stack frame, push_pc_psw/pull_pc_psw/pull_pc selon MAME mcs48.cpp l.467-512 ; branchement dans exec.rs decode() pour tous les opcodes JMP/CALL/RET/JMPP/DJNZ/JB/JC/JNC/JZ/JNZ/JF0/JF1/JT0/JNT0/JT1/JNT1/JTF/JNI (38 entrées) ; corrections adresses opcodes existants : XCH A,Rr 0x28-0x2F, CLR F0 0x85, CPL F0 0x95, CLR F1 0xA5, CPL F1 0xB5 selon MAME opcode table ; 14 tests unitaires ops_jump + 38 existants = 52 tests passent. Gate OK. Prochaine carte : T504.
- (T502, rust-dev, 2026-11-29) s16-mcs48 transferts et registres : ops_mov.rs créé avec execute_mov_a_imm/execute_mov_a_r/execute_mov_a_indir/execute_mov_r_a/execute_mov_r_imm/execute_mov_indir_a/execute_mov_indir_imm (MOV A/Rr/@R0/#n), execute_xch_a_r/execute_xch_a_indir/execute_xchd_a_indir, execute_movp_a/execute_movp3_a, execute_movx_a_indir/execute_movx_indir_a, execute_sel_rb0/rb1/mb0/mb1, execute_clr_f0/cpl_f0/clr_f1/cpl_f1 ; branchement dans exec.rs decode() pour tous les opcodes MOV/XCH/MOVP/MOVX/SEL/CLR/CPL F0/F1 (23 entrées) ; correction DEC Rr vers C8-CF selon MAME ; 14 tests unitaires ops_mov + 24 existants = 38 tests passent. Gate OK. Prochaine carte : T503.
- (T501, rust-dev, 2026-11-29) s16-mcs48 ALU ops : ops_alu.rs créé avec execute_add/execute_addc (drapeaux C et AC), execute_anl/orl/xrl, execute_inc_a/dec_a/inc_r/dec_r, execute_clr_a/cpl_a/swap_a/da_a, rotations rl/rr/rlc/rrc, clr_c/cpl_c ; branchement dans exec.rs decode() pour tous les opcodes ALU (ADD A,#n/Rr/@Rr, ADC, ANL, ORL, XRL, INC/DEC A et Rr, CLR/CPL/SWAP/DA A, RL/RR/RLC/RRC A, CLR/CPL C) ; 19 tests unitaires ops_alu + 5 tests existants = 24 tests passent. Gate OK. Prochaine carte : T502.
- (T500, rust-dev, 2026-11-29) s16-mcs48 état + reset + boucle d'instruction : Mcs48Bus trait (bus_in/p1_out/p2_in/p2_out/prog_out/t0_in/t1_in/bus_out), struct Mcs48 avec pc/prevpc/a/psw/f1/a11/p1/p2/timer/prescaler/t1_history/timecount_enabled/flags/regbank[32]/ram[64]/rom[1024] ; new(rom) + reset() selon device_reset MAME (pc=0, psw &= C|A, f1/a11/timecount/timer/prescaler/t1_history à 0, ports en entrée) ; fetch() avec wraparound PC à 0x7ff/0x800 ; step() decode par match opcode (NOP 0x00 = 1 cycle, illégal = 1 cycle) ; 5 tests passent (reset pc=0, reset preserve a, reset psw/regbank, 3 NOPs -> pc=3 cycles=1 chacun, illégal 1 cycle). Gate OK. Prochaine carte : T501.
- (T404, rust-dev, 2026-11-29) s16-core tests shinobi.rs + common/mod.rs créés ; harnais d'intégration avec comparaison golden MAME (4 trames : 120/600/1500/3000, seuil 2 %), test de déterminisme (2 exécutions 600 trames, CRC image + PC identiques) et test insertion pièce (service bit0 à 0 pendant 5 trames -> image change) ; example dump_frames.rs pour inspection visuelle ; tests #[ignore] nécessitant ROMs et captures golden. Gate OK. Prochaine carte : T500.
- (T403, rust-dev, 2026-11-29) s16-core API publique : ré-exports Config, load_game, Game, Framebuffer, InputState, Dips, AUDIO_HZ ; constante FRAME_HZ=60.0 ; tests api.rs vérifient 1041-1042 échantillons/trame et ~62500 sur 60 trames. Gate OK. Prochaine carte : T404.
- (T402, rust-dev, 2026-11-29) s16-core vblank.rs créé ; vblank_event() rend la trame puis assert IRQ4 autovecteur à l'offset VBLANK_LINE (ligne 224) ; Host68k reçoit fb/tiles/sprites et drapeau vblank_done ; test irq_vblank_counter passe (compteur +1 par trame sur 10 trames). Gate OK. Prochaine carte : T500.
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
- (T201, rust-dev, 2026-11-28) s16-bus map16a.rs + mainbus.rs créés ; trait MainBus avec BusEffect ; Bus16A implémente décodage mémoire System 16A (ROM programme, tileram, textram, sprite RAM, palette RAM, E/S, watchdog, workram) avec miroirs selon spec 01 ; écritures par octet (uds/lds) ; structures VideoMem/VideoCtl/Latch16B dans s16-gfx/src/mem.rs ; 11 tests map16a passent. Gate OK. Prochaine carte : T202.
- (T202, rust-dev, 2026-11-28) s16-bus io16a.rs créé ; Io16a implémente E/S 68000 System 16A plage C40000 : lectures ports (SERVICE/P1/UNUSED/P2), DSW1/DSW2, PPI ; écritures PPI avec effets vidéo immédiats (ctl.flip/display/colscroll/rowscroll) ; BusEffect::PpiWrite retourné ; 9 tests io16a passent. Gate OK. Prochaine carte : T203.
- (T203, rust-dev, 2026-11-28) s16-ym2151 crate créé par copie depuis CPS1 (cps-ym2151) ; remplacement cps_common->s16_common et cps_ym2151->s16_ym2151 dans les tests ; oracle ymfm 7/7 + fuzz 4/4 verts ; sortie CT ajoutée (champ ct:u8 dans YmIntf, rempli par external_write IoPort, reset à 0, accessor pub fn ct()) ; test ct_output_from_reg_0x1b passe. Gate OK. Prochaine carte : T204.
- (T204, rust-dev, 2026-11-28) s16-bus soundboard.rs créé ; trait SoundIo { mem_read/write, io_read/write, nmi_line, int_line } + struct SoundBoard<I: SoundIo> serveur de broches Z80 générique (tick() avance un T-state, route MREQ/IORQ/RD/WR via SoundIo) ; port_state/set_port_state pour savestates ; 3 tests passent (z80_mem_write_executes, z80_io_write_executes avec masque &0xFF sur le port, time_advances_by_z80_ticks). Gate OK. Prochaine carte : T205.
- (T205, rust-dev, 2026-11-28) s16-bus sound16a.rs + sample_chip.rs créés ; SampleChip16A trait avec NullSample pour tests ; Sound16A<S: SampleChip16A> implémente SoundIo (Z80 memory map, YM2151/7751/latch ports) ; adlatch écriture déclenche NMI Z80 ; 4 tests passent. Gate OK. Prochaine carte : T300.
- (T300, rust-dev, 2026-11-28) s16-gfx palette.rs créé ; colors() décode mot palette en RGB selon spec 02 §Palette (formules r/g/b avec bits de poids faible) ; build_lut() construit les 3 tables NORMAL/SHADOW/HILIGHT depuis les constantes de la spec ; 7 tests passent incluant valeurs spécifiées (noir, bit hilight, rouge max, rouge min, blanc). Gate OK. Prochaine carte : T301.
- (T301, rust-dev, 2026-11-28) s16-gfx tiles.rs créé ; tile_pixel() décode pixel tuile 8x8 à 3 plans (gfx_8x8x3_planar) avec code modulo taille_tiers/8 ; TileInfo struct + bg16a/text16a/bg16b/text16b pour mots de tuile selon spec 02 §Mots de tuile ; 5 tests passent incluant valeurs spécifiées. Gate OK. Prochaine carte : T302.
- (T302, rust-dev, 2026-11-28) s16-gfx layer.rs + text.rs créés ; Canvas { pix: Vec<u16>, pri: Vec<u8> } 320x224 avec plot(x,y,info,pen,pass) respectant cat/opaque/mark selon spec 02 §Priorités ; draw_text() rend la couche texte (grille 64x28, décalage colonne 24 -> x=0) en adaptant text16a par fermeture ; 11 tests passent incluant valeurs spécifiées (pixel (0,0)==17 pour col 24, rien pour col 23, pixels 312..319 pour col 63, pen 0 transparent/opaque). Gate OK. Prochaine carte : T303.
- (T303, rust-dev, 2026-11-28) s16-gfx virtual_map.rs + tilemap16a.rs créés ; virtual_tile_word() implémente la formule du plan virtuel 1024x512 (quadrants, pages, index de tuile) selon spec 02 §Pages et plan virtuel ; page_select_16a() applique la permutation des pages ((pages>>4)&0x0707)|((pages<<4)&0x7070) ; xscroll_effective_16a()/yscroll_effective_16a() calculent les défilements effectifs (ex=(0xC8-xs)&0x3FF, ey=ys&0xFF) ; draw_layer_16a() rend une couche complète sans row/col scroll pour l'instant. 8 tests passent incluant valeurs spécifiées (pages=0x3210 pixel(0,0)->mot 0 page 0, ex=512->page 1 mot 0x800, ey=256->page 2 mot 0x1000, ex=1020 x=8->px 4, permutation 0x1234->0x2143). Gate OK. Prochaine carte : T304.
- (T304, rust-dev, 2026-11-29) s16-gfx tilemap16a.rs : effective_scroll_16a() implémente les 4 cas de défilement (sans row/col, rowscroll seul, colscroll seul, les deux) selon spec 02 §16A ; branchement dans draw_layer_16a avec paramètre VideoCtl. 9 tests passent incluant valeurs spécifiées (xs=0->ex=0xC8, xs=0x1FF->ex=713, rowscroll y=17 lit index 4, colscroll x=40 lit index 4). Gate OK. Prochaine carte : T305.
- (T305, rust-dev, 2026-11-29) s16-gfx sprites16a.rs créé ; draw_sprites_16a() implémente le rendu des sprites System 16A selon spec 02 §Sprites et ref/mame-sega/sega16sp.cpp (lignes 474-635) ; extraction attributs, boucle de lignes avec pitch wrapping, lecture ROM par banque (addr & 0x7FFF), modes non-flip (pré-incrément) et flip bit 15 (pré-décrément), transparence pixels 0/15, terminaison ligne sur pixel 15 ; PORT-NOTE : mot 7 de travail MAME devient variable locale work_addr. 3 tests passent incluant valeurs spécifiées (sprite top=0 bottom=2 xpos=189 pitch=1 addr=0 colpri=couleur1/prio2/banque0 rom[1]=0x123F -> ligne y=1 pixels 0..3 = 0x0811,0x0812,0x0813,vide ; data[0]>>8>0xF0 arrête liste ; addr bit 15 lecture inversée). Gate OK. Prochaine carte : T400.
- (T306, rust-dev, 2026-11-29) s16-gfx render.rs créé ; render_frame() orchestre la composition complète selon spec 02 §Priorités et MAME segas16a.cpp l.380-451 : fond opaque (cat 0 puis 1), fond transparent avec priorité (pri|=1/2), premier plan (pri|=2/4), texte (pri|=4/8), sprites avec mélange de priorité et effet ombre/surbrillance ; conversion indices->RGB via build_lut(). Board::System16B -> image noire (T706). 7 tests passent incluant valeurs spécifiées (display off -> noir, sprite prio 0 caché par pri 2, sprite prio 1 visible sur pri 0, effet index +2048, index normal 0x400|(pix&0x3FF), rendu déterministe). Gate OK. Prochaine carte : T400.
- (T400, rust-dev, 2026-11-29) s16-core machine.rs + testutil.rs créés ; Machine { cpu: Cpu68k, bus: Bus16A, sound: SoundBoard<Sound16A<NullSample>>, z80, now, frame_start, frame, irq4 } avec new(game), reset(), framebuffer(), frame_count(), set_inputs(), set_dips(), take_audio() ; testutil::synthetic_game(program) construit un jeu synthétique Shinobi 256 Ko avec vecteurs SSP=0x00C73F00/PC=0x00000400 et programme en 0x400. 6 tests passent (construction_resets_state, reset_clears_timing, framebuffer_is_black_320x224, set_inputs_propagates_to_bus, set_dips_propagates_to_bus, take_audio_empty_on_fresh_machine). Gate OK. Prochaine carte : T500.
- (T401, débloquée par Claude, 2026-11-29) CAUSE : test aux octets faux -> 68000 en double faute ; `step_clock` rend alors `None` sans `on_tick`,
  `run_frame` bouclait sans fin. CORRIGÉ : l'ordonnanceur avance le temps quand le CPU est arrêté. Corrigés aussi : E/S 16A (T202) jamais
  branchées sur Bus16A (structure Io16a supprimée) ; YM2151 jamais avancé et acquittement pc6 absent dans l'hôte ; NMI et CT de Sound16A (T205) ;
  Machine sans fb/tiles/sprites ni DIP du jeu (T400) ; gate.ps1 limite les tests à 5 min. Gate OK. PIÈGE : « module écrit » ne veut pas dire
  « branché » : chaque carte doit être testée à travers la Machine quand c'est possible. Prochaine carte : T402.
- (T504, débloquée par Claude, 2026-11-29) BLOCAGE : 3 essais perdus (le dernier : modèle en boucle de répétition). CAUSE : table
  `s_mcs48_opcodes` lue de travers (2e ligne prise pour 0x?0 au lieu de 0x?8) dès T501-T503 : codes décalés et en double, masqués par
  `allow(unreachable_patterns)` ; en plus registres séparés de la RAM (erreur de la carte T500), JT0/JT1, IN A,P1, OUTL P2, PROG inversé.
  Les tests appelaient les fonctions sans passer par les opcodes. Les entrées T500-T503 ci-dessus sont CADUQUES. FAIT : cœur réécrit
  depuis MAME ; oracle tests-data/mcs48/golden.txt (2000 programmes, 256 codes, produit par tools/mcs48_golden.py à partir du C++ de
  MAME) ; 12 tests ciblés ; gate OK. ATTENTION : les 3 tests de tests/shinobi.rs (T404) sont #[ignore] et tests-data/golden n'existe
  pas : la comparaison de Shinobi avec MAME n'a PAS été faite. Prochaine carte : T505.
- (T700-T714, Claude, 2026-11-29) System 16B fait : mapper 315-5195, bus et E/S 16B, plans et sprites 16B, uPD7759 (mode esclave), son 16B, Machine commune Hw::{A,B}, savestates v2 (les v1 sont refusées), interface. VÉRIFIÉ sur ROM : shinobi5, shinobi6, shinobi2d (jeu, musique, voix, reprise de sauvegarde). PIÈGE : tests golden ignorés et non vérifiés (pas de captures MAME dans tests-data/golden). Suite : T800.
