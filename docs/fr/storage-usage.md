# Stockage utilisé par compte

[English](../storage-usage.md)

Depuis 0.8.0, les interfaces web lisent des statistiques persistantes dans
SQLite. Ouvrir l'administration, actualiser sa liste ou afficher le quota
personnel ne déclenche aucun parcours des fichiers.

## Mesures conservées

Le cache des dossiers distingue quatre aires par utilisateur dans `folder_sizes`
: `files`, `trash`, `temporary` et `chunks`. Le chemin vide représente leur
racine. La racine `files` réutilise les tailles de dossiers déjà mesurées. Les
aires internes restent invisibles dans la liste des fichiers et dans WebDAV.

Quand les quatre racines sont prêtes, une mesure complète est publiée dans
`user_storage_totals`. Elle contient les fichiers, la corbeille et la somme des
temporaires et fragments. Elle reste disponible pendant les actualisations et
après redémarrage. Les lectures utilisent des index par utilisateur ; aucun
cache de fichiers ni serveur supplémentaire n'est nécessaire.

La barre montre les fichiers en vert, la corbeille en ocre et les transferts en
gris bleu. Les légendes et le texte accessible donnent aussi les valeurs. La
corbeille et les transferts sont inclus dans le quota global. Comme le contrôle
de quota existant, cette mesure inclut les petits fichiers de métadonnées des
archives et des transferts ; elle représente les tailles logiques, pas les blocs
physiques alloués par le système de fichiers.

## Calcul et cohérence

Un seul moteur en arrière-plan traite les quatre aires, y compris pour les
comptes désactivés. Il conserve les limites du calcul des dossiers : lots de 16
entrées, environ 10 ms de métadonnées par lot, pauses adaptatives et priorité
aux opérations interactives. Il ne lit jamais le contenu des fichiers. Les
listes de noms sont bornées à 2 000 pour les dossiers utilisateur et à la limite
d'inventaire de 100 000 pour les aires internes.

Les mutations invalident les racines concernées avant de modifier les fichiers.
Un dossier archivé ou restauré réutilise ses mesures, puisque son arborescence
est renommée sans changer les contenus. Les fragments remplacés ou supprimés
invalident aussi leur dossier. Les temporaires ne sont pas déclarés stables
pendant une réception active ; leur nettoyage réveille leur mesure.

Les compteurs d'aires ne sont pas mélangés pendant une actualisation : la
dernière mesure complète reste affichée avec `≈`. Une valeur encore inconnue
reste en attente, jamais à zéro. Un résultat antérieur à une mutation ne peut
pas être publié comme actuel. Une erreur ou un lien symbolique diffère le calcul
au lieu de publier un total incomplet.

Les vérifications effectives de quota lors des écritures continuent à mesurer le
stockage réel. Un compteur d'affichage périmé ne permet pas de contourner le
quota. Les clients OCS/WebDAV réutilisent le total persistant lorsqu'il existe ;
pendant son initialisation, leur repli historique peut encore mesurer le
stockage et conserver le résultat trente secondes. Les lectures web n'utilisent
pas ce repli.

## API et interface

`GET /api/v1/quota` retourne le quota et une mesure : `used`, `files`, `trash`,
`transfers` et `size_status` (`ready`, `stale` ou `pending`). Les nombres sont
des octets et peuvent valoir `null` tant qu'aucune mesure complète n'est
disponible.

`GET /api/v1/admin/users` inclut cette mesure dans `usage` pour chaque compte.
L'endpoint `/api/v1/admin/users/{username}/usage` reste disponible et lit le
même cache. L'administration conserve ses contrôles de rôle et de session avec
2FA.

La liste admin et le quota personnel relisent SQLite toutes les deux à dix
secondes uniquement lorsqu'une mesure est attendue. Ils suspendent ces demandes
en page masquée et les arrêtent quand les résultats sont prêts. Le bouton
Actualiser relit le cache ; il ne force pas un inventaire du disque.

## Redémarrage, réindexation et sauvegarde

Le schéma SQLite 6 conserve les tailles de fichiers déjà calculées en 0.7.x. La
première mesure de la corbeille et des transferts est progressive. Les
sauvegardes natives conservent les deux tables. Le nettoyage des temporaires au
démarrage invalide leur seule aire, sans forcer un nouvel inventaire des
fichiers et de la corbeille.

Après une modification directe du stockage, arrêter le service et utiliser
`reindex`, comme indiqué dans la [documentation de déploiement](deployment.md).
La dernière mesure complète reste disponible pendant le recalcul. Une
réindexation en simulation ne modifie pas les compteurs.

Sauvegarder la base et sa clé MFA avant installation suivant la
[procédure d'administration](administration.md). Un retour vers 0.7.x demande la
base correspondante d'avant migration.
