# Taille des dossiers

[English](../folder-sizes.md)

Depuis 0.7.0, LiteCloud conserve dans SQLite la somme des tailles des fichiers
contenus dans chaque dossier, sous-dossiers compris. La corbeille, les fragments
de transfert et les fichiers temporaires sont exclus de ces totaux. Le quota
continue à compter séparément tout le stockage du compte.

Depuis 0.8.0, le même moteur calcule aussi les aires internes : corbeille,
temporaires et fragments. La racine des fichiers sert au
[total persistant de chaque utilisateur](storage-usage.md), sans changer la
taille visible de ses dossiers.

## Calcul progressif

Le service lance automatiquement un seul calcul en arrière-plan. Il lit les noms
et les métadonnées des fichiers, jamais leur contenu. Le calcul initial reste
donc proportionnel au nombre de fichiers, plutôt qu'à leur volume.

Un lot traite au maximum 16 entrées et cède la main après environ 10 ms de
lecture des métadonnées. Une opération disque individuelle peut dépasser cette
durée. Des pauses d'au moins 100 ms séparent les lots et s'allongent lorsque le
disque répond lentement. Au repos, le calcul cherche du travail toutes les deux
secondes. Il utilise le verrou de stockage uniquement lorsqu'il est libre, sans
se placer devant les opérations interactives déjà en attente.

La mémoire de travail contient au plus la liste des noms d'un dossier (2 000
entrées au maximum), un petit lot de métadonnées et les sous-dossiers immédiats.
Les totaux et les dossiers à traiter restent dans SQLite. Il n'y a ni service
supplémentaire, ni dépendance supplémentaire.

Il s'agit d'une priorité coopérative, avec une concurrence et un rythme limités,
pas d'un réglage `nice` ou `ionice` du processus serveur.

## Cohérence et redémarrage

Avant de modifier les fichiers, LiteCloud marque les dossiers concernés comme à
actualiser. Un ajout ou remplacement provoque le recalcul des fichiers immédiats
de leur dossier parent ; les totaux déjà connus des sous-dossiers sont
réutilisés pour remonter vers la racine. Un déplacement conserve les totaux de
son arborescence lorsque la mise à jour se termine normalement. Une copie ou une
restauration découvre progressivement sa nouvelle arborescence.

Un résultat commencé avant une modification est abandonné. Une interruption
conserve les totaux terminés et la file des dossiers à traiter. Le dossier dont
le lot était en cours est repris depuis son début ; les autres dossiers déjà
calculés ne sont pas rescannés uniquement à cause d'un redémarrage.

Une erreur d'accès ou un lien symbolique laisse le total en attente ou périmé,
sans présenter un résultat incomplet comme exact. L'erreur est journalisée sans
nom de fichier ni de compte, puis réessayée au bout de cinq minutes. Les chemins
et les liens symboliques suivent les mêmes restrictions que l'API des fichiers.

Les modifications doivent passer par LiteCloud. Après une intervention directe
sur les fichiers du stockage, arrêter le service et utiliser `reindex` suivant
la [documentation de déploiement](deployment.md). Une réindexation effective
invalide aussi les tailles de ce compte ; `--dry-run` les conserve.

## Affichage et API

Dans les vues liste et grille :

- `Calcul en cours…` indique qu'aucun total complet n'est disponible.
- `≈ 1,2 Gio` montre le dernier total connu pendant son actualisation.
- `1,2 Gio`, sans préfixe, indique un total calculé.
- Un dossier vide calculé affiche `0 o`.

La page actualise uniquement les tailles en attente, via
`GET /api/v1/folder-sizes?path=…`, authentifié par session navigateur. Cette
requête lit SQLite sans parcourir le disque. Les requêtes sont espacées de 2 à
10 secondes, s'arrêtent lorsque les totaux sont prêts et sont suspendues lorsque
la page est masquée. Un changement de dossier annule les requêtes précédentes.
Une erreur d'actualisation est affichée et un rafraîchissement manuel permet de
reprendre.

`GET /api/v1/files` expose `size` et `size_status` (`ready`, `pending` ou
`stale`). L'API des tailles retourne aussi le nouvel ETag, pour préserver les
préconditions des opérations faites depuis la page.

WebDAV expose le total dans `oc:size`, conformément à la
[documentation Nextcloud](https://docs.nextcloud.com/server/stable/developer_manual/client_apis/WebDAV/basic.html).
Une taille encore inconnue vaut `-1`, valeur `SPACE_NOT_COMPUTED` de
[Nextcloud](https://github.com/nextcloud/server/blob/master/lib/public/Files/FileInfo.php).
Pendant une actualisation, le dernier total complet reste disponible. L'ETag du
dossier et de ses parents change lorsque le nouveau total devient disponible.
`DAV:getcontentlength` et `HEAD` conservent une longueur de contenu de zéro pour
les collections ; le total récursif ne représente pas un corps HTTP.

## Mise à jour

La première ouverture en 0.7.0 migre automatiquement SQLite vers le schéma 4. Le
calcul initial commence au démarrage du service et les fichiers restent
accessibles pendant sa progression. Les sauvegardes natives incluent le cache et
prennent en charge la restauration de ce schéma.

Avant la mise à jour, préserver la base et sa clé MFA selon la
[procédure de sauvegarde des métadonnées](administration.md#mettre-à-jour-une-instance-existante).
Un ancien binaire 0.6.x ne peut pas ouvrir le schéma 4 ; un retour nécessite la
base et la clé correspondantes sauvegardées avant migration.
