# Challenge

Choisis **Party → Challenge** et décide comment vous voulez jouer.

- **Chacun pour soi** se joue de 2 à 24 personnes. Chaque chanteur marque ses propres points.
- **Ligue** se joue de 2 à 8 équipes, avec un maximum de 24 personnes en tout. À chaque manche, un membre
  de chaque équipe en lice chante et marque des points pour son équipe. Dans [Équipes](party.md),
  toutes les équipes chantent à chaque manche.

Les joueurs apparaissent sous le nom de leur équipe. **Équipe 1: 3** signifie que la première équipe
compte trois joueurs. Utilise **−** et **+** pour changer la taille de l’équipe. Choisis un joueur pour lui
attribuer un [profil](players.md). Sélectionne le crayon pour
[renommer l’équipe](party.md#préparer-les-équipes). Le jeu retient son nom pour la prochaine ligue.

## Déroulement

![Une ligue de huit joueurs répartis en trois équipes](pictures/party-league.jpg)

Choisis **Microphones** pour vérifier et attribuer les entrées avant de décider combien de personnes chantent ensemble.

Règle d’abord **Nombre de participants** ou, en Ligue, **Nombre d’équipes**. Règle ensuite **Chantent ensemble**.
La limite dépend du nombre de participants ou d’équipes et des micros disponibles. Si vous jouez à cinq et
chantez à trois, deux personnes se reposent à chaque manche. Appuie sur `F10` ou **Y/Triangle** pour
[te connecter avec ton téléphone](party.md#se-connecter-avec-son-téléphone). **LT/L2** ouvre les paramètres
des micros. Pendant le choix de la chanson, **RT/R2** affiche le classement.

1. Avec 2 à 6 chanteurs par manche, choisis **Chansons par personne** ou **Chansons par équipe** pour que
   tout le monde chante autant de fois. Tu peux aussi fixer le nombre de manches entre 1 et 99 et voir
   combien de chansons chacun aura. Si vous jouez en individuel à neuf ou moins avec deux micros, chaque
   paire s’affronte en général deux fois. S’il manque un micro, connecte des téléphones avec `F10`
   ou continue avec moins de chanteurs.
2. **Choisir la catégorie et le filtre**. Garde **Toutes les chansons** ou choisis avec `←` et `→`
   une catégorie comme le genre, la langue ou la [playlist](playlists.md). Si un deuxième champ apparaît,
   appuie sur `↓` et choisis une entrée avec `←` ou `→`. Confirme avec `Entrée`.
3. **Choisir une chanson**. Appuie sur `↑` pour modifier le filtre ou sur `Entrée` pour tirer une chanson
   au sort. `R` lance directement le tirage avec le filtre actuel. Le tirage bloque le filtre jusqu’à la manche
   suivante, même si tu utilises un joker.
4. `Entrée` lance la chanson. Le premier nom correspond au micro du joueur 1, le deuxième à celui du joueur 2.
   Chante pour vérifier la note, la courbe de hauteur et la barre de volume sous ton nom.
   Cela fonctionne aussi avec un [téléphone](microphones.md#téléphones). Pour corriger les attributions, ouvre **Microphones**.
5. Choisis **Classement** pour voir les scores. La musique continue.
   Appuie sur `Échap` pour revenir au choix des chansons. De là, `Échap` enregistre la partie et te ramène
   au menu Party. Après une chanson, tu vois d’abord les [résultats de la manche](scoring.md#résultats-de-party).
   Ouvre **Classement** et choisis **Manche suivante** pour continuer.

![Une manche de Challenge avec deux chanteurs et la chanson tirée au sort](pictures/challenge-round.jpg)

## Jokers

Le premier chanteur ou la première équipe de la manche choisit la chanson et reçoit les jokers de la manche.
C’est à chacun son tour. En haut de la page, tu vois le nombre de jokers restants à côté du nom de la personne
ou de l’équipe. Dans les [paramètres](settings.md#jokers-par-manche), tu fixes le nombre de jokers de départ,
cinq en général. Les manches de medley n’ont pas de jokers en **Chacun pour soi** et en **Ligue**.

Appuie sur `J` ou `R` pour dépenser un joker et tirer une autre chanson avec le même filtre.

<!-- id: ContestOptions -->
## Options

Ouvre **Options** avant la première manche. En **Chacun pour soi**, la touche `O` ouvre aussi les options.
En Ligue, **Chanteurs** permet aux équipes de choisir qui chante après le tirage.

- **Choisir les modes** permet de décider quels [modes](modes.md) avec leurs propres règles peuvent
  être tirés au sort. Au départ, aucun n’est sélectionné et toutes les manches sont des duels normaux.
  [Équipes](party.md) a sa propre sélection.
- **Chansons** te permet de choisir entre toutes les chansons, un dossier ou une [playlist](playlists.md).
  Si tu choisis un dossier ou une playlist, tu n’as plus à choisir la source des chansons à chaque manche.
  Le jeu retient ton choix.
- **Difficulté** fixe le même niveau pour tout le monde.
- **Handicap** réduit les points des meilleurs chanteurs sur les 10 dernières chansons.
  Il faut quatre résultats pour chaque chanteur de la manche.

Dans les [paramètres](settings.md#party), tu peux aussi faire tirer les paires au sort, faire compter les
manches interrompues et choisir la règle qui décide du vainqueur de chaque manche.

## Règles

- Le jeu compare les chanteurs deux à deux. Une victoire rapporte 2 points, un nul 1 point.
  Avec moins de 50 points d’écart, c’est un nul. Il y a donc égalité avec 5000 contre 4960, mais pas avec
  5000 contre 4950. Quand les réussites, les jetons ou la barre comptent, une unité d’avance suffit.
  Si personne ne remplit la condition du mode, personne ne marque de points.
- À égalité de points, la différence de score sur les chansons départage les joueurs. Si elle est égale
  aussi, ils partagent la même place.
- Tous les chanteurs ont toujours la même difficulté. `D` la modifie pendant la chanson. `N` et `L`
  n’ont aucun effet, car le mode détermine ce que tu vois.
- Une chanson que vous avez chantée ne revient plus pendant le concours. Une chanson écartée avec un joker
  reste exclue jusqu’à la prochaine manche. Si aucune autre chanson n’est disponible, vous gardez la chanson et le joker.
- Si tu quittes une chanson avant la fin, la manche garde ses chanteurs, sa chanson et ses jokers, sauf si
  les paramètres prévoient de compter cette manche.
- Si une chanson ne peut pas être lue, tu en tires une autre gratuitement.
- Les duos ne sont jamais tirés au sort. Avec deux voix différentes, le concours ne serait pas équitable.

Les manches terminées comptent dans les [statistiques](statistics.md). Pour une manche de medley,
seul le résultat est enregistré, sans les chansons. Des scores de 5000, 4960 et 4920 rapportent
respectivement 3, 2 et 1 point au classement.
[Changer de chanteurs ou reprendre un autre jour](party.md#joueurs).

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
