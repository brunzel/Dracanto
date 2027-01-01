# Microphones

Tu peux brancher les micros avant ou après le démarrage du jeu. Dracanto les détecte
sur l’écran de sélection des joueurs et sur la page des micros. Il les attribue
automatiquement, d’abord à raison d’un joueur par appareil. Il n’utilise un deuxième
canal que s’il y a plus de joueurs que d’appareils. Si tous les canaux sont pris,
plusieurs joueurs peuvent partager la première entrée automatique. Trois paires de
micros sans fil suffisent pour chanter à six.

## Attribuer et tester les micros

Ouvre **Paramètres → Microphones → Attribuer et tester les micros**.

![Page indiquant le niveau et la hauteur du son de chaque micro](pictures/microphones.jpg)

1. Choisis le joueur avec les touches `1`–`6`.
2. Choisis l’appareil avec `↑` et `↓`.
3. Choisis le canal avec `←` et `→`. Dans un ensemble de deux micros sans fil, chaque
   micro utilise souvent un canal distinct du même appareil.
4. Chante une note. La page affiche le niveau et la hauteur du son. Le vert indique un
   écart de 10 cents au plus par rapport à la note juste, le doré un écart de 25 cents
   au plus. Un cent vaut un centième de demi-ton.

Si un canal est déjà pris, Dracanto te demande confirmation avant de le réattribuer.
**Annuler** conserve les attributions. **Réattribuer** donne le canal au joueur sélectionné.
Pour le joueur précédent, **Pas de micro** reste affiché jusqu’à ce que tu lui en attribues
un, même si tu redémarres le jeu.

Pour annuler, appuie sur **Échap**, fais un clic droit ou utilise le bouton de retour de
la manette. Tu peux ensuite sauter ce canal avec les flèches ou la croix
directionnelle. Le jeu garde ton choix en mémoire, même quand l’appareil est débranché.

Les micros de l’ordinateur restent aux places **P1** à **P6** quand les joueurs changent
de place. Seuls les micros des téléphones suivent les chanteurs. Dans Open Mic, les invités
peuvent aussi choisir une entrée locale. Si d’anciens paramètres attribuent le même canal
à deux places, seule la première reçoit du son. Sélectionne la place à modifier et choisis
un autre canal.

Tu peux aussi vérifier les micros sur l’écran de sélection des joueurs. Le symbole de
chacun se remplit au son de sa voix.

### Masquer des appareils

Beaucoup de programmes ajoutent des micros que personne n’utilise pour chanter, par
exemple pour la prise en main à distance ou les appels vidéo. Clique sur l’œil à côté de
l’appareil ou sélectionne-le avec `↑` et `↓` et appuie sur `Suppr`. Il ne sera plus attribué
à un joueur ni proposé dans [Open Mic](open-mic.md) ou sur les téléphones.

Les appareils masqués apparaissent en gris en fin de liste sur cette page. Fais la même
chose pour les réafficher. Si un joueur utilisait l’appareil, il le récupère.

## Trois valeurs sous le canal

`Tab` te fait passer du canal aux trois valeurs en dessous. Le **retard du micro** concerne
le micro du joueur sélectionné. Chaque micro a le sien. Les deux autres valeurs s’appliquent
à tout le monde et figurent aussi dans les [paramètres](settings.md#microphones).

| Valeur | Plage | Quand la modifier |
|---|---|---|
| **Seuil de bruit** | de −60 à −20 dB, normalement −40 | Augmente-le si le son des haut-parleurs rapporte des points. Baisse-le si le jeu n’entend pas une voix douce. |
| **Retard du micro** | de 0 à 500 ms par micro, 200 au départ | Augmente-le si ta voix apparaît trop tard sur les notes, par exemple avec un micro sans fil. |
| **Décalage de l’image** | de −300 à +300 ms, normalement 0 | Quand l’image n’est pas synchronisée avec le son, par exemple sur un téléviseur. |

**Pour régler le décalage de l’image**, appuie sur `Tab` jusqu’à sélectionner **Décalage
de l’image**. Regarde le disque clignoter et écoute le clic. Augmente la valeur si le
disque s’allume trop tard et diminue-la s’il s’allume trop tôt. Le décalage déplace les
notes, les paroles et la vidéo. Il ne change jamais le calcul des points.

Si le jeu entend trop faiblement tous les micros, augmente
l’[amplification du micro](settings.md#amplification-du-micro). Après une chanson, le jeu peut
te proposer un [retard du micro](scoring.md#retard-du-micro) plus adapté.

### Ajustement automatique pendant le chant

Dracanto cherche à reconnaître la chanson en cours dans le son de chaque micro. Quand il
la reconnaît clairement, il atténue le son des haut-parleurs avant de détecter la hauteur
de la voix. Si les mesures concordent, il ajuste progressivement la synchronisation du
calcul des points. Le retard enregistré reste intact. Il s’applique au début, après une
pause et quand le jeu ne reconnaît pas la chanson dans le micro, par exemple si tu portes
un casque.

Chaque téléphone utilisé comme micro reçoit de courts extraits stéréo de la chanson par
Wi-Fi et filtre le son sur place. Le son de ton micro reste sur le téléphone. Comme les
autres voix de la pièce peuvent encore s’entendre, tiens le micro près de ta bouche.

### Mesurer le retard

1. Choisis avec `1`–`6` le joueur dont tu veux tester le micro.
2. Tiens le micro comme pour chanter et garde le silence. N’utilise pas de casque.
3. Appuie sur `Entrée`. Les haut-parleurs émettent douze sons en une dizaine de secondes.

Le jeu règle ensuite le retard de ce micro uniquement. `Entrée` interrompt une mesure en
cours. Fais de même pour chacun de tes micros. Le jeu mémorise le retard pour l’appareil
et le canal. Le réglage reste donc valable si un autre joueur prend le micro.

Si le jeu entend trop peu de sons, monte le volume des
[effets sonores](settings.md#effets-sonores) ou des haut-parleurs, ou rapproche-toi de ces derniers.

<!-- id: Phones -->
## Téléphones

Appuie sur `F10` pour afficher le code QR. Sur la page des micros ou pendant les préparatifs,
utilise **Y** ou **Triangle**. Rejoins le même réseau Wi-Fi que l’ordinateur, scanne le code,
saisis ton nom et connecte-toi. Active le micro de ton téléphone pour chanter. Pendant la
[préparation du concours](party.md#joueurs), tu peux voir qui est arrivé et attribuer les
places libres. Pour une soirée où les invités proposent leurs chansons, choisis
[Open Mic](open-mic.md).

Les téléphones du même modèle partagent le retard enregistré. Il est de 120 ms au départ.
Utilise les sons de test décrits plus haut pour le modifier. Pendant une chanson, chaque
téléphone mesure son propre retard indépendamment des autres.

Ici, tu peux attribuer un autre micro à quelqu’un, même le téléphone d’une autre personne.
Ce choix reste valable jusqu’à ce que quelqu’un le modifie. Tous les téléphones restent
dans la liste et chacun indique qui chante avec lui. Pour récupérer ton téléphone, touche
**Sing with this phone** (Chanter avec ce téléphone) sur son écran.

Un téléphone qui a déjà servi de micro reste dans la liste et garde son attribution,
même si tu l’éteins ou si tu redémarres le jeu. Jusqu’à son retour, la liste indique ce
qui manque. Tu n’en as plus besoin ? Clique sur la croix à côté ou appuie sur `Suppr` pour
retirer le téléphone du joueur sélectionné.

Dans [Open Mic](open-mic.md#démarrer-automatiquement), les chansons peuvent démarrer
automatiquement dès que tout le monde est prêt. Un téléphone est prêt dès que son micro
est activé. Un micro relié à l’ordinateur ne l’est qu’après avoir capté une voix.

### Si un téléphone se déconnecte pendant une chanson

Si le jeu ne reçoit rien d’un téléphone pendant deux secondes, par exemple parce que
quelqu’un l’a verrouillé, la chanson se met en pause et le jeu indique à qui appartient
le téléphone. Déverrouille-le, rouvre la page si nécessaire et choisis **Reprendre**.
Le jeu n’attribue jamais de lui-même un autre micro au joueur. Tu peux en choisir un
dans **Paramètres** pendant la pause. Si tu continues sans le téléphone, ce résultat ne
compte ni pour les records ni pour les statistiques. La chanson ne se remettra plus en
pause à cause de ce téléphone tant qu’il ne sera pas revenu.

## Messages concernant les micros

| Message | Signification | Que faire |
|---|---|---|
| **Micro coupé** | L’appareil ne transmet que du silence. | Vérifie l’interrupteur du micro, le volume d’entrée et l’autorisation dans les paramètres de ton système. |
| **Le micro ne fonctionne pas** | Le jeu n’a pas pu ouvrir l’appareil ou celui-ci a cessé d’émettre. | Rebranche-le ou choisis-en un autre. Le jeu réessaie tout seul. |
| **Micro du téléphone éteint** | La page est ouverte sur le téléphone, mais son micro est éteint. | Touche **Turn the microphone on** (Activer le micro) sur le téléphone. |
| **Téléphone non connecté** | Le téléphone est verrouillé, la page est fermée ou la connexion Wi-Fi est perdue. | Déverrouille le téléphone et rouvre la page. |

Ces messages disparaissent dès que le micro fonctionne. Si un micro **n’a pas fonctionné**
pendant une chanson, le résultat de ce joueur ne compte ni pour les records ni pour les
statistiques.

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
