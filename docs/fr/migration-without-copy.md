# Migrer sans deuxième copie sur le serveur

[English](../migration-without-copy.md)

Sous Linux, `migration move` déplace les dossiers Nextcloud `<uid>/files`
sélectionnés vers l’arborescence LiteCloud `users/<id>/files`. Les fichiers
restent sur le même système de fichiers local et changent de propriétaire pour
devenir accessibles au compte système LiteCloud. Prévoyez de la place pour
SQLite, le journal privé et le fonctionnement du service.

Gardez une sauvegarde indépendante et vérifiée des fichiers, de la base et de la
configuration Nextcloud. Le journal enregistre le déplacement et les droits
d’origine. Placez la sauvegarde sur un autre support pour pouvoir aussi
récupérer les données en cas de panne du disque.
[Vue d’ensemble de la migration](migration.md).

## Essayer avant la bascule

Installez le [paquet Debian](deployment.md) et laissez Nextcloud servir ses
propres données. Pour essayer LiteCloud, renseignez
`LITECLOUD_DATA_DIR=/var/lib/litecloud/test-data` dans
`/etc/litecloud/litecloud.env`. Créez un compte jetable avec
`sudo litecloud-admin users add trial`, démarrez le service et essayez quelques
envois et téléchargements sur une adresse distincte. Si vous testez un client de
synchronisation, donnez-lui un dossier jetable.

Après l’essai, arrêtez LiteCloud et renseignez le chemin définitif dans
`LITECLOUD_DATA_DIR`. Laissez ce dossier inexistant. Les exemples utilisent
`/var/lib/litecloud/data`. Si vos données sont sur un autre montage, suivez le
[guide de configuration du stockage](deployment.md#installer-et-paramétrer),
notamment pour autoriser systemd à écrire au bon endroit.

## Préparer les fichiers de migration

Les exemples supposent que le snap et LiteCloud sont installés sur le même
serveur Linux. Adaptez les chemins et gardez le même terminal pour réutiliser
les variables. Relevez le chemin exact de la source pendant que Nextcloud
fonctionne. Notez quels services snap sont activés au démarrage pour pouvoir
rétablir les mêmes réglages si vous revenez à Nextcloud.

```sh
NEXTCLOUD_DATA=$(sudo nextcloud.occ config:system:get datadirectory)
DESTINATION=/var/lib/litecloud/data
JOURNAL=/var/lib/litecloud-migrations/cutover-01
PREPARATION=/root/litecloud-preparation-test

sudo snap services nextcloud
sudo findmnt -o TARGET,SOURCE,FSTYPE --target "$NEXTCLOUD_DATA"
sudo findmnt -o TARGET,SOURCE,FSTYPE --target "$(dirname "$DESTINATION")"
sudo df -h "$(dirname "$DESTINATION")" "$(dirname "$JOURNAL")"
```

Comparez les montages de la source et du dossier parent de la destination. Ils
doivent permettre un renommage d’un emplacement à l’autre. Deux chemins sur un
même disque peuvent utiliser des montages différents. Le journal doit se trouver
dans un dossier parent privé et déjà créé, à l’écart des deux dossiers de
données. Le paquet Debian crée `/var/lib/litecloud-migrations` pour `root`.
Laissez les dossiers de destination et du journal inexistants. Le compte système
LiteCloud ne doit pas pouvoir modifier le journal.

Pendant que Nextcloud est en service, générez les fichiers de préparation et
relisez l’inventaire. Pour une autre installation que le snap, préparez
vous-même le fichier de correspondance et l’export des empreintes.
[Fichiers de préparation et champs du rapport](migration.md#préparer-automatiquement-depuis-le-snap).

```sh
sudo litecloud-nextcloud-prepare "$PREPARATION" --fallback-quota-gib 1024
sudo python3 -m json.tool "$PREPARATION/report.json"

sudo /usr/bin/litecloud-server migration move \
  "$NEXTCLOUD_DATA" "$PREPARATION/mapping.json" "$PREPARATION/users.jsonl" \
  "$DESTINATION" "$JOURNAL" \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)" --dry-run --json
```

Vérifiez les comptes, les quotas et les volumes. La simulation contrôle les
chemins, le système de fichiers, les droits et les empreintes sans déplacer de
fichiers ni changer de propriétaire. En cas d’erreur, résolvez-la avant de
poursuivre. Le déplacement réel refait les vérifications à l’arrêt, notamment
celle du renommage sans écrasement. Lancez le binaire directement avec `sudo`.
`litecloud-admin` utilise le compte système LiteCloud, qui n’a pas accès aux
exports de `root` et ne peut pas changer le propriétaire des fichiers Nextcloud.

## Déplacer les dossiers à l’arrêt

### Geler les écritures et refaire la préparation

Mettez les clients de synchronisation en pause et coupez l’accès à Nextcloud
pendant l’opération. Arrêtez aussi les tâches externes qui peuvent écrire dans
les dossiers de données. Empêchez une mise à jour automatique du snap pendant le
déplacement. Selon votre version de snapd, vous pouvez suspendre temporairement
les mises à jour de ce snap.
[Gestion des mises à jour des snaps](https://snapcraft.io/docs/how-to-guides/manage-snaps/manage-updates/).

Activez le mode maintenance et refaites la préparation dans un **nouveau
dossier** tant que la base est accessible. Relisez le nouveau rapport, puis
arrêtez les services du snap et LiteCloud. Pour la sauvegarde finale, lancez
`nextcloud.export` avant cette séquence avec l’accès des clients déjà bloqué, ou
prenez un instantané hors ligne après l’arrêt des services. Vérifiez la
sauvegarde avant de déplacer les fichiers.
[Gestion des services snap](https://snapcraft.io/docs/how-to-guides/manage-snaps/control-services/).

```sh
sudo nextcloud.occ maintenance:mode --on
PREPARATION=/root/litecloud-preparation-final
sudo litecloud-nextcloud-prepare "$PREPARATION" --fallback-quota-gib 1024
sudo python3 -m json.tool "$PREPARATION/report.json"
sudo snap stop --disable nextcloud
sudo snap services nextcloud
sudo systemctl stop litecloud
```

Vérifiez que tous les services Nextcloud sont inactifs et que LiteCloud est
arrêté. Contrôlez `LITECLOUD_DATA_DIR` et l’adresse HTTPS exacte dans
`/etc/litecloud/litecloud.env`. Vérifiez que les dossiers parents attendus
existent. La destination et le journal doivent encore être inexistants.

### Refaire une simulation, puis lancer le déplacement

```sh
sudo test ! -e "$DESTINATION" && sudo test ! -L "$DESTINATION"
sudo test ! -e "$JOURNAL" && sudo test ! -L "$JOURNAL"

sudo /usr/bin/litecloud-server migration move \
  "$NEXTCLOUD_DATA" "$PREPARATION/mapping.json" "$PREPARATION/users.jsonl" \
  "$DESTINATION" "$JOURNAL" \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)" --dry-run --json
```

Si la simulation aboutit et que les comptes et volumes correspondent à ce que
vous voulez déplacer, lancez la même commande sans `--dry-run`.

```sh
sudo nice -n 10 ionice -c 2 -n 7 /usr/bin/litecloud-server migration move \
  "$NEXTCLOUD_DATA" "$PREPARATION/mapping.json" "$PREPARATION/users.jsonl" \
  "$DESTINATION" "$JOURNAL" \
  --uid "$(id -u litecloud)" --gid "$(id -g litecloud)" --json
```

Attendez le résultat `"operation": "move-complete"` avant de démarrer LiteCloud.
L’outil prépare l’index et écrit le journal avant le premier déplacement. Il
utilise `RENAME_NOREPLACE` et synchronise les dossiers parents sur disque. Le
renommage est atomique pour chaque compte. Les fichiers conservent leur inode et
leur date de modification. Ils appartiennent désormais au compte système
LiteCloud, en mode 0600 pour les fichiers et 0700 pour les dossiers. Le journal
conserve les propriétaires et les modes d’origine. Cette mise à jour des
métadonnées peut prendre du temps sur un disque lent.

### Vérifier LiteCloud avant de reconnecter les clients

Suivez les
[étapes d’activation et de vérification des comptes](migration.md#activer-et-vérifier-les-comptes).
L’index est déjà prêt et les comptes sont désactivés. Activez un compte après
vérification, testez la connexion et le téléchargement de quelques fichiers,
puis essayez un dossier de synchronisation jetable. Configurez de nouveau les
seconds facteurs et les mots de passe d’application nécessaires dans LiteCloud.
Gardez Nextcloud à l’arrêt pendant ces vérifications.

## Reprendre après une interruption

Si un déplacement ou un changement de droits échoue, gardez les deux services
arrêtés. Conservez la destination et le journal. Le marqueur
`.migration-pending` empêche LiteCloud de démarrer avec des données incomplètes.

```sh
sudo /usr/bin/litecloud-server migration resume "$JOURNAL" --json
```

Utilisez le chemin d’origine du journal et attendez `move-complete` avant
d’activer des comptes ou de démarrer LiteCloud. Le journal identifie les
dossiers sur disque et retrouve ceux qui ont déjà été déplacés, même après un
arrêt juste après le renommage. La reprise s’arrête si un chemin a été remplacé,
si les données ont changé, si le montage est différent ou si le journal n’est
plus privé. Gardez les montages et les droits d’origine pendant que vous
cherchez la cause.

Le marqueur `.litecloud-move.json` dans le dossier de données Nextcloud
identifie le journal et empêche un autre import de la source pendant la
transition. Laissez-le en place. Une sauvegarde restaurée a d’autres identités
sur disque et demande une procédure de récupération distincte.

## Revenir à Nextcloud

Le retour remet les **fichiers actuels** dans l’instance Nextcloud arrêtée. Il
tient compte des ajouts, modifications et suppressions faits dans LiteCloud.
Gardez les deux services arrêtés et les clients déconnectés le temps de
l’opération.

```sh
sudo systemctl stop litecloud
sudo /usr/bin/litecloud-server migration rollback "$JOURNAL" --json
```

Attendez `"operation": "move-returned"` avant de redémarrer Nextcloud. L’outil
remet le propriétaire et les droits d’origine sur les fichiers qu’il reconnaît.
Les nouveaux fichiers et dossiers reprennent le propriétaire et le groupe du
dossier d’origine, avec les modes 0600 et 0700. La corbeille et les métadonnées
LiteCloud restent dans son dossier de données. Si le retour s’interrompt,
relancez `migration rollback` avec le même journal. LiteCloud reste bloqué après
le retour des fichiers.

Gardez l’accès bloqué au proxy et fermez les autres accès directs à Nextcloud.
Rétablissez les services du snap dans leur état précédent. Voici l’exemple d’une
installation standard dont tous les services étaient activés, pour le compte
`alice`.

```sh
sudo snap start --enable nextcloud
sudo nextcloud.occ maintenance:mode --off
sudo nextcloud.occ files:scan alice
sudo nextcloud.occ status
```

Si certains services étaient désactivés, réactivez uniquement ceux que vous
aviez notés. Lancez l’analyse pour chaque compte rendu à Nextcloud, en utilisant
son identifiant Nextcloud d’origine. Quittez le mode maintenance avant
l’analyse. Attendez qu’elle se termine et ouvrez quelques fichiers
représentatifs avant de reconnecter les clients. Ceux-ci peuvent devoir
resynchroniser leurs dossiers. Nextcloud conserve ses propres mots de passe,
jetons et métadonnées.
[Analyse des fichiers Nextcloud](https://docs.nextcloud.com/server/stable/admin_manual/occ_files.html#files-scan).

Conservez le journal et le marqueur source. Pour une prochaine migration,
vérifiez que le retour s’est terminé, archivez l’ancien marqueur et choisissez
une nouvelle destination et un nouveau journal. Laissez l’ancien stockage
LiteCloud bloqué.

## Limites et conservation du journal

Le déplacement prend en charge ext2/ext3/ext4, XFS, Btrfs et tmpfs sous Linux.
La source et la destination doivent permettre des renommages sur le même montage
local. Les systèmes de fichiers réseau et overlay, les liens symboliques et
physiques, les modes spéciaux, les capacités de fichiers (`security.capability`)
et le chiffrement Nextcloud détecté sont refusés.
[Limites d’import des fichiers](migration.md#limites-et-chiffrement).

`backup create` sauvegarde les données LiteCloud. Sauvegardez le journal externe
à part, gardez-le privé et notez la version du binaire. La restauration des
propriétaires à partir du journal dépend des identités d’origine sur disque. La
désinstallation du paquet conserve les fichiers et les journaux.
