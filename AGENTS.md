# AGENTS.md — règles pour le LLM codeur (modèle local, contexte 135k)
Projet : **PuceArcade System16**, émulateur Sega System 16A/16B en Rust. Priorité : **Shinobi** (16A d'abord, puis 16B).
Cartes T900+ : **System 18**, jeu **Shadow Dancer** ; lire seulement les parties de `docs/spec/06-system18.md` citées par la carte.
Les oracles `tests-data/vdp/` et `tests-data/ym3438/` ne se régénèrent pas.
Hôte : Windows / PowerShell. Profil Hermes : `rust-dev`. Aucune ROM dans le dépôt.

## Principe : Claude a réfléchi, tu appliques
Architecture, algorithmes, constantes, valeurs de test et commandes d'acceptation sont dans les cartes et `docs/spec/`. Tu ne conçois rien.

## Boucle de travail
1. Lire `docs/STATE.md` (la section « Fait » : les 15 dernières lignes suffisent) puis UNE carte `tasks/Txxx.md`. Lire seulement sa section « À lire ».
2. Première sous-tâche non cochée. Test d'abord (il doit échouer), puis code.
3. Test ciblé, puis `powershell scripts/gate.ps1`.
4. Cocher, commit `Txxx.n: message`.
5. Fin de carte : STATE.md (fait / piège / suite), `tasks/board.json` -> `done`.

## Branches (projet commun : System 16 doit rester intact)
- Travailler UNIQUEMENT sur la branche `system18`. Avant le premier commit : `git branch --show-current` doit répondre `system18` ; sinon carte `blocked`.
- Interdit : `git push`, `git merge`, `git rebase`, `git reset --hard`, `git switch` / `git checkout` vers une autre branche, toucher à `main` ou aux tags.
- `git add` : seulement les fichiers de la carte (jamais de ROM, capture ou sauvegarde).
- Les jeux System 16A/16B déjà pris en charge ne doivent pas régresser : aucun test existant modifié ou désactivé.

## Budget de contexte (135k)
- Une carte = une session neuve. L'en-tête donne le budget estimé. Cible ≤ 60k. À 90k : finir la sous-tâche, écrire STATE.md, s'arrêter.
- Fichier > 400 lignes : JAMAIS en entier. Utiliser les plages données par la carte : `Get-Content f | Select-Object -Skip (A-1) -First (B-A+1)`.
- `ref/mame-sega/segas16b.cpp` (10 000 lignes) : plages ou `Select-String` uniquement.
- Sorties filtrées : `cargo test -p <crate> <module> 2>&1 | Select-Object -Last 40`.

## Références
API des CPU : `ref/cps1/ref/cpu-crates/` (lire `src/bus.rs` avant d'écrire un hôte). Modules du CPS1 à copier : `ref/cps1/`. MAME : `ref/mame-*/`.

## Code
- Un crate par carte (sauf indication). Fichiers ≤ 400 lignes, fonctions ≤ 60 lignes (ports : mêmes noms et même ordre que la source, `// PORT-NOTE:` pour tout écart).
- Fichier porté de MAME : garder l'en-tête `// license:BSD-3-Clause` et `// copyright-holders:` de la source.
- Copie d'un fichier de `ref/` : par COMMANDE (`Copy-Item`), puis éditions ciblées. Ne jamais le retaper.
- `#![forbid(unsafe_code)]`, pas d'`unwrap` hors tests, déterminisme (pas d'horloge système, pas de threads dans le cœur).
- Après création d'un module : ajouter `mod` dans lib.rs et VÉRIFIER que ses tests apparaissent dans la sortie de cargo test.

## Anti-boucle
3 essais max sur le même échec, puis réduire, noter dans STATE.md « Blocage », passer la carte `blocked`. Un test d'exécution CPU qui échoue :
vérifier d'abord que le programme de test s'exécute (PC attendu, vecteurs en 0x000000/0x000004). Un échec du gate n'est jamais « préexistant ».

## Tests qui ne rendent pas la main
Un test de plus de 60 s sans ROM est un bug (boucle sans fin) : NE PAS attendre ni relancer. Arrêter, lancer avec `-- --test-threads=1`
pour trouver le nom, puis corriger. Programmes 68000 de test : recopier les octets de la carte À L'IDENTIQUE
(`MOVE.B #imm,abs.L` = `13 FC 00 ii aa aa aa aa` ; port du PPI = adresse IMPAIRE). Après `run_frame`, vérifier d'abord PC et `!is_halted()`.

## Tables d'instructions
Les tables MAME ont 8 codes par ligne : la 2e ligne d'une paire commence à 0x?8 (pas 0x?0). Ne jamais « corriger » un code déjà posé sans
recompter depuis la table. Interdit : `#[allow(unreachable_patterns)]` ou tout `allow` qui masque un avertissement de `match`.
`s16-mcs48` est vérifié contre MAME (`tests/mame_golden.rs`) : ne jamais régénérer `tests-data/mcs48/golden.txt` pour faire passer un test.

## Interdits
Modifier `puce-m68k`, `puce-z80`, `puce-jamma*`, `s16-common`, les Cargo.toml (sauf carte qui le demande), les fichiers générés, `ref/`,
les oracles `tests-data/` ; désactiver ou affaiblir un test ; commit de ROM, capture ou sauvegarde ; web pendant le développement
(information manquante -> `docs/QUESTIONS.md`).
