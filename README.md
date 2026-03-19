# Harmoniques de marée

Application Rust pour identifier les constituants harmoniques des marées en scrapant les prédictions de [marée.info](https://maree.info) et valider les résultats sur les jours suivants.

## Ports supportés

| Port       | Alias        | ID  |
|------------|--------------|-----|
| Concarneau | concarneau   | 93  |
| Brest      | brest        | 82  |
| Saint-Malo | saint-malo   | 52  |
| Roscoff    | roscoff      | 72  |

Tout port maree.info peut être utilisé en passant son ID (ex: `cargo run 45` pour Granville).

## Récupération des données

Les données sont téléchargées automatiquement depuis maree.info via l’API interne du site (session cookie requise). Aucune configuration n’est nécessaire.

- **Premier lancement** : téléchargement de 730 jours (2 ans) de prédictions PM/BM
- **Cache local** : `~/.cache/maree-harmoniques/{port_id}.json` (ou `~/Library/Caches/maree-harmoniques/` sur macOS)
- **Mise à jour** : les nouvelles données sont fusionnées avec le cache existant

## Exécution

### Mode CLI (par défaut)

```bash
# Concarneau (port par défaut)
cargo run

# Port spécifique
cargo run concarneau
cargo run saint-malo
cargo run roscoff
cargo run brest

# Par ID maree.info
cargo run 52
```

Le programme télécharge les données si besoin, calcule les harmoniques et affiche le RMSE d’entraînement et de validation.

### Mode cache uniquement

Utilise uniquement les données déjà en cache (pas de téléchargement) :

```bash
cargo run concarneau --cache-only
# ou
cargo run concarneau -c
```

### Interface graphique

```bash
cargo run --features ui -- concarneau --ui
# ou
cargo run --features ui -- saint-malo -u
```

Affiche une courbe des données vs prédiction harmonique avec navigation par semaine.

## Dépendances

- `reqwest` : HTTP (avec cookies pour la session maree.info)
- `chrono` / `chrono-tz` : Dates et fuseau Paris
- `nalgebra` : Moindres carrés pour l’analyse harmonique
- `eframe` / `egui` / `egui_plot` : Interface graphique (optionnel)

## Fonctionnalités

- **Scraping** : Récupération des prédictions PM/BM via l’API maree.info (730 jours)
- **Cache** : Fusion intelligente, tri par date
- **Interpolation** : Règle des douzièmes entre BM et PM
- **Analyse harmonique** : 5 ou 15 constituants selon la durée
- **Validation** : RMSE sur les 10 derniers jours
- **Visualisation** : Courbe données + prédiction (avec `--features ui`)

## Constituants (15 en mode étendu)

| Constituant | Période | Description |
|-------------|---------|-------------|
| M2 | 12.42 h | Principal lunaire semi-diurne |
| S2 | 12.00 h | Principal solaire semi-diurne |
| K2 | 11.97 h | Lunaire-solaire semi-diurne |
| N2 | 12.66 h | Lunaire elliptique |
| NU2, MU2, 2N2, L2, T2 | - | Semi-diurnes secondaires |
| K1 | 23.93 h | Lunaire-solaire diurne |
| O1 | 25.82 h | Principal lunaire diurne |
| P1 | 24.07 h | Principal solaire diurne |
| M4, S4, M6 | - | Shallow water (surharmoniques) |

## Note

Les données proviennent de maree.info (prédictions SHOM). L’analyse avec 15 constituants et 30+ jours donne de meilleures constantes ; 2 ans de données sont utilisés par défaut pour une précision maximale.
