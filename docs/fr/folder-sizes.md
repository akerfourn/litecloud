# Taille des dossiers

[English](../folder-sizes.md)

LiteCloud additionne la taille des fichiers d’un dossier et de ses
sous-dossiers, puis conserve le total dans SQLite. La corbeille et les
transferts en cours font partie de
[l’espace utilisé par le compte](storage-usage.md).

## Calcul progressif

Une seule tâche en arrière-plan lit les noms et les métadonnées des fichiers.
Son temps de calcul dépend surtout du nombre de fichiers. Elle traite jusqu’à 16
entrées par lot et cède la main après environ 10 ms de lecture. Un accès disque
individuel peut durer davantage. Les pauses entre les lots durent au moins 100
ms et s’allongent si le disque répond lentement. Sans travail, la tâche vérifie
la file toutes les deux secondes. Elle laisse la priorité aux opérations de
lecture et d’écriture demandées par les utilisateurs.

En mémoire, LiteCloud garde la liste du dossier en cours (jusqu’à 2 000
entrées), un petit lot de métadonnées et les sous-dossiers immédiats. Les totaux
et la file de travail restent dans SQLite. Ce fonctionnement est interne au
service et n’exige aucun réglage `nice` ou `ionice`.

## Cohérence et redémarrage

Avant d’écrire sur le disque, LiteCloud marque les tailles concernées comme à
recalculer. Après une modification de fichier, il mesure de nouveau le dossier
parent et réutilise les tailles connues des sous-dossiers pour remonter jusqu’à
la racine. Un déplacement achevé réutilise les mesures existantes. Une copie ou
une restauration ajoute les nouveaux dossiers à la file de calcul. Toute
modification pendant le calcul annule le résultat en cours.

Au redémarrage, les totaux terminés et la file de travail sont conservés. Seul
le dossier qui était en cours repart du début. En cas d’erreur de lecture ou de
lien symbolique, la taille reste inconnue ou en attente de recalcul. LiteCloud
consigne l’erreur sans nom de compte ni de fichier et réessaie après cinq
minutes.

Si vous avez modifié le stockage sur disque, arrêtez le service, puis lancez une
[réindexation](architecture.md#sauvegarde-et-reconstruction). Après une
réindexation réussie, LiteCloud recalcule les tailles du compte. Une simulation
avec `--dry-run` conserve les mesures. Les sauvegardes complètes incluent le
cache.
[Compatibilité des versions SQLite](administration.md#mettre-à-jour-une-instance-existante).

## Affichage et API

Dans les vues liste et grille, **Calcul en cours…** indique qu’aucune taille
complète n’est encore disponible. Le signe `≈` précède le dernier total connu
tant que LiteCloud le recalcule. Un dossier vide dont le calcul est terminé
affiche `0 o`.

`GET /api/v1/files` retourne `size` et `size_status` (`ready`, `pending` ou
`stale`). Le navigateur demande les tailles en attente via
`GET /api/v1/folder-sizes?path=…` avec sa session. Cette requête lit SQLite et
retourne aussi le nouvel ETag pour les opérations conditionnelles sur le
dossier. Les requêtes sont espacées de deux à dix secondes, s’arrêtent une fois
le calcul terminé et se mettent en pause quand la page est masquée. Changer de
dossier annule les requêtes précédentes. En cas d’échec, utilisez
**Actualiser**.

WebDAV expose le total récursif dans `oc:size`. Une taille inconnue vaut `-1`
(`SPACE_NOT_COMPUTED` dans Nextcloud). Le dernier total complet reste disponible
pendant le recalcul. Quand il change, LiteCloud met aussi à jour l’ETag du
dossier et de ses parents. Pour une collection, `DAV:getcontentlength` et HEAD
indiquent toujours une longueur de zéro.
[Documentation WebDAV de Nextcloud](https://docs.nextcloud.com/server/stable/developer_manual/client_apis/WebDAV/basic.html).
