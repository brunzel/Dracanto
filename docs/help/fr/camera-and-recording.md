# Caméra et enregistrements

## Vous voir derrière les notes

Appuie sur `W` pour activer ou couper la caméra pendant que tu chantes. Son image remplit
l’écran derrière les notes, à la place de la vidéo de la chanson. Ton choix reste valable
jusqu’à la fin de la chanson ou du medley.

Le jeu n’active la caméra de lui-même que si tu actives
[Afficher s’il n’y a pas de vidéo](settings.md#afficher-sil-ny-a-pas-de-vidéo). Il ne conserve pas les
images et ne les envoie nulle part. Seules les captures d’écran (`F12`) les gardent. La caméra
n’a aucun effet sur les points.

Dans les [paramètres](settings.md#caméra), tu peux choisir la caméra, sa résolution et
l’affichage en miroir.

## Si l’image n’apparaît pas

Le jeu indique le problème sous le titre. Tu dois peut-être d’abord autoriser l’accès à la
caméra dans ton système.

- **macOS** te demande la permission la première fois. Ensuite, tu peux la modifier dans
  **Réglages Système → Confidentialité et sécurité → Caméra**.
- Sous **Windows**, autorise les applications de bureau dans **Paramètres →
  Confidentialité et sécurité → Caméra**. Windows N a besoin du Media Feature Pack de Microsoft.
- Sous **Linux**, ton compte doit avoir accès à `/dev/video*`, en général via le groupe `video`.

Certaines caméras ne fonctionnent qu’avec un programme à la fois. Ferme l’autre programme
et appuie de nouveau sur `W`.

## Enregistrer les voix

Active **Paramètres → Microphones → Enregistrer les voix** pour que le jeu garde ce que
chacun chante. Pendant l’enregistrement, un point rouge et le message **Enregistrement des voix**
apparaissent à l’écran.

- Chaque chanteur a son propre fichier WAV, sans la musique. Tous les fichiers d’une manche
  commencent au début de la chanson et sont donc synchronisés. Les pauses sont coupées.
- Si tu chantes avec un [téléphone](open-mic.md#chanter), tu n’as pas de fichier car ta voix reste sur le téléphone.
- Le jeu ne garde les fichiers que si vous chantez jusqu’au bout. Les medleys ne sont pas enregistrés.
- Sur l’écran des résultats, appuie sur `V` pour écouter les voix avec la chanson, puis de nouveau pour arrêter.
- Si le jeu n’a pas pu enregistrer les voix, il te le signale à la fin de la chanson.

Tu trouveras les enregistrements dans le dossier `Dracanto` de ton dossier de musique ou dans le
[dossier que tu as choisi](settings.md#dossier-des-images-et-journaux) pour les images et les journaux.
Chaque manche a son dossier avec la date, l’heure, l’artiste et le titre. Le jeu ne supprime
jamais les enregistrements terminés.

> Sur Mac, le dossier Dracanto peut aussi contenir tes [chansons](songs.md#la-collection-de-chansons).
> Un dossier d’enregistrements ne contient pas de fichier texte avec des notes, il n’apparaît donc pas dans la liste des chansons.

## Captures d’écran

Appuie sur `F12` ou `Impr. écran` pour enregistrer le contenu de l’écran dans un fichier PNG.
Sur un portable, tu dois parfois utiliser `Fn+F12`. Windows se réserve parfois la touche `Impr. écran`.

Le fichier porte un nom comme `Dracanto 2026-12-27 20.15.30.png` et se trouve dans le dossier
`Dracanto` de tes images. Tu peux choisir [un autre dossier](settings.md#dossier-des-images-et-journaux).

## Le récapitulatif de la soirée

Si tu actives **Paramètres → Avancé → Journal de la session**, le jeu crée un fichier texte
avec une ligne par chanson terminée. Tu y retrouves l’heure, le mode, la chanson et le nom de
chaque chanteur avec ses points et sa difficulté. Le fichier porte un nom comme
`Session 2026-12-27 20.15.30.txt` et se trouve dans le même dossier que les captures. En mode
Challenge ou Équipes, les points indiqués sont ceux qui comptent pour la manche. En mode
Chant en équipe, toute l’équipe figure sur la ligne.

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
