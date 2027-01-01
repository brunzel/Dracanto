# Tous les modes

Un mode fixe la règle d’une manche. Au départ, 19 modes sont sélectionnés pour [Équipes](party.md)
et aucun pour un [Challenge](challenge.md). Sans modes, toutes les manches sont des duels normaux.

Il y a 39 modes. Le jeu les tire au sort au départ et chaque mode sélectionné passe une fois avant
qu’un mode ne revienne. La page de la manche indique le nom du mode et sa règle.

## Choisir les modes

Ouvre **Options → Choisir les modes** quand tu prépares un concours. Sous **Paramètres → Party**,
tu trouveras **Modes d’un Challenge** et **Modes pour Équipes**. Chaque option a sa propre sélection.
Le titre de la page t’indique laquelle tu modifies.

![Les 39 modes répartis en sept groupes, dont 19 sélectionnés pour Équipes](pictures/modes.jpg)

| Touche | Effet |
|---|---|
| Flèches, `Tab` | Choisir un mode |
| `Entrée` ou `Espace` | Activer ou désactiver le mode |
| `Échap` | Revenir en arrière |

- **Sélection standard** active 19 modes. Il s’agit de Duel, À l’aveugle, Sans score, En tête à l’aveugle,
  Premier à 5000, À l’aveugle jusqu’à 5000, Jusqu’à 5000 sans score, 500 d’avance, 1000 d’avance,
  Justesse parfaite, Battle Lines, Musique coupée et des sept medleys.
- **Tout sélectionner** active les 39 modes.
- **Tout désélectionner** désactive tous les modes. Chaque manche est alors un duel normal.

## Quels modes peuvent être tirés au sort ?

Le jeu écarte les modes auxquels vous ne pouvez pas jouer.

- **Chant en équipe** demande au moins deux personnes dans une même équipe. Ce mode est disponible
  dans [Équipes](party.md), [Ligue](challenge.md) et [Morpion](party.md#morpion).
- **Régulateur** a besoin d’un classement. Il n’est disponible ni au Morpion ni en Tournoi.
- **Les medleys** demandent cinq chansons avec un extrait adapté. Si tu actives
  [Seulement les medleys définis](settings.md#seulement-les-medleys-définis), le fichier de la chanson
  doit indiquer l’extrait. S’il y a moins de cinq chansons, les medleys apparaissent en gris avec un cadenas
  dans la liste et tu ne peux pas les sélectionner. Ta sélection précédente s’applique de nouveau dès qu’il
  y a assez de chansons. Si certaines ne peuvent pas être lues et qu’il n’y en a pas d’autres pour les
  remplacer, le medley est plus court.
- **Bonus joker** demande au moins quatre jokers.

## Qui gagne ?

C’est la règle du mode qui en décide. Si plusieurs personnes la remplissent à égalité, elles partagent
la victoire. Si personne ne la remplit, personne ne marque de points. Avec **Paramètres → Party →
Qui gagne une manche → Meilleur score**, le meilleur score gagne toujours.

<!-- id: SongRecords -->
## Records par chanson

Tu ne peux battre le record d’une chanson que dans ces douze modes.

- **Duel**, **À l’aveugle**, **Sans score**, **À l’aveugle et sans score** et **En tête à l’aveugle**
- **5000 en secret**, **Au moins 3500**, **Au moins 5000**, **Au moins 7500** et **Atteins 7000**
- **Gagner de 500** et **Jetons de mille**

Les [règles des statistiques par chanson](statistics.md#quels-résultats-comptent-) s’appliquent aux douze modes.
Dans tous les autres modes, la manche compte pour le concours et il n’y a pas de Top 8.
Si le mode peut interrompre une chanson avant la fin, cette règle s’applique même quand tu chantes la chanson en entier.

## Duel

| Mode | Règle |
|---|---|
| **Duel** | Le meilleur score gagne. |
| **À l’aveugle** | Tu ne vois pas les notes. Le meilleur score gagne. |
| **Sans score** | Tu ne vois pas les scores avant la fin. Le meilleur score gagne. |
| **À l’aveugle et sans score** | Tu ne vois ni les notes ni les scores. Le meilleur score gagne. |
| **En tête à l’aveugle** | Des taches d’encre en mouvement cachent la plupart des notes de la personne en tête et seulement les siennes. Le meilleur score gagne. |

En mode **En tête à l’aveugle**, chacun a sa propre partition, quel que soit le réglage de
[Partition](settings.md#partition). L’encre apparaît ou disparaît à la fin d’une phrase.
En cas d’égalité en tête, personne n’a de taches. Les paroles restent visibles pour tout le monde.

## Objectif

| Mode | Règle |
|---|---|
| **Premier à 5000** | Le premier à 5000 points gagne et la chanson s’arrête. |
| **À l’aveugle jusqu’à 5000** | Même règle, sans voir les notes. |
| **Jusqu’à 5000 sans score** | Même règle, sans voir les scores. |
| **5000 en secret** | Tu ne vois pas les scores et tu chantes toute la chanson. Tous ceux qui ont au moins 5000 points gagnent. |
| **Au moins 3500** | Le meilleur score gagne, mais seulement à partir de 3500 points. |
| **Au moins 5000** | Le meilleur score gagne, mais seulement à partir de 5000 points. |
| **Au moins 7500** | Le meilleur score gagne, mais seulement à partir de 7500 points. |
| **Atteins 7000** | Tous ceux qui ont au moins 7000 points gagnent. |
| **Au plus 3000** | Tu ne vois pas les notes. Le meilleur score qui ne dépasse pas 3000 points gagne. Au-delà, tu perds. Avec 0 point, tu ne peux pas gagner. |

## Avance

| Mode | Règle |
|---|---|
| **500 d’avance** | La chanson s’arrête quand quelqu’un a 500 points d’avance. Sinon, le meilleur score gagne. |
| **1000 d’avance** | Même règle avec 1000 points. |
| **2000 d’avance** | Même règle avec 2000 points. |
| **3000 d’avance** | Même règle avec 3000 points. |
| **Gagner de 500** | Tu ne gagnes que si tu as 500 points d’avance à la fin de la chanson. |
| **1000 de retard** | Avec plus de 1000 points de retard, tu es éliminé. La chanson s’arrête dès qu’il ne reste qu’une personne. |

## Barre

Dans ces modes, chacun a une barre de 0 à 99. Elle bouge à la fin de chaque phrase. Une phrase parfaite
la fait monter de 14, une phrase manquée la fait baisser de 26. Si tu réussis environ deux tiers de la phrase,
elle reste au même niveau. Elle commence à 50.

| Mode | Règle |
|---|---|
| **Justesse parfaite** | Chaque barre pleine vaut une réussite. Une cloche sonne et la barre repart de 0. La personne qui a le plus de réussites gagne. Chaque réussite rapporte 1000 points, jusqu’à 10 000. |
| **Battle Lines** | Garde ta barre au-dessus du repère, sinon tu es éliminé. Le repère commence à 20, passe à 50 après deux cinquièmes des phrases, puis à 75 après deux tiers. La chanson s’arrête dès qu’il ne reste qu’une personne. Tous ceux qui sont encore en jeu à la fin gagnent. |
| **Bonus de phrase** | La chanson s’arrête à un score secret entre 4000 et 8000 points. La barre la plus pleine gagne. |
| **Points de phrase** | Les nouveaux points sont proportionnels au niveau de ta barre. Le meilleur score gagne. |

## Équilibre

Dans ces modes, le meilleur score gagne, mais une même note ne rapporte pas autant de points à tout le monde.

| Mode | Règle |
|---|---|
| **Handicap 5000** | Le premier à 5000 points reçoit ensuite 10 % de moins. |
| **Handicap 1000** | Dès que tu as 1000 points d’avance, tu reçois 10 % de moins pour la suite. |
| **Régulateur** | Parmi les chanteurs de la manche, le moins bien classé reçoit 10 % de plus s’il est seul à cette place. |
| **Bonus joker** | S’il te reste quatre jokers ou plus, tu reçois 5 % de plus. Dans un Challenge, seule la personne qui tire la chanson peut en profiter. |

## Spéciaux

| Mode | Règle |
|---|---|
| **Jetons de mille** | Le premier à atteindre chaque nouveau millier de points reçoit un jeton. La personne qui a le plus de jetons gagne. |
| **Échange de points** | Toutes les 12 à 40 secondes, deux scores changent de place. Le meilleur score gagne. |
| **Chant en équipe** | Passe le micro à la personne suivante de ton équipe quand le jeu te le demande, après 2 à 7 phrases selon la durée de la chanson et la taille de l’équipe. Le nom suivant apparaît deux phrases à l’avance. Le meilleur score gagne. |
| **Musique coupée** | De temps en temps, le son se coupe pendant une phrase et tu continues à chanter. Le meilleur score gagne. |

En mode **Musique coupée**, les voix d’origine et les [clics](settings.md#clics) se taisent aussi.
Les notes, les paroles et la vidéo continuent. Tu entends toujours la première phrase et celle qui suit
une phrase silencieuse. Les [paramètres](settings.md#musique-coupée--chance-par-ligne) te permettent de régler
la probabilité qu’une phrase soit silencieuse.

## Medley

Tu tires cinq chansons l’une après l’autre et tu chantes un extrait de chacune. Dans les deux modes surprise,
tu ne tires que la première. Ces tirages sont gratuits. Ensuite, tu peux dépenser un joker pour remplacer
la dernière chanson. Dans un Challenge, tu ne peux choisir ni genre, ni année, ni autre filtre pendant
ces manches. La meilleure moyenne gagne.

| Mode | Règle |
|---|---|
| **Medley** | Tu vois tout. |
| **Medley à l’aveugle** | Tu ne vois pas les notes. |
| **Medley en tête à l’aveugle** | L’encre cache les notes de la personne en tête au cumul des scores du medley. |
| **Medley sans score** | Tu ne vois pas les scores. |
| **Medley musique coupée** | De temps en temps, le son se coupe pendant une phrase. |
| **Medley surprise** | Tu ne connais que la première chanson à l’avance. |
| **Medley surprise à l’aveugle** | Tu ne connais que la première chanson à l’avance et tu ne vois pas les notes. |

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
