# Éditeur de chansons

L’éditeur te permet de corriger les notes et les paroles d’une chanson. Sélectionne la chanson
dans le choix des chansons et appuie sur `Ctrl+E` (`Cmd+E` sur Mac) ou choisis **modifier**
en bas de l’écran. Avec une manette, choisis **Menu de la chanson → Modifier la chanson**.
Tu ne peux pas modifier les chansons depuis les listes de Medley ou de Challenge.

L’éditeur fonctionne comme celui d’*UltraStar Deluxe Challenge, Medley & Duet Mod*, avec les
mêmes touches. `F1` ou `Tab` affiche les commandes, les raccourcis clavier et les boutons de
la manette. Le symbole View ou Share/Create signale les commandes du menu **Actions et aide**.

Dans le [menu de la chanson](song-selection.md#menu-de-la-chanson), l’option s’appelle **Modifier la chanson**.
Tu peux commencer pendant le chargement de la musique et même si elle ne peut pas être lue.

## Ce que tu vois

- **En haut**, la chanson avec son BPM, son GAP et son VideoGap, ainsi que les valeurs de
  la note sélectionnée. **Saut de phrase** indique à quel beat la phrase apparaît. Une barre
  montre ce que tu chantes. La mention **Non enregistré** signale des modifications à enregistrer.
- **Au centre**, les notes de la phrase en cours. Les notes dorées portent une étoile.
  Les notes freestyle ont un fin contour et les notes de rap sont découpées en blocs.
  Une note sans durée est un trait vertical fin. Le nom de chaque note (C, C#, D…) figure
  sur la note ou au-dessus. L’octave est indiquée à gauche. Des drapeaux marquent le début
  de l’extrait et du medley.
- **En dessous**, une barre avec toutes les phrases de la chanson et les syllabes de la
  phrase en cours. Sur la barre, une flèche indique le début de l’extrait et deux crochets
  indiquent le début et la fin du medley. Un repère absent n’a pas encore été défini.
- **Tout en bas**, les boutons avec leurs touches et les messages.

![L’éditeur de chansons avec les notes d’une phrase et les outils qui les entourent](pictures/editor.jpg)

## Avec une manette

Choisis **Modifier la chanson** dans le menu de la chanson. **View** sur Xbox ou **Share/Create**
sur PlayStation ouvre la liste des actions. Choisis une commande et valide. Les boutons affichés
dans l’éditeur suivent les [paramètres de ta manette](gamepad.md).

| Xbox | PlayStation | Effet |
|---|---|---|
| Croix directionnelle, stick gauche | Croix directionnelle, stick gauche | Passer d’une note ou d’une phrase à l’autre |
| A | Croix | Jouer la note |
| X | Carré | Jouer la phrase |
| LT, RT | L2, R2 | Baisser ou monter la hauteur de la note ou ajuster le VideoGap en regardant la vidéo |
| LB, RB | L1, R1 | Annuler, rétablir |
| Appui sur un stick | Appui sur un stick | Saisir la syllabe |
| Y | Triangle | Ouvrir **Commandes et touches** |
| Menu | Options | Enregistrer |
| B | Rond | Annuler ou quitter |

Pour le tempo, choisis **Saisir le BPM** dans la liste des actions. **Menu** ou **Options**
termine la saisie. Retour masque le clavier. Appuie sur un stick pour continuer à écrire,
valide pour accepter le texte ou le nombre ou reviens encore en arrière pour annuler la modification.

Dans **Commandes et touches**, valide pour exécuter la commande choisie. Pour changer son
raccourci clavier, choisis **Modifier** ou **Ajouter**. Gauche et droite sélectionnent une
touche. Haut et bas permettent de sauter dix touches. Les symboles en haut indiquent comment
activer ou désactiver Maj, Ctrl et Alt. Valide la combinaison pour l’attribuer. Modifier un
raccourci clavier ne change pas les boutons de la manette.

## Se déplacer

`←` et `→` passent d’une note à l’autre, `↑` et `↓` d’une phrase à l’autre. Maintiens une
touche pour continuer. Tu peux aussi cliquer sur une note, une syllabe ou une phrase de la
barre et changer de phrase avec la molette. Double-clique sur une syllabe pour la saisir.

## Déplacer les notes à la souris

Maintiens le bouton de la souris enfoncé sur une note et déplace-la de côté, ou vers le haut
ou le bas pour changer sa hauteur. Saisis-la par le bord gauche ou droit pour ne déplacer
que cette extrémité. Le premier mouvement fixe la direction. La note se déplace par beats
et demi-tons entiers.

- Tant que tu tiens la note, `Échap` ou un clic droit la remet à sa place. Ensuite, `Ctrl+Z`
  annule tout le déplacement.
- Il est plus facile de saisir les extrémités d’une note courte si tu cliques d’abord dessus
  pour la sélectionner.
- Au bord de l’écran, la note continue toute seule.

## Écouter

`P` joue la phrase en cours à partir de sa première note avec un clic au début de chaque note.
La barre d’espace ou un double-clic joue seulement la note sélectionnée. Avec `Maj`, tu
entends les notes au [piano](settings.md#notes-dans-léditeur) à la place de la chanson.
Avec `Ctrl+Maj`, tu entends les deux. `Alt+P` lance la lecture de cette phrase jusqu’à la fin
de la chanson et `Alt+J` joue le medley.

Une ligne blanche indique où en est la chanson et le curseur la suit.

- Les marques comme `G` pour une note dorée s’appliquent à la note que tu entends et la chanson continue.
- Le premier appui sur `←` ou `→` arrête simplement la lecture. Si tu es encore dans la phrase
  de départ, le curseur revient à sa note initiale. Dans une autre phrase, il reste sur la
  dernière note entendue.
- `↑` et `↓` arrêtent aussi la lecture et changent tout de suite de phrase.

La chanson commence à mi-volume. `Page↑` et `Page↓` changent son volume. Les clics et les notes
gardent le leur. Ici, le [décalage de l’image](settings.md#décalage-de-limage) ne déplace que
l’image. Chaque touche s’applique à la note que tu entends.

## Synchroniser la vidéo avec la chanson

`V` joue la chanson à partir de cette phrase et affiche la vidéo en haut à droite.
`Maj+V` ajoute les clics. Appuie de nouveau sur `V` pour repartir de la phrase où tu as
appuyé la première fois.

- `8` et `7` modifient le VideoGap par pas de 10 ms pendant que tu regardes la vidéo, de
  100 ms avec `Maj` et d’une seconde avec `Ctrl`. Si les lèvres bougent trop tard, appuie
  sur `8`. Si elles bougent trop tôt, appuie sur `7`.
- `N` ferme la vidéo et la chanson continue.

## Saisir les notes en chantant

Tant que la chanson est ouverte, l’éditeur écoute le micro du joueur 1. Il n’utilise pas
les téléphones. La barre en haut à droite indique la hauteur de la note que tu chantes, son
numéro et son nom. Les petits repères sous la barre montrent la note sélectionnée à chaque
octave pour que tu voies l’écart.

- `N` donne à la note sélectionnée la dernière hauteur que tu as chantée. Peu importe l’octave
  chantée, l’éditeur choisit la plus proche de l’ancienne hauteur de la note.
- `Maj+N` joue la phrase et enregistre ta voix. `Alt+N` fait de même d’ici à la fin de la
  chanson. Ta voix apparaît sous forme de tracé derrière les notes. Le tracé ne modifie
  aucune note et reste jusqu’au prochain enregistrement.
- À la fin de la phrase, la chanson continue un instant car ta voix arrive avec un léger retard.
- Toute touche arrête l’enregistrement sauf `Maj`, `Ctrl` et `Alt` utilisés seuls, la touche
  de plein écran et les touches de capture d’écran `F12` ou `Impr. écran`.

> Mets un casque pour éviter que le micro capte la chanson diffusée par les haut-parleurs.
> Si tu n’en as pas, baisse le volume de la chanson avec `Page↓` et relève le
> [seuil de bruit](settings.md#seuil-de-bruit). Le son de certains casques Bluetooth se dégrade
> quand leur micro est utilisé. Dans ce cas, choisis un autre micro pour le joueur 1.

Si le tracé est toujours un peu en retard, augmente le [retard du micro](microphones.md#trois-valeurs-sous-le-canal)
que tu utilises. Si le micro est [coupé ou ne fonctionne pas](microphones.md#messages-concernant-les-micros),
un message remplace la barre.

## Saisir les paroles

`F4` te permet de saisir le texte de la note sélectionnée. Appuie sur `F4` ou `Entrée` pour
terminer. Une espace avant ou après une syllabe sépare les mots. Pendant la saisie, des points
représentent les espaces.

## Duos

Dans un duo, tu vois les deux voix, la voix 1 en haut et la voix 2 en bas. Les touches agissent
sur la voix en surbrillance. Change de voix avec `Maj+↑` ou `Maj+↓` ou en cliquant sur l’autre
voix. Seuls les clics et les notes de la voix en surbrillance se font entendre. Ce qui concerne
toute la chanson, comme le BPM et le GAP, change pour les deux voix.

- `Ctrl+Maj+D` transforme une chanson en duo. Les deux voix chantent d’abord la même chose.
  Modifie-les ensuite ou supprime des phrases dans l’une des voix. Une fois en duo, la chanson
  n’apparaît plus dans les compétitions ni en mode Medley.
- Dans un duo, `Ctrl+Maj+D` rétablit une chanson normale. Seule la voix 1 reste. `Ctrl+Z`
  fait revenir la voix 2.
- Les records d’avant la transformation en duo appartiennent à la voix 1. Quand tu enregistres
  un duo comme chanson normale, la chanson garde les records de la voix 1.
- Par défaut, Dracanto utilise une chanson normale et un duo par dossier. Si le dossier contient
  déjà un autre duo, l’éditeur indique lequel figurera dans la liste des chansons. Pour garder
  les deux, déplace l’un d’eux dans son propre dossier ou active
  [Toutes les versions d’une chanson](settings.md#toutes-les-versions-dune-chanson).

<!-- id: SaveAndLeave -->
## Enregistrer et quitter

`S` enregistre la chanson. L’éditeur ne réécrit que les lignes que tu as modifiées.

- Au premier enregistrement, l’éditeur garde le fichier d’origine sous le nom `Artist - Title.txt.bak`.
  Cette copie n’est jamais écrasée. Pour y revenir, supprime le fichier `.txt` et enlève `.bak`
  du nom de la copie.
- Si la chanson comporte des erreurs, par exemple une note qui déborde sur la suivante, elle
  est quand même enregistrée. Le message indique le nombre d’erreurs et l’emplacement de la première.
- Si un autre programme a modifié le fichier entre-temps, l’éditeur demande confirmation avant
  de l’écraser.
- Si le fichier ou son dossier est protégé en écriture, l’éditeur te le signale à l’ouverture
  de la chanson.
- Les records, les résultats et le statut de favori suivent la chanson modifiée. S’il reste
  une copie de l’ancienne chanson dans ta bibliothèque, les résultats restent avec cette copie.
  Il en va de même si tu modifies le fichier dans un autre programme. Le jeu le détecte à la
  prochaine lecture des chansons, à condition que le fichier garde son nom et que la chanson
  garde son titre ou son artiste.

Avec `Échap` ou un clic droit, l’éditeur te demande si tu veux quitter. Il garde les modifications
non enregistrées et te les propose à la prochaine ouverture de la chanson. `Ctrl+Y` les rétablit.
Cela fonctionne aussi après un plantage. Tu perds au plus les cinq dernières secondes.
Les nouvelles modifications non enregistrées de la chanson remplacent les anciennes. Si tu
enregistres ou annules les nouvelles, l’éditeur te propose de nouveau les anciennes jusqu’à
ce que tu les aies rétablies une fois.

<!-- id: Midi -->
## Créer des chansons à partir de fichiers MIDI

Un fichier MIDI avec une mélodie peut devenir une chanson. Choisis **Chanson depuis un fichier MIDI**
dans le menu de la chanson ou appuie sur `Ctrl+M` dans le choix des chansons. Utilise aussi
`Ctrl+M` sur Mac car macOS se réserve `Cmd+M`. Tu peux également déposer un fichier avec
l’extension `.mid`, `.midi` ou `.kar` sur la fenêtre.

1. **Choisis le fichier.** Les flèches permettent de te déplacer. `Entrée` ouvre un fichier
   ou un dossier et `Retour arr.` remonte au dossier parent. Au-dessus du dossier racine,
   tu trouveras tes dossiers personnels et les disques.
2. **Vérifie l’artiste et le titre.** Tu peux modifier les deux. La chanson a besoin des deux.
3. **Sélectionne les pistes.** Dans la colonne **Notes**, coche la piste de la mélodie et
   dans **Paroles chantées**, celle des paroles. Le jeu coche les pistes qui conviennent
   le mieux. **Écouter** te fait entendre une seule piste et **Écouter la mélodie**, la
   mélodie que la chanson aura.
4. **Enregistrer comme chanson** crée le fichier texte à côté du fichier MIDI sans jamais
   remplacer de fichier.

Avec une manette, **X** ou **Carré** remonte d’un dossier. Les gâchettes tournent les pages
et les boutons de tranche vont au début ou à la fin. Pour écrire, sélectionne l’artiste ou
le titre et valide ou appuie sur un stick.

Il faut encore un enregistrement dans le même dossier avec le même nom que le fichier MIDI,
par exemple au format MP3. S’il est présent et que le dossier se trouve dans ton dossier de
chansons, la chanson apparaît aussitôt dans la liste. Ouvre-la dans l’éditeur et règle le GAP
car le fichier MIDI n’indique pas quand commence l’enregistrement.

Si le dossier contient maintenant plusieurs chansons normales, la page indique laquelle
figurera dans la liste au prochain démarrage. Avec [Toutes les versions d’une chanson](settings.md#toutes-les-versions-dune-chanson),
elles y figureront toutes.

Comme on ne peut chanter qu’une seule note à la fois, le jeu ne garde que la plus aiguë de
chaque accord. Cette page lit les fichiers MIDI de formats 0 et 1 jusqu’à 16 Mo.

<!-- id: ChartCheck -->
## Vérifier un fichier de chanson

**Vérifier le fichier** dans le menu de la chanson (`F8`) cherche les erreurs dans les notes
de la chanson choisie sans rien modifier.

- **Qualité** est une valeur de 0 à 100 % calculée à partir de cinq critères. Ce sont
  **Pas d’erreurs dans les notes**, **Beats précis (BPM)**, **Pauses entre les notes**,
  **Pas de sauts sans pause** et **Meilleurs résultats jusqu’ici**. Le critère Beats précis
  pèse le plus lourd.
- **À droite**, tu vois les chiffres de la chanson, dont le BPM, les phrases, les notes,
  les notes dorées, les notes sans pause et les sauts.
- **En dessous** figurent chaque erreur avec son emplacement, les fichiers et les balises
  qui manquent et les balises que le jeu ne connaît pas.

Fais défiler avec `↑` et `↓` ou `Page↑` et `Page↓`. `Entrée` ouvre la chanson dans l’éditeur
et `Échap` revient à la liste des chansons. Avec une manette, utilise les gâchettes pour tourner
les pages et valide pour modifier la chanson. L’éditeur est indisponible pendant que tu prépares
un medley.

## Toutes les touches

Voici les touches par défaut. Elles correspondent aux positions d’un clavier américain.
Sur un autre clavier, utilise la touche située au même endroit. Seules les commandes Annuler
et Rétablir suivent les lettres `Z` et `Y`. Sur Mac, `Cmd` fonctionne comme `Ctrl` sauf quand
le système en a besoin. Si ton clavier n’a pas de touche `Suppr`, utilise `Retour arr.`.

| Touche | Effet |
|---|---|
| `F1` ou `Tab` | Afficher les commandes et leurs touches |
| `←` `→` | Note précédente ou suivante |
| `↑` `↓` | Phrase précédente ou suivante |
| `S` | Enregistrer |
| `Maj+S` | Enregistrer avec `#RELATIVE` |
| `R` | Recharger la chanson depuis le fichier |
| `Ctrl+Z`, `Ctrl+Y` | Annuler, rétablir |
| `Échap` | Quitter |

### Touches pour écouter

| Touche | Effet |
|---|---|
| `Espace` | Jouer la note |
| `P` | Jouer la phrase avec un clic à chaque note |
| `Alt+P` | Jouer de cette phrase jusqu’à la fin de la chanson |
| Les mêmes avec `Maj` | Écouter les notes à la place de la chanson |
| Les mêmes avec `Ctrl+Maj` | Écouter la chanson et les notes |
| `V`, `Maj+V` | Jouer avec la vidéo ou avec la vidéo et les clics |
| `Alt+J` | Jouer le medley |
| `Maj+N`, `Alt+N` | Jouer la phrase ou le reste de la chanson et enregistrer ta voix |
| `Page↑` `Page↓` | Volume de la chanson |
| `←` `→` | Arrêter |

### Touches pour les notes

| Touche | Effet |
|---|---|
| `Ctrl+↑` `Ctrl+↓` | Changer la hauteur de la note |
| `N` | Donner à la note la dernière hauteur que tu as chantée |
| `Ctrl+Page↑` `Ctrl+Page↓` | Changer la hauteur de la phrase, d’une octave entière avec `Maj` |
| `Ctrl+Alt+Page↑` `Ctrl+Alt+Page↓` | Changer la hauteur de toute la voix, d’une octave entière avec `Maj`. Les touches `+` et `-` du pavé numérique fonctionnent aussi |
| `Maj+←` `Maj+→` | Déplacer la note |
| `Ctrl+←` `Ctrl+→` | Déplacer le début de la note |
| `Alt+←` `Alt+→` | Déplacer la fin de la note |
| La touche à gauche du `1` | Allonger la note |
| `Ctrl+Alt+Maj+←` `Ctrl+Alt+Maj+→` | Déplacer toutes les notes à partir d’ici |
| `G`, `F` | Note dorée, note freestyle |
| `Ctrl+/` | Couper la note en deux |
| `Ctrl+Suppr`, `Maj+Suppr` | Supprimer la note ou la phrase |

### Touches pour les paroles et les phrases

| Touche | Effet |
|---|---|
| `F4` | Saisir le texte |
| `.` | Décaler le texte à partir d’ici vers les notes suivantes de la phrase |
| `/` | Commencer une nouvelle phrase ici |
| `Maj+/` | Joindre la phrase à la suivante |
| `T` | Recalculer tous les sauts de phrase |
| `C`, `Maj+C` | Mettre une majuscule en début de phrase, supprimer les espaces inutiles |
| `Ctrl+C` | Marquer la phrase à coller |
| `Ctrl+V` | Coller son texte |
| `Ctrl+Alt+V` | Coller ses notes |
| `Ctrl+Maj+V` | Coller les deux |
| `Ctrl+Maj+4` `Ctrl+Maj+5` | Coller 4 ou 5 phrases sur les phrases existantes à partir d’ici |
| `Ctrl+Alt+Maj+4` `Ctrl+Alt+Maj+5` | Coller les mêmes sur cette phrase et dans de nouvelles phrases à sa suite |

### Chanson

| Touche | Effet |
|---|---|
| `F5` | Saisir le BPM sans décaler les notes. Un clic sur le BPM fait de même |
| `=` `-` | Augmenter ou diminuer le BPM par pas de 0,05, de 1 avec `Maj` ou de 0,01 avec `Ctrl` |
| `Maj+M`, `Maj+D` | Doubler le BPM ou le diviser par deux sans décaler les notes |
| `0` `9` | Augmenter ou diminuer le GAP par pas de 10 ms ou de 1000 ms avec `Maj` |
| `8` `7` | Augmenter ou diminuer le VideoGap par pas de 10 ms, de 100 ms avec `Maj` ou de 1000 ms avec `Ctrl` |
| `K`, `Maj+K` | Définir ou retirer le début de l’extrait, y aller |
| `A`, `Maj+A` | Définir ou retirer le début et la fin du medley |
| `J`, `Maj+J` | Aller au début ou à la fin du medley |

### Touches pour les duos

| Touche | Effet |
|---|---|
| `Ctrl+Maj+D` | Créer un duo ou transformer un duo en chanson normale |
| `Maj+↑` `Maj+↓` | Passer à la voix 1 ou 2 |
| `Ctrl+Maj+↑` `Ctrl+Maj+↓` | Copier la phrase dans la voix 1 ou 2 |
| `Ctrl+Alt+Maj+↑` `Ctrl+Alt+Maj+↓` | Déplacer la phrase vers la voix 1 ou 2 |

## Personnaliser tes touches

Appuie sur `F1` ou `Tab` dans l’éditeur et choisis une commande. Chaque modification
s’enregistre immédiatement.

| Touche | Effet |
|---|---|
| `↑` `↓`, `Page↑` `Page↓`, `Début` `Fin` | Choisir une commande |
| `F2` | Appuyer sur de nouvelles touches pour remplacer les anciennes |
| `Maj+F2` | Ajouter des touches en gardant les anciennes |
| `Suppr` | Retirer les touches de la commande. Si tu n’as pas cette touche, clique sur **Retirer** car `Retour arr.` ferme la liste |
| `F9`, `Maj+F9` | Rétablir les touches par défaut de cette commande ou de toutes les commandes |
| `F1`, `Tab` ou `Échap` | Fermer la liste |

- **Touches déjà prises.** La liste indique l’autre commande. `Entrée` lui retire les touches
  et `Échap` laisse tout en place.
- **Touches fixes.** `Tab` ouvre toujours la liste, `Échap` permet toujours de quitter,
  `F12` fait toujours une capture d’écran et la touche de plein écran reste la même.
- **La commande qui ouvre l’éditeur** doit garder au moins une touche et ne peut pas utiliser
  une touche qui sert déjà au choix des chansons.
- **Rien ne se passe quand tu appuies sur les nouvelles touches ?** Ton système les utilise.
  Choisis-en d’autres ou change le raccourci dans les paramètres de ton système. Sous Linux
  avec GNOME, `Ctrl+Alt+Maj` avec une flèche déplace souvent la fenêtre vers un autre espace
  de travail. macOS se réserve certaines combinaisons de `Ctrl` avec une flèche. Dans ce cas,
  `Cmd` fonctionne.
- **Symboles dans la liste.** Un point précède chaque commande dont tu as changé les touches.
  Les touches barrées font autre chose sur ton clavier.
- **Sous Linux**, le jeu découvre ce qui est inscrit sur une touche quand tu appuies dessus.
  Jusque-là, la liste lui donne son nom sur un clavier américain.

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
