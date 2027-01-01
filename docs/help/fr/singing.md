# Chant

La chanson démarre après un compte à rebours de trois secondes. Chante les notes quand
elles arrivent sur la ligne.

![Deux joueurs pendant une chanson avec leurs points en haut, les notes au centre et les paroles en dessous](pictures/singing.jpg)

1. **La ligne.** Chante ce qui se trouve dessus à cet instant. Le disque coloré de chaque
   joueur indique la hauteur de sa voix. La couleur à l’intérieur d’une note montre la
   partie qu’il a réussie.
2. **Une note dorée.** Elle compte double. Les mots correspondants sont soulignés.
3. **Les points** d’un joueur, avec des étoiles qui s’allument. Une couronne indique qui
   est en tête. Au début, un trophée accompagné d’un nom indique qui détient le record.
   Si tu le bats, **Nouveau record !** apparaît.
4. **La jauge de la phrase.** Elle se remplit pendant que tu chantes. Au deuxième repère,
   tu as déjà gagné la totalité du [bonus de phrase](scoring.md#points).
5. **Les paroles** de la phrase en cours et de la suivante.
6. **La chanson**, avec les passages que tu as chantés et ton degré de réussite.

## Ce que tu vois aussi

- **Une étoile blanche** en haut à droite d’une note signifie que tu l’as réussie de bout en bout.
- **Une explosion d’étoiles** apparaît quand tu réussis toutes les notes de la phrase de bout en bout.
- Les **notes dorées** portent des étoiles qui tournent. Quand tu touches l’une de ces
  notes, des étincelles jaillissent et emportent les étoiles. Une petite explosion suit
  si tu réussis toute la note.
- Des **flèches** indiquent si tu dois chanter plus haut ou plus bas.
- Des **encouragements** apparaissent après une phrase, de *Presque !* à *Sans faute !*
  Tu choisis [pour quelles phrases](settings.md#compliments-par-phrase) ils s’affichent.
- Les **séries** comptent les notes réussies à la suite, à partir de cinq. Tu peux
  [les désactiver](settings.md#série).
- **Ta voix** apparaît un peu en retrait de la position actuelle, car le micro a besoin
  d’un peu de temps. Le tracé affiché est définitif.
- Les **passages de rap** demandent ta voix, quelle qu’en soit la hauteur.
- **Après un long silence**, une lumière avance vers le premier mot et des points
  marquent le compte à rebours avant ton entrée.
- **Pendant une longue pause** et avant une longue intro, les notes laissent la place
  à la vidéo. Elles reviennent quatre secondes avant que tu chantes.
- Les **longues intros, pauses et fins de chanson** peuvent être
  [passées automatiquement](settings.md#passer-lintro).

![Six joueurs chantent la même chanson sur une partition commune](pictures/six-singers.jpg)

Dans les [paramètres](settings.md#chant), tu peux aussi afficher une barre pour les
dernières phrases, remplacer les mots par le nom des notes, choisir d’autres effets pour
les paroles et donner à chaque joueur sa propre partition.

## Rétro

Sur l’[écran de chant](settings.md#écran-de-chant) **Rétro**, chaque phrase reste fixe,
comme dans la version CMD d’UltraStar Deluxe. Les paroles occupent une barre fixe et,
dans un duo, chaque voix a la sienne. Comme sur l’écran normal, la barre du bas montre
les passages chantés et ton degré de réussite.

![Deux joueurs sur l’écran de chant Rétro, chacun avec ses propres notes, et les paroles en dessous](pictures/retro.jpg)

## Touches

| Touche | Effet |
|---|---|
| `P` ou `Espace` | mettre en pause |
| `S` | passer une longue pause ou aller aux résultats après la dernière note |
| `V` | changer de [vue](settings.md#vue) entre tout, notes et paroles ou paroles seules |
| `N` | masquer les notes. Les pressions suivantes masquent aussi les points, puis les paroles, puis le temps, avant de tout réafficher |
| `L` | masquer ou afficher uniquement les paroles |
| `K` | retirer la voix de la chanson ou la rétablir |
| `U` `I` | baisser ou monter le chant original |
| `Page↑` `Page↓` | volume de la chanson |
| `W` | activer ou désactiver la [caméra](camera-and-recording.md) |
| `A` | changer la façon dont la vidéo s’adapte à l’écran. Le jeu s’en souvient pour cette chanson |
| `E` | ouvrir les [paramètres](settings.md#en-cours-de-chanson) pendant que la chanson attend |
| `D` | changer la difficulté pour tout le monde. Le résultat ne compte alors pas comme record |
| `Échap` | quitter la chanson |

Avec une [manette](gamepad.md#pendant-le-chant), appuie sur **Menu/Options** pour mettre
en pause ou reprendre. **LB/L1** change la vue. **RB/R1** coupe ou rétablit le chant
original. **LT/L2** baisse son niveau et **RT/R2** le monte, même en pause.

Les boutons du haut indiquent la vue actuelle et le niveau du chant original en pourcentage.
**Normal** et **Rétro** proposent les mêmes vues dans le même ordre. **Tout** affiche les
tableaux de scores complets et les effets. **Notes et paroles** regroupe le nom et le score
de chaque joueur sur une seule ligne. **Paroles seules** masque les notes et les scores.
Le calcul des points continue dans toutes les vues.

`N` et `L` agissent jusqu’à la fin de la chanson. Dans un concours, ces deux touches sont
désactivées et `V` alterne entre **Tout** et **Notes et paroles**.

Dès que l’atténuation de la voix prend effet, la source et le niveau du **Chant original**
s’affichent en bas à gauche pendant cinq secondes. Chaque changement relance ces cinq
secondes. L’indicateur reste masqué pendant le chargement et quand le mixage original
est lu à 100 %.

Appuie sur `U` pour baisser le chant ou sur `I` pour le monter. Chaque pression modifie le
niveau de cinq points de pourcentage. Le volume de la chanson reste le même. `Maj+Page↓`
et `Maj+Page↑` fonctionnent aussi. `K` alterne temporairement entre 0 % et ton réglage.
Si ton réglage est à 0 %, `K` rétablit le mixage original.

Avec **HTDemucs** ou une **Piste instrumentale** fournie avec la chanson, tu n’entends
que l’accompagnement à 0 %. Sans pistes séparées ni
[séparation du chant](settings.md#séparation-du-chant) activée, le même curseur atténue le
centre de l’enregistrement stéréo (**Stereo**). Le filtre est à son maximum à 0 % et
peut aussi atténuer des instruments.

## Pause

La ligne **Chant original** garde l’état, le curseur et le pourcentage visibles. Clique
sur ses flèches ou sélectionne la ligne avec `↑` et `↓` et règle le niveau avec `←` et `→`.
Les raccourcis fonctionnent aussi ici. La chanson reste en pause. Dracanto enregistre
le niveau du curseur. Le filtre stéréo n’a aucun effet sur les chansons mono sans pistes
séparées.

Quand tu fais une pause, le calcul des points s’arrête immédiatement et le son s’estompe.
Tu peux modifier le retard du micro de chaque joueur et la taille des paroles, ouvrir les
[paramètres](settings.md#en-cours-de-chanson) ou quitter la chanson. Tu peux aussi
recommencer, sauf dans Challenge, Équipes et Medley. Les scores masqués le restent.

À la reprise, la vidéo rejoue jusqu’à trois secondes et le son revient progressivement.
Les paroles, la syllabe en surbrillance et les notes restent à l’endroit de la pause.
Reprends le chant à cet endroit à la fin du compte à rebours. Le micro écoute déjà.
Le calcul des points reprend exactement là où tu as fait la pause. Toutes les notes
réussies ou manquées jusque-là restent prises en compte pour cette chanson.

Si tu débranches le casque ou les haut-parleurs, la chanson continue sur la sortie audio
actuelle de ton système.

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
