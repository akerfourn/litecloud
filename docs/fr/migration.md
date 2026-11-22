# Migrer les fichiers locaux depuis Nextcloud

[English](../migration.md)

LiteCloud peut récupérer les fichiers ordinaires du dossier `files/` de chaque
compte Nextcloud sélectionné. Il crée ses propres comptes, sa base SQLite et son
index de fichiers. Les empreintes de mots de passe locaux compatibles peuvent
être reprises.

## Choisir la méthode de migration

| Méthode                                                     | Quand la choisir                                                                                                                                                                                                                                            |
| ----------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Copier avec `migration import`                              | Vous avez de la place pour une deuxième copie de travail et vous voulez laisser les fichiers d’origine dans le dossier de données Nextcloud.                                                                                                                |
| [Déplacer avec `migration move`](migration-without-copy.md) | Les services tournent sous Linux, leurs dossiers de données se trouvent sur le même système de fichiers local et vous manquez de place pour une deuxième copie. La commande déplace les dossiers et tient un journal pour reprendre ou annuler l’opération. |

Dans les deux cas, prévoyez une sauvegarde indépendante et vérifiée des
fichiers, de la base et de la configuration Nextcloud. Conservez-la à l’écart
des données de travail. Si vous utilisez le snap, `nextcloud.export` peut
exporter ces éléments. Sauvegardez à part les certificats TLS et la
configuration du proxy inverse si vous en avez besoin pour remettre le service
en ligne.
[Guide d’export du snap Nextcloud](https://github.com/nextcloud-snap/nextcloud-snap/wiki/Export-and-Import).

Les étapes ci-dessous supposent que vous avez installé le
[paquet Debian](deployment.md) et que LiteCloud utilisera
`/var/lib/litecloud/data`. Si vous avez déjà démarré LiteCloud ou lancé
`users add`, choisissez un nouveau chemin et renseignez-le dans
`LITECLOUD_DATA_DIR` avant la mise en service. Pour un essai, prévoyez un
dossier de données distinct et, si vous utilisez HTTPS, une adresse dédiée.

## Préparer automatiquement depuis le snap

Effectuez cette étape pendant que Nextcloud et sa base de données sont
accessibles. Le script récupère la liste des comptes locaux et leurs quotas,
puis relève les tailles et les dates des fichiers. Le rapport obtenu pendant que
Nextcloud est en service permet de préparer un essai. Refaites cette étape dans
un nouveau dossier au moment de la bascule.

```sh
sudo nextcloud.occ status
sudo nextcloud.occ config:system:get datadirectory
sudo snap services nextcloud

PREPARATION=/root/litecloud-preparation-test
sudo litecloud-nextcloud-prepare "$PREPARATION" --fallback-quota-gib 1024
sudo python3 -m json.tool "$PREPARATION/report.json"
```

Choisissez un dossier de sortie qui n’existe pas encore, hors des données
Nextcloud. Le script crée ce dossier en mode 0700 et y écrit trois fichiers en
mode 0600.

| Fichier        | Ce qu’il faut vérifier                                                                                                                                                         |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `mapping.json` | Il associe les identifiants Nextcloud à ceux de LiteCloud et fixe les quotas en octets. Relisez la liste des comptes à migrer.                                                 |
| `users.jsonl`  | Il contient les empreintes des mots de passe. Gardez-le privé et évitez de le joindre à un ticket ou de l’afficher dans un journal.                                            |
| `report.json`  | Il indique les volumes à migrer et les comptes qui demandent une vérification. Il contient les identifiants des comptes, sans empreintes de mots de passe ni noms de fichiers. |

Dans le rapport, consultez `users` et `totals.bytes` pour estimer la taille de
la copie. Si `quotas_exceeded` est supérieur à zéro ou si un compte affiche
`quota_exceeded: true`, décidez de son nouveau quota avant de continuer.
Vérifiez `preparation.skipped` pour les comptes sans dossier local `files/`,
`preparation.unmapped_sources` pour les dossiers sans compte dans l’export et
`preparation.fallback_quota_users` pour les comptes auxquels un quota de secours
a été attribué. Les dossiers `files/` vides sont admissibles. Les dossiers
techniques tels que `appdata_*` sont ignorés.

L’option `--fallback-quota-gib 1024` fixe un plafond de 1 Tio pour les comptes
sans quota fini. Adaptez cette valeur à votre installation. L’option ne réserve
aucun espace et laisse en place les quotas finis. Si Nextcloud impose un quota
par défaut fini, le script l’applique aux comptes qui en héritent. Il lit les
réglages standard `files/quota` et `files/default_quota`. Vérifiez les cas où
une autre application Nextcloud définit le quota.

Le script affiche une commande `migration move --dry-run` destinée au
[déplacement sur place](migration-without-copy.md). Pour une copie, utilisez les
commandes d’import ci-dessous. Les tests automatisés simulent les commandes du
snap. Comparez le rapport avec votre installation avant de basculer.

## Choisir manuellement les comptes et leurs quotas

Si vous n’utilisez pas le snap, ou si vous voulez sélectionner ou renommer
certains comptes, préparez un fichier `mapping.json` en UTF-8. Vous pouvez aussi
modifier une copie privée du fichier créé par le script.

```json
{
  "users": [
    {
      "quota": 10737418240,
      "source_user": "old-username",
      "username": "alice"
    }
  ],
  "version": 1
}
```

`source_user` est l’identifiant Nextcloud, qui correspond au nom du dossier
parent de `files/`. `username` est l’identifiant LiteCloud. Utilisez jusqu’à 64
lettres minuscules, chiffres, points, tirets ou caractères de soulignement, et
indiquez un quota positif en octets. `10737418240` octets correspondent à 10
Gio. Chaque identifiant source et chaque identifiant de destination doivent être
uniques. `migration inspect` parcourt uniquement les dossiers sélectionnés.
Vérifiez que la liste contient bien tous les comptes attendus.

Chaque compte sélectionné doit avoir une empreinte de mot de passe compatible
dans l’export. Le fichier de correspondance permet de renommer un compte et
d’ajuster son quota. Pour un compte géré par un annuaire externe, il faut
prévoir une autre méthode de reprise des identifiants.

## Préparer les empreintes de mots de passe

Fournissez un fichier privé `users.jsonl` contenant un objet JSON par ligne et
une entrée par compte sélectionné. Les champs sont `uid`, `password_hash` et
éventuellement `display_name`. Conservez l’empreinte complète avec son préfixe
Nextcloud. L’export est limité à 1 Mio et 1 000 comptes. Sous Linux, le fichier
doit être en mode 0600 et appartenir au compte qui lance l’import.

- `1|$2y$...` correspond à bcrypt avec un coût de 10 à 14.
- `3|$argon2id$v=19$...` correspond à Argon2id avec 19 à 64 Mio, deux à quatre
  passes, un degré de parallélisme de 1 et une empreinte de 32 octets.

Dans ces formats, Nextcloud calcule l’empreinte directement à partir du mot de
passe. LiteCloud lit les fichiers d’export et le dossier de données. Les autres
formats et paramètres sont refusés.
[Code de vérification des mots de passe de Nextcloud](https://github.com/nextcloud/server/blob/master/lib/private/Security/Hasher.php).

À la première connexion web réussie, LiteCloud recalcule normalement l’empreinte
avec ses paramètres Argon2id. Le mot de passe reste le même. Si le mot de passe
est plus court que le minimum actuel ou si une saisie bcrypt atteint 72 octets,
l’ancienne empreinte est conservée jusqu’au prochain changement de mot de passe.

## Simulation et import

### Partir d’une source cohérente

Pour un essai, prenez une copie figée et utilisez des comptes ou des fichiers de
test. Nextcloud peut continuer à servir ses propres données. Pour la bascule,
coupez l’accès des clients Nextcloud et arrêtez les autres processus qui
écrivent dans son dossier de données. Avec le snap, activez le mode maintenance,
refaites la préparation pendant que la base est accessible, puis arrêtez les
services du snap.

```sh
sudo nextcloud.occ maintenance:mode --on
PREPARATION=/root/litecloud-preparation-final
sudo litecloud-nextcloud-prepare "$PREPARATION" --fallback-quota-gib 1024
sudo python3 -m json.tool "$PREPARATION/report.json"
sudo snap stop --disable nextcloud
sudo snap services nextcloud
```

Vérifiez chaque résultat avant de continuer. Avec une installation autre que le
snap, suivez sa procédure pour arrêter le service web et les tâches de fond. Si
vous utilisez `nextcloud.export` pour la sauvegarde finale, lancez-le avant ces
commandes, alors que le snap tourne encore et que l’accès des clients est déjà
bloqué. L’outil gère lui-même le mode maintenance. Si votre méthode de
sauvegarde utilise un instantané hors ligne, prenez-le après l’arrêt des
services. Gardez les données sources figées jusqu’à la fin de l’import.
[Commandes de maintenance de Nextcloud](https://docs.nextcloud.com/server/stable/admin_manual/occ_system.html),
[commandes de gestion des services snap](https://snapcraft.io/docs/how-to-guides/manage-snaps/control-services/).

### Préparer les fichiers accessibles au compte LiteCloud

Dans l’exemple, `/srv/migration/nextcloud-data` désigne un instantané figé ou
une copie de travail privée que le compte système `litecloud` peut déjà
parcourir et lire. La racine contient le marqueur original `.ncdata` ou
`.ocdata`, au même niveau que les dossiers des comptes. Si les droits du snap
empêchent LiteCloud de lire les données d’origine, donnez-lui accès à la copie
ou à l’instantané. Conservez les droits du dossier Nextcloud en service. Si vous
devez faire une copie de travail en plus de la destination, comptez aussi son
volume.

Indiquez `SOURCE=/srv/migration/nextcloud-data` si vous disposez déjà d’un
instantané ou d’une copie de travail lisible par LiteCloud. Sinon, vous pouvez
créer cette copie à l’aide de `rsync`. Avant d’arrêter le snap, relevez le
résultat de `nextcloud.occ config:system:get datadirectory` et renseignez ce
chemin exact dans `NEXTCLOUD_DATA`. Une fois Nextcloud arrêté, vérifiez qu’il
reste de la place pour la copie de travail et pour l’import, puis lancez les
commandes suivantes.

```sh
SOURCE=$(sudo mktemp -d /var/lib/litecloud/nextcloud-source.XXXXXX)
sudo rsync -a --chown=litecloud:litecloud -- "${NEXTCLOUD_DATA:?set the source path}/" "${SOURCE:?working directory missing}/"
sudo chmod 0700 "$SOURCE"
```

Vérifiez que la copie s’est terminée correctement. Gardez dans `SOURCE` le
chemin que vous utiliserez pour les commandes d’import qui suivent.

Dans cet exemple, le script du snap écrit ses exports sous `/root`. Copiez le
fichier de correspondance et les empreintes dans un dossier privé dont LiteCloud
pourra lire le contenu. Relisez le fichier de correspondance et corrigez-le si
nécessaire avant de le copier. Adaptez les chemins et gardez le même terminal
pour réutiliser les variables dans les commandes suivantes.

```sh
PREPARATION=/root/litecloud-preparation-final
DESTINATION=/var/lib/litecloud/data

sudo systemctl stop litecloud
INPUTS=$(sudo mktemp -d /var/lib/litecloud/import-inputs.XXXXXX)
sudo install -o litecloud -g litecloud -m 600 \
  "$PREPARATION/mapping.json" "$PREPARATION/users.jsonl" "$INPUTS/"
sudo chown litecloud:litecloud "$INPUTS"
sudo -u litecloud test -x "$SOURCE"
sudo -u litecloud test -r "$SOURCE/.ncdata" || sudo -u litecloud test -r "$SOURCE/.ocdata"
sudo test ! -e "$DESTINATION" && sudo test ! -L "$DESTINATION"
sudo df -h "$(dirname "$DESTINATION")"
```

Si un test d’accès, de marqueur ou de destination échoue, arrêtez-vous à cette
étape. La destination doit se trouver hors de la source et ne pas encore
exister. Son dossier parent doit exister et être accessible en écriture au
compte système LiteCloud. Le paquet crée `/var/lib/litecloud` à l’installation.
Prévoyez de la place pour les fichiers, SQLite et le fonctionnement de
l’instance. `sudo litecloud-admin` charge la configuration de
`/etc/litecloud/litecloud.env` et exécute les commandes en tant que `litecloud`.
La simulation vérifiera aussi les droits plus bas dans l’arborescence.

### Vérifier l’inventaire, simuler, puis copier

```sh
sudo litecloud-admin migration inspect "$SOURCE" "$INPUTS/mapping.json" --json
sudo litecloud-admin migration import \
  "$SOURCE" "$INPUTS/mapping.json" "$INPUTS/users.jsonl" "$DESTINATION" \
  --dry-run --json
```

Comparez les comptes, le nombre de fichiers et les volumes au rapport de
préparation. La simulation contrôle les noms, les métadonnées, les quotas, la
présence des empreintes compatibles et la destination. Elle ne crée aucun
dossier, ne lit pas le contenu des fichiers et ne réserve pas d’espace.
Expliquez tout écart avant de retirer `--dry-run`.

```sh
sudo litecloud-admin migration import \
  "$SOURCE" "$INPUTS/mapping.json" "$INPUTS/users.jsonl" "$DESTINATION" --json
```

L’import copie les fichiers par blocs de 64 Kio, conserve leurs dates de
modification et remplit l’index dans une transaction SQLite. Les fichiers
Nextcloud restent en place. En cas d’erreur, l’outil retire uniquement la
nouvelle destination qu’il a créée. Un arrêt brutal peut laisser le marqueur
`.migration-pending` dans une destination incomplète. Conservez la source et la
sauvegarde, identifiez la cause et relancez l’import vers un autre dossier.

Sans le paquet, lancez les mêmes commandes avec le binaire `litecloud-server`
sous le compte prévu pour le service. Depuis le dépôt, le préfixe est
`npm run cargo -- run --locked -p litecloud-server --`.

### Activer et vérifier les comptes

1. Vérifiez `LITECLOUD_DATA_DIR` et l’adresse HTTPS dans
   `/etc/litecloud/litecloud.env`. Restreignez l’accès à la nouvelle adresse
   tant que les comptes et leurs seconds facteurs ne sont pas prêts.
2. Service arrêté, lancez `sudo litecloud-admin users list` et comparez la liste
   au rapport. Les comptes importés sont désactivés. Activez le premier compte
   vérifié avec `sudo litecloud-admin users enable alice`. Pour lui attribuer un
   nouveau mot de passe et l’activer en une commande, utilisez
   `sudo litecloud-admin users password alice`. L’index des fichiers est déjà en
   place.
3. Démarrez LiteCloud avec `sudo systemctl start litecloud`. Connectez-vous avec
   le compte vérifié. Ouvrez et téléchargez quelques fichiers représentatifs,
   dont des fichiers volumineux ou des noms avec espaces ou accents, puis
   contrôlez le quota. Configurez la
   [double authentification LiteCloud](administration.md#configurer-la-double-authentification)
   si nécessaire avant d’ouvrir l’accès. Les seconds facteurs et les
   restrictions de connexion Nextcloud doivent être configurés à nouveau.
4. Autorisez un client de bureau ou mobile avec un dossier de synchronisation
   jetable et suivez les
   [vérifications côté client](nextcloud-compatibility.md#essai-densemble-attendu).
   Les clients doivent recevoir de nouveaux mots de passe d’application. Une
   fois la vérification terminée, activez les autres comptes validés, créez une
   [sauvegarde LiteCloud](backups.md) et décidez combien de temps garder les
   exports privés et les fichiers de préparation.

## Bascule et retour à Nextcloud

Gardez les données et la base Nextcloud dans leur état d’origine après la
bascule. Tant que LiteCloud n’a reçu aucune écriture réelle, vous pouvez
rétablir l’accès à l’ancienne instance. Si LiteCloud a servi à modifier des
fichiers, conservez son état actuel et passez en revue les ajouts, modifications
et suppressions avant de rouvrir Nextcloud. Prévoyez comment les répercuter sur
les fichiers, indépendamment de l’ancien index Nextcloud. `files:scan` permet à
Nextcloud d’actualiser son index après une intervention sur disque. Testez à
nouveau la synchronisation avant de reconnecter les dossiers déjà synchronisés.
[Commandes de fichiers de Nextcloud](https://docs.nextcloud.com/server/stable/admin_manual/occ_files.html#files-scan).

Pour revenir à un snap dont tous les services étaient activés, arrêtez LiteCloud
en gardant l’accès des clients bloqué. Une fois les fichiers Nextcloud prêts,
démarrez le snap et quittez le mode maintenance. Lancez `files:scan alice` avant
les essais si vous avez modifié sur disque les fichiers de ce compte pendant le
retour. Si vous aviez personnalisé les services du snap, rétablissez la
configuration relevée avant la bascule.

```sh
sudo systemctl stop litecloud
sudo snap start --enable nextcloud
sudo nextcloud.occ maintenance:mode --off
sudo nextcloud.occ status
```

## Limites et chiffrement

L’import reprend les fichiers locaux ordinaires. Les identifiants de fichiers
Nextcloud, partages, favoris, stockages externes, dossiers d’équipe, corbeilles,
versions, calendriers et contacts restent hors de son périmètre. Les sessions,
mots de passe d’application et seconds facteurs doivent être créés sur
LiteCloud.

Les limites sont de 2 000 objets par dossier, 100 000 par compte, 32 niveaux et
1 024 octets par chemin. Un nom incompatible, un lien symbolique, un fichier
spécial, des métadonnées illisibles ou une date antérieure à 1970 arrêtent
l’import. Linux accepte des noms imprimables que Windows peut refuser à la
synchronisation. Les clients WebDAV doivent encoder les antislashs en `%5C`. Les
chemins absolus, les éléments `.` et `..` et les caractères de contrôle sont
refusés sur tous les systèmes.

Un dossier `files_encryption` à la racine ou dans un compte sélectionné arrête
l’opération. Pour des fichiers chiffrés, récupérez un export déchiffré et
vérifiez son contenu à part. Pensez aussi au chiffrement de bout en bout et aux
clés déplacées. LiteCloud copie les octets tels quels et ne peut pas vérifier
que les fichiers sont en clair.
[Documentation Nextcloud sur le chiffrement](https://docs.nextcloud.com/server/stable/admin_manual/configuration_files/encryption_configuration.html).
