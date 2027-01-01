# Choix des chansons

![Choix des chansons avec les pochettes au centre, les groupes en haut à gauche et la recherche en haut à droite](pictures/song-selection.jpg)

1. **Groupes** de chansons. Change de groupe avec `↑` et `↓`. Maintiens la touche enfoncée pour aller plus vite.
2. **Recherche.** Il suffit de taper, sans cliquer.
3. **Ordre** des chansons du groupe. Modifie-le avec `F6`.
4. **La chanson sélectionnée.** `Entrée` la lance, `F3` la marque comme favorite et `F5` l’ajoute à une
   [playlist](playlists.md).
5. **Infos sur la chanson.** Tu vois l’année, la langue, les genres et la durée. Si la chanson
   a déjà été chantée, tu vois à droite le record, le nom de la personne qui le détient et
   le meilleur résultat du premier joueur. Tu peux y afficher
   [d’autres résultats](settings.md#meilleurs-résultats-dune-chanson). Clique dessus pour ouvrir
   [le classement](#le-classement).
6. **Difficulté** de la chanson, sur une échelle de un à cinq repères. Le jeu l’estime
   d’après l’étendue vocale, le nombre de notes différentes, les écarts entre les notes
   et la vitesse. Pour le rap, seule la vitesse compte. Tu peux
   [la masquer](settings.md#afficher-la-difficulté) dans les paramètres.

## Parcourir les chansons

- Fais défiler les pochettes avec `←` et `→`. Maintiens la touche enfoncée pour aller plus vite.
- `Maj+←` et `Maj+→` passent à l’initiale précédente ou suivante, `Début` et `Fin` à la
  première ou à la dernière chanson. `Maj+↑` et `Maj+↓` passent d’une initiale à l’autre
  parmi les groupes, ce qui est pratique quand tu regroupes les chansons par artiste.
- `Tab` choisit une chanson du groupe au hasard. Toutes passent une fois avant qu’une
  chanson revienne. `Maj+Tab` en choisit une parmi tous les groupes.
- Si tu t’arrêtes sur une chanson, tu en entends un extrait. `Page↑` et `Page↓` en règlent le volume.
- Avec [Lecture aléatoire](settings.md#lecture-aléatoire), les chansons défilent toutes seules.
- Avec `F2`, tu chantes un [medley de 5 chansons au hasard](medley.md#depuis-le-choix-des-chansons) du groupe ou des résultats de la recherche.
- `F7` permet d’[écouter les chansons](#écouter-sans-chanter) sans chanter.
- Dans [Karaoké](karaoke.md), tu choisis les chansons de la même façon. Il n’y a ni résultats ni medleys.
- Un symbole avec deux personnes sur la pochette signale un [duo](duets.md). Tu vois
  le record de chaque voix.
- `Ctrl+R` [relit les chansons](songs.md#nouvelles-chansons). Sur Mac, `Cmd+R` fonctionne aussi.

## Rechercher

Tape ce que tu sais de la chanson. La recherche porte sur tous les groupes. Tu peux
combiner plusieurs mots dans n’importe quel ordre et chacun peut désigner autre chose.

| Saisis | Ce que le jeu trouve |
|---|---|
| `queen 1984` | un artiste et une année |
| `deutsch 80er rock` | une langue, une décennie et un genre |
| `pop 1990-1999` | un genre et une plage d’années |
| `christmas english` | un mot du titre, d’une étiquette ou des paroles, et une langue |

- Les **décennies** peuvent s’écrire `80s`, `1980s` ou `80er`.
- Tu peux chercher les **langues** par leur nom en anglais, en allemand ou dans la langue elle-même.
- Le titre, l’artiste, l’édition, les étiquettes et les paroles comptent aussi. Les accents,
  les majuscules et les apostrophes n’ont pas d’importance.
- Les chansons qui contiennent ton texte dans le titre ou le nom de l’artiste arrivent en
  premier. Celles qui ne le contiennent que dans les paroles arrivent en dernier.
- Le nombre de résultats apparaît à côté de ton texte. Les correspondances ressortent en
  couleur. L’édition, l’étiquette ou les mots des paroles apparaissent sous la pochette.
- `Échap` efface la recherche.

Dans les paramètres, tu peux [exclure les paroles de la recherche](settings.md#chercher-aussi-dans-les-paroles).

<!-- id: SongMenu -->
## Menu de la chanson

`F8` ouvre un menu pour la chanson sélectionnée. Seules les actions possibles sont proposées.
Passe de l’une à l’autre avec `↑` et `↓` ou les boutons de tranche de la manette. Appuie sur
`Entrée`, le bouton de confirmation ou `Start` pour lancer l’action en surbrillance. Les
raccourcis affichés à côté des options fonctionnent aussi quand le menu est ouvert.

![Menu avec toutes les actions possibles pour la chanson sélectionnée](pictures/song-menu.jpg)

| Option | À quoi elle sert |
|---|---|
| **Chanter** | lance la chanson |
| **Chanter ensemble** | choisis qui chante pour partager la moyenne du groupe sur cette chanson uniquement, sans records |
| **Medley avec cette chanson** | commence une liste pour un [medley](medley.md) avec cette chanson, comme `F9` |
| **Medley de 5 chansons au hasard** | lance tout de suite [cinq chansons du groupe](medley.md#depuis-le-choix-des-chansons), comme `F2` |
| **Medley de ce groupe** | chante jusqu’à 90 chansons du groupe au hasard ou, pour une playlist, dans l’ordre de la liste |
| **Playlists** | affiche toutes les [playlists](playlists.md), comme `Maj+F5` |
| **Ajouter aux favoris** | marque la chanson, comme `F3` |
| **Classement** | affiche [tous ceux qui ont chanté cette chanson](#le-classement) |
| **Chanson au hasard de tous les groupes** | passe à une autre chanson, comme `Maj+Tab` |
| **Écouter sans chanter** | [lit des chansons au hasard](#écouter-sans-chanter), comme `F7` |
| **Relire les chansons** | cherche de [nouvelles chansons](songs.md#nouvelles-chansons) dans tes dossiers, comme `Ctrl+R` (`Cmd+R` sur Mac) |
| **Chanson depuis un fichier MIDI** | ouvre le [convertisseur MIDI](editor.md#créer-des-chansons-à-partir-de-fichiers-midi) |
| **Vérifier le fichier** | [cherche les erreurs](editor.md#vérifier-un-fichier-de-chanson) dans les notes |
| **Modifier la chanson** | ouvre l’[éditeur de chansons](editor.md), comme `Ctrl+E` (`Cmd+E` sur Mac) |

<!-- id: Ranking -->
## Le classement

Chaque personne ayant chanté cette chanson apparaît une fois, avec son meilleur résultat
et la date. Ouvre le classement en cliquant sur les résultats à côté de la chanson ou dans
le menu de la chanson. Fais défiler la liste avec `↑` et `↓`. Avec `←` et `→`, change de
difficulté et, dans un duo, de voix aussi. Tu vois d’abord la difficulté du premier joueur.

<!-- id: Playback -->
## Écouter sans chanter

`F7` lit la chanson sélectionnée du début à la fin, puis les autres chansons du groupe dans
un ordre aléatoire. Toutes passent une fois avant qu’une chanson revienne. La vidéo remplit
l’écran. Si la chanson n’a pas de vidéo, sa pochette s’affiche. Le volume est celui de la
[chanson](settings.md#volume-de-la-chanson).

- `Tab` ou `→` passe à une autre chanson au hasard.
- `Page↑` et `Page↓` règlent le volume.
- `Entrée` te permet de chanter la chanson en cours.
- `F7` ou `Échap` te ramène au choix des chansons.

Sur une vidéo, le titre de la chanson et les touches disparaissent au bout de quelques
secondes. Bouge la souris pour les revoir.

## Groupes

Ces groupes apparaissent en premier. Les groupes vides sont masqués, tout comme
**Nouveautés**, **Jamais chantées** et **Duos** s’ils devaient contenir toutes les chansons.
**Toutes les chansons** n’apparaît que si ta collection contient plus d’un groupe.

| Groupe | Contenu |
|---|---|
| **Favoris** | les chansons que tu as marquées |
| **Nouveautés** | les chansons dont le fichier texte a été modifié au cours des 30 derniers jours |
| **Jamais chantées** | les chansons que personne n’a chantées jusqu’au bout |
| **Les plus chantées** | tes 50 chansons les plus chantées |
| **Duos** | les chansons à deux voix |
| **Toutes les chansons** | toute la collection |

Viennent ensuite tes [playlists](playlists.md) et les groupes de ta collection. Avec `F4`, tu changes le critère de regroupement.

| Grouper par | Origine du groupe |
|---|---|
| **Dossier** | les dossiers de ta collection |
| **Genre**, **Langue**, **Édition** | les informations de la chanson. Une chanson qui a deux genres figure dans les deux groupes. |
| **Décennie** | l’année de la chanson |
| **Initiale** | la première lettre du nom de l’artiste |
| **Artiste** | l’artiste. Chaque artiste a son propre groupe. |
| **Medley** | l’origine de l’[extrait pour le medley](medley.md#les-extraits). Les groupes sont **Avec repères**, **Trouvé automatiquement** et **Sans extrait de medley**. |

Les chansons pour lesquelles l’information manque se trouvent dans le groupe **Inconnu**, à la fin.

## Ordre

`F6` trie les chansons d’un groupe par artiste, titre, année, durée ou meilleur résultat,
ou les met dans un ordre aléatoire. **Les plus chantées** et les playlists gardent leur propre ordre.

## Modifier une chanson

`Ctrl+E` (`Cmd+E` sur Mac) ouvre la chanson sélectionnée dans l’[éditeur de chansons](editor.md).
Le raccourci actuel apparaît en bas de l’écran et dans le menu de la chanson. `Ctrl+M` ouvre le
[convertisseur MIDI](editor.md#créer-des-chansons-à-partir-de-fichiers-midi), même sur Mac. macOS se réserve `Cmd+M`.

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
