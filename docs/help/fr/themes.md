# Thèmes et Canti

Le thème détermine les couleurs du jeu et l’accessoire que porte Canti.
Choisis-le dans **Paramètres → Général → Thème**.

Dracanto propose sept thèmes. Tu peux choisir **Starlight**, **Aurora**, **Afterglow**,
**Warm Sand**, **Sage**, **Midnight** ou **Retro Blue**. Avec sa bande d’étoiles en bas de l’écran,
le fond de Retro Blue fait un clin d’œil aux jeux de karaoké des années 2000.

## Créer ton propre thème

Un thème est un dossier contenant le fichier `base.yaml`. Le nom du dossier devient celui du thème.

1. Crée un dossier `Themes` dans le [dossier de tes données](data.md#où-trouver-les-données).
   Sous Windows et Linux, tu peux aussi le placer à côté du programme.
2. À l’intérieur, crée un dossier pour ton thème, par exemple `my_theme`.
3. Crée le fichier `base.yaml` dans ce dossier.
4. Relance le jeu. Ton thème apparaît dans les paramètres.

```yaml
BG: "#101820"
SURFACE: "#1B2733"
TEXT: "#F5F1E8"
ACCENT: "#FF7A59"
GOLD: "#FFC857"
```

- Écris les couleurs au format `#RRGGBB` ou `#RGB`.
- Les couleurs que tu ne précises pas viennent de Warm Sand. Si ton dossier porte le nom
  d’un thème intégré comme `aurora`, elles viennent de ce thème.
- Pour changer les couleurs d’un seul écran, ajoute un second fichier avec l’extension `.yaml`.
  Selon l’écran, nomme-le `splash`, `main_menu`, `settings`, `player_select`, `song_select`,
  `gameplay`, `results`, `stats`, `editor` ou `pitch_test`.
- Le jeu ignore les lignes incorrectes et les signale dans le terminal.

| Couleurs | Utilisation |
|---|---|
| `BG`, `SURFACE`, `SURFACE_SOFT` | Fond et surfaces |
| `PANEL`, `PANEL_SOFT`, `PANEL_BORDER`, `BORDER` | Cartes et contours |
| `TEXT`, `TEXT_DIM`, `TEXT_MUTED` | Texte, du plus visible au plus discret |
| `ACCENT`, `ACCENT_2`, `ACCENT_HOT` | Sélection et mise en évidence |
| `SUCCESS`, `GOLD`, `DANGER`, `INFO` | Messages, notes dorées et étoiles |
| `SCRIM`, `ON_SCRIM` | Voile sombre sur les vidéos et texte par-dessus |
| `LYRICS_NEXT` | Ligne suivante des paroles |
| `CANTI_GLOW` | Halo autour de Canti |

Cinq couleurs reprennent la valeur d’une autre si tu les omets. `PANEL` reprend `SURFACE`,
`PANEL_SOFT` reprend `SURFACE_SOFT`, `BORDER` reprend `PANEL_BORDER`, `SUCCESS` reprend `ACCENT_2`
et `CANTI_GLOW` reprend `ACCENT`.

## Canti

Canti est le dragon en peluche qui anime le jeu. Il chante pendant les extraits, saute quand
tu enchaînes les bonnes notes et salue à la fin de la chanson. Si rien ne se passe pendant
un moment, il fait la sieste.

Tu préfères chanter sans lui ? Va dans **Paramètres → Général → Canti**.
Il te demandera si tu veux vraiment qu’il s’en aille.

- **Reste !** garde Canti à tes côtés.
- **Seulement pendant le chant** le masque du compte à rebours à la fin de la chanson.
- **Complètement** le masque partout sauf dans **Rencontre Canti**.

<!-- id: MeetCanti -->
## Rencontre Canti

Dans **Paramètres → Général → Rencontre Canti**, tu peux voir ses 18 animations,
le faire tourner, zoomer et ralentir ses mouvements. Si tu règles **Mouvement** sur **Réduit**,
Canti reste immobile.

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
