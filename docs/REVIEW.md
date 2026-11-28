# Revue (session séparée, contexte vierge, à la fin de chaque phase)
- [ ] Gate verte, metrics non régressés ; les tests des nouveaux modules apparaissent dans la sortie de cargo test (module déclaré dans lib.rs).
- [ ] Aucun cycle ajouté en bloc ; temps en ticks de s16_common::clock.
- [ ] Constantes matérielles commentées `// spec: docs/spec/NN §section`.
- [ ] Aucun test affaibli, aucun oracle modifié. Fichiers ≤ 400 lignes. Pas de unsafe, pas d'unwrap hors tests.
- [ ] STATE.md et board.json cohérents.
Sortie : défauts classés bloquant / mineur. Un bloquant crée une carte.
