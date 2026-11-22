# Espace utilisé par compte

[English](../storage-usage.md)

La barre de quota et la liste des comptes dans **Administration** lisent les
dernières mesures enregistrées dans SQLite. Ouvrir ces pages ne déclenche aucun
parcours des fichiers sur disque.

## Ce que mesure LiteCloud

Dans `folder_sizes`, LiteCloud suit quatre répertoires pour chaque compte.
`files` contient les fichiers visibles, `trash` la corbeille, `temporary` les
fichiers temporaires et `chunks` les fragments d’envoi. Un chemin vide désigne
la racine de chaque répertoire. `files` réutilise les
[tailles de dossiers déjà calculées](folder-sizes.md). Les trois autres
répertoires sont internes au serveur.

Lorsque les quatre totaux sont prêts, LiteCloud enregistre une mesure complète
dans `user_storage_totals`. La barre distingue les fichiers, la corbeille et les
transferts (fichiers temporaires et fragments). Sa légende et son texte
accessible donnent les mêmes valeurs. Les trois catégories comptent dans le
quota. La mesure inclut les petits fichiers de métadonnées de la corbeille et
des transferts. Elle additionne les tailles en octets des fichiers. L’espace
occupé en blocs physiques peut être différent.

## Calcul et cohérence

Une même tâche en arrière-plan parcourt les métadonnées des quatre répertoires,
y compris pour les comptes désactivés. Elle utilise des lots de taille et de
durée limitées pour laisser la priorité aux opérations des utilisateurs. Une
liste comporte au plus 2 000 entrées pour un dossier utilisateur et 100 000 pour
un répertoire interne.

LiteCloud marque les totaux concernés avant toute écriture. Il peut réutiliser
les tailles déjà calculées lorsqu’un dossier est mis à la corbeille ou restauré.
Quand un fragment change, LiteCloud recalcule le dossier qui le contient. La
mesure des fichiers temporaires attend la fin des envois et reprend après leur
nettoyage. Un calcul commencé avant une modification est abandonné. Une erreur
de lecture ou un lien symbolique retarde la mesure.

Pendant le recalcul, l’interface affiche la dernière mesure complète avec le
signe `≈`. Si le premier calcul est encore en cours, elle affiche une mesure
inconnue. Lors d’une écriture, LiteCloud mesure toujours le stockage réel avant
d’appliquer le quota. OCS et WebDAV utilisent le total enregistré. Pendant le
premier calcul, ils peuvent mesurer le stockage sur disque et garder ce résultat
trente secondes. L’interface web attend la mesure en arrière-plan.

## API et interface

`GET /api/v1/quota` retourne le quota et les champs `used`, `files`, `trash`,
`transfers` et `size_status` (`ready`, `stale` ou `pending`). Les tailles sont
en octets et valent `null` tant qu’aucune mesure complète n’est disponible.

`GET /api/v1/admin/users` retourne la mesure de chaque compte dans `usage`.
`/api/v1/admin/users/{username}/usage` lit la même mesure. Ces deux routes
exigent le rôle administrateur et une session validée par un second facteur.

La liste des comptes et la barre personnelle relisent SQLite toutes les deux à
dix secondes quand un calcul est en cours. Elles suspendent leurs demandes si la
page est masquée et les arrêtent une fois les résultats prêts. Le bouton
**Actualiser** relit la mesure déjà enregistrée. En cas d’erreur réseau, les
valeurs déjà affichées restent disponibles.

## Redémarrage, réindexation et sauvegarde

Le nettoyage au démarrage peut déclencher une nouvelle mesure des fichiers
temporaires. Les sauvegardes complètes incluent les deux tables. Si vous
intervenez directement sur le disque, arrêtez LiteCloud, puis
[réindexez les fichiers](architecture.md#sauvegarde-et-reconstruction). La
dernière mesure complète reste visible pendant le recalcul et `--dry-run`
conserve le cache. Lors d’une mise à jour depuis une version 0.7.x, LiteCloud
réutilise les tailles des dossiers et calcule la corbeille et les transferts en
arrière-plan.
[Compatibilité des versions SQLite](administration.md#mettre-à-jour-une-instance-existante).
