# Statistiques

Dans le menu principal, **Statistiques** te montre ce qui a été chanté sur cet ordinateur.
Seules les chansons chantées jusqu’au bout comptent pour les records et les classements.
L’historique comprend aussi les chansons interrompues.

![La vue d’ensemble des statistiques](pictures/statistics.jpg)

La barre de gauche donne accès à toutes les pages.

| Page | Contenu |
|---|---|
| **Vue d’ensemble** | Totaux, graphiques, chansons les plus chantées, chanteurs les plus actifs et meilleurs résultats |
| **Records par chanson** | Le meilleur résultat de chaque chanson et, pour les duos, un par voix |
| **Résultats d’UltraStar** | Tous les résultats [importés](#résultats-dultrastar). Cette page n’apparaît qu’après une importation |
| **Les plus chantées** | Chansons classées selon le nombre de fois où elles ont été chantées |
| **Artistes** | Artistes classés selon le nombre de fois où leurs chansons ont été chantées |
| **Jamais chantées** | Chansons que personne n’a chantées jusqu’au bout |
| **Nos voix stars** | Joueurs classés par nombre d’interprétations. Choisis un joueur pour voir les détails |
| **Meilleure moyenne** | Joueurs classés par moyenne pour chaque niveau de difficulté |
| **Concours** | Victoires, concours en pause ou terminés et leurs classements |
| **Historique** | Tout ce qui a été chanté |

## Concours

![L’historique des concours avec les filtres par type et par état](pictures/contests.jpg)

La page **Concours** répertorie les chanteurs. Choisis un nom pour voir les concours de cette personne
ou **Historique des concours** pour la liste complète. Ouvre un concours pour voir son classement.
Tu peux filtrer les deux listes par mode et par état. Clique sur un filtre pour faire défiler ses options
ou appuie sur `Entrée`, choisis avec `←` et `→`, puis appuie de nouveau sur `Entrée`.

- Les cinq modes sont Chacun pour soi, Ligue, Équipes, Morpion et Tournoi.
- Les classements de Ligue, Équipes et Morpion conservent les noms des équipes utilisés pendant le concours.
- Les anciens Challenges apparaissent dans Chacun pour soi avec leurs résultats d’origine.
- Tu peux reprendre un concours en pause depuis **Party**. Si tu mets fin au concours avant le terme prévu, personne ne remporte la victoire.
- Quand une personne en remplace une autre, la place conserve ses points. Chaque chanson reste associée à la personne qui l’a chantée.

## Les graphiques

- **Résultats par jour, mois ou an** indique quand tu as chanté. L’échelle dépend de la période couverte.
  Les résultats d’UltraStar apparaissent dans une teinte plus claire.
- **Répartition des points** indique le nombre de résultats dans chaque tranche de mille points.
- Les barres à côté des chiffres permettent de comparer les lignes d’une liste.
- La page d’un joueur commence par une courbe qui indique ses points sur ses dernières chansons, jusqu’à 40.

Choisis un graphique dans la vue d’ensemble pour ouvrir la page correspondante.

## Faire une recherche

- Tape du texte pour lancer une recherche.
- Fais défiler les longues listes avec la molette de la souris ou la barre à droite. Avec `Page↑` et
  `Page↓`, tu avances ou recules de dix lignes à la fois.
- Dans la barre de gauche, `↑` et `↓` changent de page, `→` ouvre la page et `←` revient à la barre.
- Sélectionne un titre de colonne et appuie sur `Entrée` pour trier la liste selon cette colonne. Appuie de nouveau pour inverser l’ordre.
- Sélectionne un artiste et appuie sur `Entrée` pour voir ses chansons.
- `F2` limite l’affichage à un seul joueur.
- **Filtres** te permet de limiter la liste par groupe, difficulté, mode et d’autres critères.
  **Réinitialiser les filtres** affiche de nouveau toute la liste.

## Quels résultats comptent ?

- Un nouveau résultat compte dans les statistiques par chanson à partir de **100 points** par chanteur.
  Les résultats antérieurs et les importations restent inchangés.
- Si quatre personnes chantent et que l’une d’elles n’obtient que 99 points, le jeu compte une chanson jouée
  et trois interprétations. Si personne n’atteint 100 points, la chanson ne compte pas non plus comme jouée.
- Les classements de Party et les résultats des concours suivent toujours les règles du mode en cours.
- À résultat égal, le plus ancien garde le record.
- Dans un [duo](duets.md), chaque voix a ses propres records.
- L’historique suit la chanson même si tu la déplaces sur le disque. Tu peux déplacer et renommer
  les dossiers de chansons sans le perdre.

Les résultats suivants ne peuvent pas devenir des records.

- Une chanson pendant laquelle quelqu’un a changé la difficulté
- Un [medley](medley.md)
- Le résultat d’un joueur dont le micro ne fonctionnait pas
- Une chanson sans [bonus de phrase](settings.md#bonus-de-phrase) ou avec l’option
  [Chanter ensemble](settings.md#chanter-ensemble) activée
- Une manche de concours qui a pris fin trop tôt, qui s’est jouée avec un handicap ou dans un autre mode que
  les [douze modes avec records par chanson](modes.md#records-par-chanson)

## Résultats d’UltraStar

UltraStar Deluxe conserve ses résultats dans le fichier `Ultrastar.db`. Dépose ce fichier sur la fenêtre
du jeu dans les statistiques, dans le menu principal ou l’une de ses pages, ou dans les paramètres.
Tu peux aussi choisir **Importer / Exporter** en bas de la barre de gauche, puis **Importer des résultats**.
**Paramètres → Choix des chansons → Résultats d’UltraStar** ouvre la même boîte de dialogue.
Le jeu lit le fichier sans le modifier.

Tu trouveras le fichier dans l’un des dossiers ci-dessous. Si tu as simplement décompressé UltraStar,
le fichier se trouve à côté du programme.

| Système | Dossier |
|---|---|
| Windows | `%APPDATA%\ultrastardx` |
| macOS | `~/Library/Application Support/UltraStar Deluxe`, ou `UltraStarDeluxe` suivi d’un numéro dans les anciennes versions |
| Linux | `~/.ultrastardx` |

Avant tout enregistrement, tu peux vérifier les correspondances.

- UltraStar identifie les chanteurs uniquement par leur nom. Pour chaque nom, choisis un de tes profils, crée
  un profil ou garde le nom. Un nom compte dans les statistiques comme un profil. S’il existe un profil du
  même nom, le jeu te le propose.
- Le jeu retrouve les chansons par artiste et par titre. Si plusieurs chansons ont les mêmes informations, choisis la bonne.
- Les résultats sans chanson sont conservés en attendant que la chanson apparaisse dans tes dossiers.
- Si le fichier contient des lignes sans résultat utilisable, par exemple sans points, le jeu t’indique combien il y en a. Il les ignore.

Les résultats importés comptent ensuite comme les autres. Ils apparaissent à côté de la chanson, dans les
listes des meilleurs résultats et comme record à battre. Les règles de calcul des points d’UltraStar sont
légèrement différentes. Pour un duo, le résultat compte pour la voix chantée.

Une fois l’importation terminée, choisis **Voir les résultats** pour ouvrir la page qui leur est consacrée
dans les statistiques. Les records, les moyennes, les graphiques, le nombre de fois où chaque chanson a été
jouée et le nombre d’interprétations par personne couvrent les deux jeux. Les résultats d’une même chanson
avec la même date et la même heure appartiennent à une seule manche. **Historique** contient uniquement
ce qui a été chanté ici. Les pages des joueurs et des chansons affichent aussi les résultats d’UltraStar.

Tu peux importer de nouveau le même fichier, par exemple après une autre soirée avec UltraStar. Rien
n’apparaît en double et tes choix de la dernière fois sont déjà sélectionnés.
**Retirer les résultats importés** les retire tous.

**Importer / Exporter → Exporter les résultats** crée un fichier `Ultrastar.db` avec les résultats obtenus
ici et ceux importés d’UltraStar. Seuls les résultats qui comptent ici y figurent. Si le dossier contient
déjà un fichier de ce nom, le nouveau reçoit un numéro et l’ancien reste intact. À la fin, tu vois le nom
du nouveau fichier et son dossier. Pour l’utiliser, quitte UltraStar, garde une copie de son propre fichier
et mets le nouveau à sa place sous le nom `Ultrastar.db`. Si tu n’as pas importé tes résultats d’UltraStar
au préalable, ils ne figurent pas dans le nouveau fichier. Les évaluations des chansons n’y figurent pas
non plus. Le nombre de fois où chaque chanson a été jouée est calculé à partir des résultats.

<!-- id: DeleteResults -->
## Supprimer des résultats

Choisis une ligne et appuie sur `Suppr` ou ouvre **Supprimer des résultats** dans la barre de gauche.
Avec la souris, ouvre la manche, puis clique sur le chanteur. Tu vois ce que tu peux supprimer à partir
de cette ligne et combien de résultats chaque option concerne.

- Ce résultat uniquement
- Tous les résultats de cette journée
- Tous les résultats de cette chanson. Un duo et sa version solo comptent comme deux chansons
- Tous les résultats de ce chanteur
- Tous les résultats

Le jeu te demande ensuite de confirmer.

- Les autres personnes qui ont chanté gardent leurs résultats et leurs victoires ou défaites en concours.
  Une manche sans résultats disparaît et un concours disparaît avec sa dernière manche. Son classement final
  est conservé jusque-là.
- Dans les Challenges joués avec la version 1.4.2 ou une version antérieure, un duel compte uniquement tant que les deux résultats existent.
- Les profils sont conservés. La page [Profils](players.md#profils) explique comment les supprimer.
- Les résultats d’UltraStar sont supprimés aussi. Importe de nouveau le même fichier pour les récupérer.

À chaque démarrage, avant la première suppression, le jeu copie toutes les statistiques dans le fichier
`statistics.before-delete.sqlite3`. Cette copie remplace la précédente. Si le jeu ne peut pas écrire la copie,
il ne supprime rien. Pour tout récupérer, quitte le jeu, supprime le fichier `statistics.sqlite3` dans le
[dossier de données](data.md#où-trouver-les-données) et, s’ils existent, les deux fichiers qui se terminent par
`-wal` et `-shm`. Renomme ensuite la copie en `statistics.sqlite3`. Tu perdras les résultats des chansons
chantées depuis la copie.

## Si un résultat ne peut pas être enregistré

Le jeu te prévient. Appuie sur `F5` pour réessayer ou sur `F6` pour continuer sans enregistrer le résultat.
Si tu essaies de quitter le jeu alors qu’il reste des résultats à enregistrer, les statistiques s’ouvrent
avec un avertissement. `Q` quitte alors le jeu sans les enregistrer.

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
