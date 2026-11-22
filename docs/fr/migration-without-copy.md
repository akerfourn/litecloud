# Migration sans seconde copie sur le serveur

[English](../migration-without-copy.md)

`migration move` reprend les fichiers ordinaires sur le même système de fichiers
Linux. Les répertoires `<uid>/files` sont renommés vers `users/<id>/files`, sans
recopier leur contenu. SQLite, les identités et un journal de métadonnées sont
créés séparément. Il faut de la place pour ces métadonnées, pas pour une
deuxième copie des centaines de gigaoctets.

Ce parcours exige une sauvegarde indépendante terminée et vérifiée. Pendant sa
copie distante, ne déplacer aucun dossier et ne changer aucun droit. Prévoir une
dernière synchronisation cohérente après arrêt des écritures, ainsi qu'une
sauvegarde distincte de la base et de la configuration Nextcloud. Le journal de
déplacement ne contient pas les fichiers et ne remplace pas cette sauvegarde.

## Essayer avant la bascule

Sans place pour une copie complète, essayer d'abord LiteCloud avec un petit
stockage jetable, un compte d'essai et un domaine distinct. Configurer
temporairement `LITECLOUD_DATA_DIR=/var/lib/litecloud/test-data` dans le fichier
du service, puis créer le compte avec `sudo litecloud-admin users add essai`.
Nextcloud reste actif sur ses propres fichiers ; aucun partage des contenus
n'est configuré.

La destination finale `/var/lib/litecloud/data` doit rester inexistante. Après
les essais, arrêter LiteCloud et remettre ce chemin final dans sa configuration.
Ne pas connecter les anciens dossiers de synchronisation à l'instance d'essai.

## Préparer les entrées

Avec le snap, générer le mapping, les empreintes et l'inventaire automatiquement
sans déplacer les données :

```sh
sudo litecloud-nextcloud-prepare /root/litecloud-preparation \
  --fallback-quota-gib 1024
```

Ce plafond de 1 Tio s'applique seulement aux comptes sans quota fini. Relire
`report.json`, notamment les comptes sans dossier local et les données sans
compte correspondant. La commande affiche ensuite la simulation à exécuter. Voir
la
[préparation automatique](migration.md#préparer-automatiquement-depuis-le-snap).

Pour un autre parcours, utiliser le même `mapping.json`, les mêmes quotas et
l'export privé `users.jsonl` que pour l'[import classique](migration.md). Tous
les comptes sélectionnés doivent être présents dans l'export et leurs empreintes
prises en charge. Ils seront créés inactifs. Vérifier aussi les limites de
fichiers, les cas de chiffrement et le MFA décrits dans ce guide.

Le paquet prépare deux parents distincts :

- `/var/lib/litecloud`, privé pour le compte de service ;
- `/var/lib/litecloud-migrations`, privé pour root, hors du stockage servi.

Choisir un sous-dossier de journal encore inexistant, par exemple
`/var/lib/litecloud-migrations/transition-01`. Le journal contient les chemins,
identités physiques, propriétaires et permissions initiaux. Le serveur web ne
doit pas pouvoir le modifier. Avec les droits habituels du snap, exécuter le
déplacement et ses reprises avec root, en appelant directement le binaire. Le
wrapper `litecloud-admin` abandonne ces privilèges et reste destiné à
l'administration courante.

Exemple de simulation, avec des chemins de préparation à adapter :

```sh
sudo /usr/bin/litecloud-server migration move \
  /var/snap/nextcloud/common/nextcloud/data \
  /migration/mapping.json /migration/users.jsonl \
  /var/lib/litecloud/data \
  /var/lib/litecloud-migrations/transition-01 \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)" --dry-run
```

La simulation ne crée rien, ne renomme rien et ne change aucun propriétaire.
Elle vérifie les comptes, quotas, formats, chemins, volumes et permissions
prises en charge. Une source active peut changer ensuite : l'opération réelle
effectue une préparation définitive hors ligne. Elle teste aussi le renommage
sans remplacement, qui ne peut pas être garanti par une simulation sans
écriture.

## Faire le déplacement hors ligne

Après la sauvegarde et la validation du petit périmètre d'essai :

1. Déconnecter les anciens clients. Passer Nextcloud en maintenance, puis
   arrêter et désactiver tous les services du snap, y compris cron et Redis.
   Éviter aussi un rafraîchissement automatique du snap pendant l'opération.
2. Arrêter LiteCloud. Vérifier la sauvegarde finale des fichiers, de la base et
   de la configuration Nextcloud ; laisser les deux applications arrêtées.
3. Exécuter la commande ci-dessous. Ne pas modifier les fichiers pendant la
   préparation ou le déplacement.

Commandes d'arrêt du snap, à utiliser seulement au moment de la bascule :

```sh
sudo nextcloud.occ maintenance:mode --on
sudo snap stop --disable nextcloud
sudo systemctl stop litecloud
```

Puis, avec la destination et le journal toujours inexistants :

```sh
sudo nice -n 10 ionice -c 2 -n 7 /usr/bin/litecloud-server migration move \
  /var/snap/nextcloud/common/nextcloud/data \
  /migration/mapping.json /migration/users.jsonl \
  /var/lib/litecloud/data \
  /var/lib/litecloud-migrations/transition-01 \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)"
```

L'outil prépare l'index et le journal avant le premier déplacement. Chaque
dossier est renommé avec `RENAME_NOREPLACE`, puis ses parents sont synchronisés
sur disque. Il refuse les destinations occupées et ne bascule jamais vers une
copie suivie d'une suppression si le renommage échoue. Voir
[`renameat2`](https://man7.org/linux/man-pages/man2/rename.2.html).

Les contenus gardent leurs inodes et dates de modification. Les fichiers
deviennent lisibles et modifiables par le seul compte système LiteCloud, en mode
600 pour les fichiers et 700 pour les dossiers. Les anciens UID, GID et modes
sont conservés dans le journal pour le retour. Ce parcours parcourt et modifie
les métadonnées ; ce n'est donc pas instantané sur un disque mécanique. Les
renommages sont atomiques par compte, pas pour toute la migration.

Une fois l'opération terminée :

```sh
sudo litecloud-admin users list
sudo litecloud-admin users enable alice
sudo systemctl start litecloud
```

Adapter les noms et vérifier les accès avant activation. L'index est déjà rempli
: aucune commande `users import` ou `reindex` n'est nécessaire. Nextcloud reste
arrêté et désactivé. Ne pas lui ajouter de liens ou de montages vers les
fichiers utilisés par LiteCloud.

## Reprendre après une interruption

Si un déplacement ou un changement de droits échoue, les données déjà déplacées
sont **conservées**. Un marqueur `.migration-pending` empêche LiteCloud d'ouvrir
un stockage partiel. Ne pas supprimer cette destination, son marqueur ou le
journal pour « recommencer ».

Avec les deux applications toujours arrêtées :

```sh
sudo /usr/bin/litecloud-server migration resume \
  /var/lib/litecloud-migrations/transition-01
```

La reprise vérifie les identités des dossiers et retrouve chaque compte à son
ancien ou à son nouveau chemin, même si le processus s'est arrêté juste après un
renommage. Un chemin remplacé, un volume différent, des contenus modifiés depuis
l'inventaire ou un journal accessible à d'autres comptes arrêtent la reprise. Le
journal ne doit être ni édité, ni déplacé.

Le marqueur `.litecloud-move.json` dans la racine Nextcloud identifie le journal
responsable. Il bloque un second import de cette source pendant la transition.
Une ancienne copie de sauvegarde n'a pas les mêmes identités physiques : ne pas
lui appliquer le journal d'un autre stockage.

## Revenir à Nextcloud

Le retour rend les **fichiers actuels** à Nextcloud. Il conserve les ajouts,
modifications et suppressions effectués dans LiteCloud ; il ne rétablit pas
l'ancien contenu. Les historiques, corbeilles, partages, mots de passe et jetons
des deux applications restent distincts.

Arrêter LiteCloud, garder Nextcloud arrêté et les clients déconnectés :

```sh
sudo systemctl stop litecloud
sudo /usr/bin/litecloud-server migration rollback \
  /var/lib/litecloud-migrations/transition-01
```

L'outil remet les dossiers à leur place sans écrasement. Les objets d'origine
retrouvés par leur identité récupèrent leurs UID, GID et modes enregistrés. Les
nouveaux fichiers utilisent le propriétaire et le groupe du dossier Nextcloud
d'origine, en mode privé 600/700. Les corbeilles et autres données natives
LiteCloud restent dans son stockage ; rien n'est supprimé.

Après succès, LiteCloud reste bloqué par le marqueur : il ne faut pas servir ses
dossiers désormais absents. Pour reprendre un retour interrompu, relancer la
même commande `migration rollback`. `migration resume` refuse de repartir dans
l'autre sens lorsqu'un retour a commencé.

Garder l'accès des clients bloqué au proxy pendant la remise en service de
Nextcloud. Réactiver ses services, réindexer les fichiers avec `files:scan`,
contrôler les erreurs et les comptes, puis seulement rouvrir l'accès. Sa base
n'a pas reçu les opérations LiteCloud : une réindexation peut changer les
identifiants et entraîner une resynchronisation. Les anciens mots de passe
Nextcloud s'appliquent ; un changement de mot de passe dans LiteCloud n'y a pas
été répercuté. Voir le
[guide `occ`](https://docs.nextcloud.com/server/stable/admin_manual/occ_files.html).

Conserver le journal et le marqueur source pour audit. Un nouvel import vers une
nouvelle instance demande d'archiver explicitement ce marqueur après avoir
vérifié que le retour précédent est terminé. Ne pas retirer le blocage du vieux
stockage LiteCloud : repartir d'une destination neuve.

## Limites et conservation du journal

Ce mode est réservé à Linux et aux systèmes de fichiers locaux ext2/ext3/ext4,
XFS, Btrfs et tmpfs. Les couches overlay et les systèmes réseau sont refusés.
Source et destination doivent permettre un renommage sur le même montage. Les
liens symboliques, liens physiques et modes spéciaux sont refusés, ainsi que les
fichiers chiffrés détectés et les limites décrites dans l'import classique. Les
capacités de fichiers (`security.capability`) sont également refusées : il
s'agit de données utilisateur ordinaires.

Le journal externe n'est pas inclus dans `backup create` du stockage natif. Le
conserver séparément, privé, avec la version du binaire utilisée. Il reste
nécessaire pour les droits et le retour sur le stockage d'origine ; une
restauration native depuis une autre copie nécessite une procédure adaptée,
puisque ses inodes diffèrent. Une désinstallation du paquet conserve les
journaux et les fichiers, mais ne revient pas automatiquement à Nextcloud.
