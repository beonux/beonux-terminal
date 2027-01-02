<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Beonux Terminal : guide

Un terminal est une fenêtre où vous donnez des commandes en les écrivant. Beonux Terminal s’ouvre avec votre shell habituel, et lit ses fichiers comme toujours.

## Chaque commande est un bloc

Une commande, ce qu’elle a écrit, son résultat et sa durée vont ensemble. Une commande qui a échoué a un trait rouge à sa gauche.

Elle le dit avec son code : « Échec après 0,02 s (code 3) ». Celle que vous arrêtez vous-même avec Ctrl C dit « Arrêté ».

- **Choisissez un bloc** avec Ctrl Maj ↑ et ↓. Échap le relâche.
- **Son menu** s’ouvre avec Ctrl Maj Entrée : copier le résultat, copier la commande, ou la relancer.
- **Marquez une partie** avec la souris. Avec un doigt, restez sur un mot, puis avancez.

Les blocs fonctionnent avec bash, zsh, fish et Nushell. Les autres shells fonctionnent aussi, mais sans blocs.

## Touches

Dans Beonux, Super fait la même chose que Ctrl et Maj ensemble. Cela vaut pour T, N, W, F, C, V, + et −.

| Touches | Ce qu’elles font |
| :--- | :--- |
| Ctrl Maj B | Afficher ou masquer la liste des sessions |
| Ctrl Maj F1 | Ouvrir ce guide |
| Ctrl Maj F2 | Renommer la session |
| Ctrl Maj Page préc., Page suiv. | Monter ou descendre la session dans la liste |
| Ctrl Maj T, N, W | Nouvel onglet, nouvelle fenêtre, fermer l’onglet |
| Ctrl Maj Q | Quitter Terminal |
| Ctrl Tab, Ctrl Maj Tab | Onglet suivant, onglet précédent |
| Ctrl Maj O, E | Un autre shell à côté de celui-ci, ou en dessous |
| Ctrl Alt et une flèche | Aller au shell de ce côté |
| Ctrl Alt Maj et une flèche | Déplacer le bord de ce côté |
| Ctrl Maj M | Ce shell seul, puis tous de nouveau |
| Ctrl Maj F | Rechercher |
| Ctrl Maj C, V | Copier, coller |
| Ctrl Maj R | Relancer le bloc |
| Ctrl +, Ctrl −, Ctrl 0 | Lettres plus grandes, plus petites, habituelles |
| Maj Page préc., Page suiv., Fin | En arrière, en avant, à la fin |
| Ctrl et un clic | Ouvrir un lien |

## La liste des sessions

Chaque onglet est une session. Dès la deuxième, une liste de toutes les sessions apparaît à gauche. Elles sont rangées sous le nom de leur projet, celui du dossier qui contient `.git`.

Une session qui vous attend monte en haut de la liste. Elle retourne à son projet quand son programme continue.

Un signe à droite d’une ligne dit ce que fait le programme :

| Signe | Sens |
| --- | --- |
| Un anneau avec un point | Vous attend |
| Un anneau en partie plein | Travaille |
| Un disque avec une coche | A terminé, et vous ne l’avez pas vu |
| Un triangle | A échoué |
| Un point | Du nouveau |

Un programme sans signe n’a rien dit de lui-même. Le terminal ne devine pas.

Pour nommer une session, appuyez deux fois sur sa ligne, ou sur Ctrl Maj F2. Entrée garde le nom et Échap l’oublie. Un champ vide rend le nom que donne le programme.

Faites glisser une ligne pour changer l’ordre. Avec un doigt, restez d’abord sur la ligne.

Dans une fenêtre étroite, la liste se pose sur les shells. Le bouton à côté du menu l’ouvre, et Échap la ferme.

## Plusieurs shells dans un onglet

Choisissez **Shell à côté** ou **Shell en dessous** dans le menu. Le nouveau shell démarre dans le même dossier. Celui qui est encadré reçoit ce que vous tapez. Un clic passe à un autre.

Tirez la ligne entre deux shells pour donner plus de place à l’un d’eux. Ctrl Maj W ferme le shell en cours, et l’onglet avec le dernier.

## Après un redémarrage

Si l’ordinateur redémarre ou si le terminal s’arrête, le prochain lancement rend vos fenêtres. Vous retrouvez les onglets, les shells côte à côte et leurs dossiers. Ce qui y tournait ne redémarre pas.

Le texte ne revient pas, car il peut contenir un mot de passe. Rien n’en est écrit sur le disque. Si vous voulez le retrouver, mettez `keep-text = yes` dans les réglages.

## Images

Des programmes peuvent montrer des images dans le texte, comme `kitten icat photo.png`. Une image défile avec ses lignes et grandit avec les lettres. Les images animées ne sont pas affichées.

## Messages et progression

Un programme peut vous prévenir pendant que vous regardez ailleurs, comme un agent d’IA qui vous attend. Le bureau affiche un message, et sa ligne dans la liste reçoit un signe. Un clic sur le message mène à l’onglet.

Une commande qui a duré 10 secondes ou plus annonce aussi sa fin. Le message ne nomme que le programme, car les autres mots peuvent contenir un mot de passe.

## Fermeture

Si une commande est encore en cours, la fenêtre pose la question une fois. Entrée et Échap gardent la commande. Seul le bouton **Fermer** y met fin.

## Réglages

Écrivez-les dans `~/.config/beonux-terminal/settings`. Une modification compte aussitôt, et ce que vous omettez reste tel quel :

```ini
letters = 13             # pixels à la taille de texte habituelle, de 8 à 55
font = Beonux Sans Mono  # une police dont toutes les lettres ont la même largeur
lines = 10000            # lignes gardées, pour les nouveaux onglets, 100000 au plus
theme = system           # ou light (clair), ou dark (sombre)
notices = yes            # ou no : aucun message sur le bureau
keep-text = no           # ou yes : le texte revient après un redémarrage
```

Le programme n’écrit jamais dans ce fichier. Une taille choisie avec une touche ne vaut que pour cette fenêtre. Si vous agrandissez le texte de tout le bureau, ces lettres grandissent aussi.

## Quand quelque chose ne va pas

| Ce que vous voyez | Ce que cela veut dire |
| :--- | :--- |
| Ce programme ne peut pas démarrer | Le programme après `-e`, ou votre shell, n’existe pas ou n’a pas le droit de s’exécuter. **Ouvrir un shell** en lance un à sa place |
| Trop de fichiers sont ouverts | Le système ne donne plus de fichiers au terminal. Fermez un onglet ou une fenêtre, puis réessayez. Ce qui est ouvert continue |
| Une commande ne fait pas de bloc | Son shell ne marque pas les commandes |
| Un réglage ne change rien | La ligne n’a pas de sens pour le programme. Le journal la nomme : `journalctl --user -b \| grep beonux-terminal` |
| Pas d’image | Le programme demande un genre d’image que ce terminal ne connaît pas |

Beonux Terminal n’utilise pas le réseau. Un programme peut mettre du texte dans le presse-papiers, mais il ne peut pas le lire.
