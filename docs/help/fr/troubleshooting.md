# Dépannage

## Le jeu ne trouve aucune chanson

L’écran de choix des chansons indique le dossier dans lequel le jeu a cherché. Vérifie que tes chansons
s’y trouvent et appuie sur `Ctrl+R` (`Cmd+R` sur Mac). Tu peux aussi ajouter le bon dossier dans
**Paramètres → Choix des chansons → Dossiers de chansons**.
La page [Chansons](songs.md#la-collection-de-chansons) indique les dossiers habituels.

## Il manque une chanson

Le fichier texte ou audio contient peut-être une erreur, ou la chanson a plus de deux voix.
Dans **Paramètres → Choix des chansons → Chansons ignorées**, tu verras le nom du fichier et le motif.
Tu peux aussi les voir en lançant le jeu depuis un terminal.

Sur Mac, lance cette commande.

```sh
/Applications/Dracanto.app/Contents/MacOS/Dracanto
```

Sous Windows, lance cette commande depuis le dossier du jeu. Les messages sont enregistrés dans `log.txt`.

```bat
Dracanto.exe 2> log.txt
```

## Le jeu ne m’entend pas

Consulte le [message concernant le micro](microphones.md#messages-concernant-les-micros), puis vérifie les réglages de ton système.

- **macOS**. Dans **Réglages Système → Confidentialité et sécurité → Microphone**, autorise Dracanto à utiliser le micro.
  Dans **Son → Entrée**, vérifie que le niveau bouge. Si tu as lancé le jeu depuis un terminal, autorise aussi ce terminal.
- **Windows**. Dans **Paramètres → Confidentialité et sécurité → Microphone**, autorise les applications de bureau à utiliser le micro.
- **Linux**. Vérifie que l’entrée n’est pas coupée dans les paramètres du son.

## Ma voix est attribuée à un autre joueur

Deux micros branchés sur le même appareil utilisent chacun un canal.
Inverse les canaux dans **Paramètres → Microphones → Attribuer et tester les micros**.

## Les haut-parleurs marquent des points

Le micro capte la chanson. Oriente les haut-parleurs dans une autre direction ou augmente le
[seuil de bruit](settings.md#seuil-de-bruit). Si tu as augmenté l’[amplification du micro](settings.md#amplification-du-micro),
réduis-la.

## Ma voix s’affiche en retard

[Mesure le retard du micro](microphones.md#mesurer-le-retard) ou augmente sa valeur.
Si c’est l’image qui arrive en retard, comme sur certains téléviseurs, règle le
[décalage de l’image](settings.md#décalage-de-limage).

## Un téléphone ne trouve pas le jeu

- Connecte l’ordinateur et le téléphone au même réseau Wi-Fi. Les réseaux invités isolent souvent les appareils.
- Vérifie que le pare-feu de l’ordinateur autorise les connexions à Dracanto.
- Le jeu signe son propre certificat local. En cas d’avertissement, vérifie que l’adresse correspond à celle du code QR que tu viens de scanner.
- Si le téléphone ne transmet aucun son, recharge la page et autorise le navigateur à utiliser le micro.
- Si l’ordinateur a changé de réseau, scanne le nouveau code QR. Les noms et les demandes sont conservés.

Si le téléphone se déconnecte pendant une chanson, consulte [Perte de connexion en cours de chanson](microphones.md#si-un-téléphone-se-déconnecte-pendant-une-chanson).

## La caméra n’affiche aucune image

La page [Caméra et enregistrements](camera-and-recording.md#si-limage-napparaît-pas) indique les autorisations nécessaires pour ton système.

## La manette ne répond pas

- Active **Paramètres → Manette → Utiliser les manettes**.
- Mets la fenêtre du jeu au premier plan. Dans l’[éditeur de chansons](editor.md), appuie sur **View** ou **Share/Create** pour afficher les actions.
- Sous Linux, ton compte doit avoir accès aux périphériques d’entrée. Si tu lances le jeu depuis un terminal, tu verras la liste des manettes détectées.

Si la touche de validation ne te convient pas, active
[Inverser valider et retour](settings.md#inverser-valider-et-retour).

## Les vidéos sont saccadées

- Réduis le nombre de [vidéos du collage](settings.md#vidéos-du-collage) ou choisis l’animation comme
  [arrière-plan](settings.md#arrière-plan).
- Si les vidéos clignotent ou restent noires, désactive le
  [décodage vidéo matériel](settings.md#décodage-vidéo-matériel).
- Lance le jeu avec `RSING_VIDEO_HWACCEL=none` pour vérifier si le problème vient du pilote graphique.
  Consulte les [variables d’environnement](data.md#variables-denvironnement).

## Impossible d’enregistrer un résultat

Vérifie qu’il reste de l’espace sur le disque et appuie sur `F5`.

## Impossible d’enregistrer les paramètres ou les playlists

Vérifie qu’il reste de l’espace sur le disque et que tu as le droit d’écrire dans le [dossier des données](data.md#où-trouver-les-données).
En attendant, tes modifications seront perdues quand tu quitteras le jeu.

## Le jeu a réinitialisé des paramètres endommagés

Le jeu garde l’ancien fichier sous le nom `settings.json.bak` dans le [dossier des données](data.md#où-trouver-les-données).
Les raccourcis endommagés de l’éditeur sont conservés dans `editor-shortcuts.json.bak` et les playlists endommagées dans
`playlists.json.bak`.

## Je veux repartir de zéro

Ferme le jeu et renomme le dossier des données. Le jeu en créera un autre.

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
