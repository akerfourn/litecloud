# Déploiement sous Linux

[English](../deployment.md)

LiteCloud tourne sous un compte système dédié, derrière un proxy inverse HTTPS.
Le paquet contient le binaire Rust, SQLite et l’interface web compilée. Si le
serveur dispose de peu de mémoire, construisez le paquet sur une autre machine.

## Construire le paquet Debian

Sur la machine de développement, installez Node.js, démarrez un moteur Docker en
mode Linux, puis lancez la construction.

```sh
npm run package:deb
```

Le script utilise Docker directement ou, sous Windows, celui de la distribution
WSL par défaut. Il compile l’interface et le binaire, lance les tests Rust sous
Linux, puis vérifie l’installation, la mise à jour, la désinstallation et le
proxy HTTPS dans un conteneur Ubuntu 22.04. Le paquet
`litecloud_<version>_amd64.deb` apparaît dans `target/packages/`. Docker reçoit
uniquement les fichiers nécessaires à la construction. Vos données et
l’historique Git restent hors du contexte de construction.

La compilation utilise Debian 12 et le compilateur stable fourni par
`rust:bookworm`. Le paquet exige glibc 2.34 au minimum. `dh_shlibdeps` détermine
les bibliothèques à déclarer comme dépendances. La CI cible amd64. Pour
construire sur ARM64, utilisez `npm run package:deb -- linux/arm64` avec un
moteur Docker compatible, puis vérifiez le paquet sur cette architecture.

GitHub Actions construit le paquet Debian lorsqu’un push sur une branche change
la version dans `debian/changelog`. Utilisez la même commande en local pour
vérifier le paquet avant de changer sa version.

Sur la branche par défaut, GitHub Actions publie le paquet amd64 après la
réussite des vérifications. Le tag reprend la version Debian complète, par
exemple `debian/0.12.1-1`. Pour une version de LiteCloud sans suffixe, les notes
figurent dans `docs/releases/<version-debian>.md`. Les versions avec un suffixe
comme `alpha`, `beta` ou `rc` sont signalées comme préversions sur GitHub et
reçoivent un message générique pour les essais. Pour publier une version déjà
présente sur la branche par défaut, lancez le workflow **ci** depuis l’onglet
**Actions**.

## Installer et paramétrer

Transférez le paquet sur le serveur et utilisez le nom du fichier construit.

```sh
sudo apt install ./litecloud_0.12.1-1_amd64.deb
sudoedit /etc/litecloud/litecloud.env
```

| Chemin                                  | Usage                                                   |
| --------------------------------------- | ------------------------------------------------------- |
| `/usr/bin/litecloud-server`             | Serveur et commandes hors ligne                         |
| `/usr/sbin/litecloud-admin`             | Commandes avec le compte et la configuration du service |
| `/usr/sbin/litecloud-nextcloud-prepare` | Préparation de la migration depuis le snap Nextcloud    |
| `/usr/share/litecloud/web/`             | Interface web compilée                                  |
| `/etc/litecloud/litecloud.env`          | Configuration réservée à `root`, mode `0600`            |
| `/var/lib/litecloud/data/`              | Stockage privé créé à la première utilisation           |
| `/var/lib/litecloud-migrations/`        | Journaux de migration réservés à `root`                 |

L’installation crée le compte système `litecloud` et le dossier privé
`/var/lib/litecloud` (mode `0700`). Le sous-dossier `data/` reste disponible
pour une migration. Créez le premier compte LiteCloud et démarrez le service
lorsque la configuration est prête.

Indiquez l’origine HTTPS exacte de LiteCloud, sans chemin.

```sh
LITECLOUD_DATA_DIR=/var/lib/litecloud/data
LITECLOUD_LISTEN=127.0.0.1:8081
LITECLOUD_MAX_UPLOAD_BYTES=1073741824
LITECLOUD_PUBLIC_URL=https://litecloud.example.com
LITECLOUD_WEB_DIR=/usr/share/litecloud/web
```

Utilisez des valeurs littérales compatibles avec le shell et `EnvironmentFile`
de systemd. Les chemins doivent être absolus, avec des guillemets s’ils
contiennent des espaces. Évitez `export`, les commandes et les références à
d’autres variables. systemd et `litecloud-admin` chargent ce fichier. dpkg le
traite comme un fichier de configuration à conserver lors des mises à jour.

Le paquet utilise le port 8081 pour laisser le port 8080 au snap Nextcloud.
Vérifiez que le port est libre avec `sudo ss -ltnp '( sport = :8081 )'`.
Vérifiez aussi le port si vous avez conservé une ancienne configuration qui
utilisait 8080. Le serveur de développement Vite et `npm run preview` utilisent
toujours le serveur local sur le port 8080.

Pour une première installation, créez un compte. Si vous migrez depuis
Nextcloud, suivez d’abord le [guide de migration](migration.md), car l’import
exige un dossier de destination encore absent.

```sh
sudo litecloud-admin users add alice
```

Saisissez un mot de passe d’au moins huit caractères. Le quota initial est de 10
Gio. Ajoutez `--quota-gib 20` pour passer à 20 Gio. Configurez HTTPS puis
démarrez le service.

```sh
sudo systemctl enable --now litecloud
sudo systemctl status litecloud
sudo journalctl -u litecloud -n 50
```

Le service écoute sur l’interface locale et peut écrire dans
`/var/lib/litecloud` avec `UMask=0077`. `MemoryMax=256M` limite la mémoire du
processus. Un dépassement peut provoquer son redémarrage. Mesurez la
consommation sur votre serveur.

Pour utiliser un autre volume, montez-le dans `/var/lib/litecloud` ou adaptez
`ReadWritePaths` avec `sudo systemctl edit litecloud`, puis relancez
`sudo systemctl daemon-reload`. systemd ne remplace pas `LITECLOUD_DATA_DIR`
dans ce réglage. Utilisez un vrai répertoire pour les données. Si Nextcloud est
encore installé, conservez les droits de son stockage.

## Configurer nginx et la coexistence avec le snap

Si un proxy occupe déjà les ports 80 et 443, utilisez-le aussi pour LiteCloud.
Vérifiez les ports utilisés par le snap Nextcloud. Pendant l’essai, utilisez un
domaine distinct pour que les clients existants continuent à joindre Nextcloud.

L’exemple `nginx-litecloud.conf` figure dans `deploy/` dans le dépôt, à la
racine de l’archive CI et dans `/usr/share/litecloud/examples/` après
installation du paquet. Adaptez le nom de domaine, les certificats et les
adresses d’écoute. Si nginx dispose déjà d’un hôte TLS pour cette adresse,
reprenez son bloc `location /`. Le paquet vous laisse configurer le proxy.

L’exemple transmet les requêtes et réponses en continu en HTTP/1.1 vers
`127.0.0.1:8081`. Il désactive la mise en cache et les nouvelles tentatives
automatiques de nginx vers le serveur. Le journal d’accès contient la date, la
méthode, le statut, la taille et la durée. Les erreurs nginx peuvent contenir
l’URI. Réservez leur lecture aux administrateurs et laissez le mode de débogage
désactivé.
[Requêtes et tamponnement dans nginx](https://nginx.org/en/docs/http/ngx_http_proxy_module.html#proxy_request_buffering)
·
[Réponses et tamponnement dans nginx](https://nginx.org/en/docs/http/ngx_http_proxy_module.html#proxy_buffering).

```sh
sudo nginx -t
sudo systemctl reload nginx
```

Les tests du paquet vérifient HTTPS, les cookies Secure, la transmission des
requêtes HTTP `chunked` sans attendre la requête entière, la reprise des
téléchargements et le contrôle de l’origine. Sur votre serveur, vérifiez le DNS,
les certificats, le routage et l’état du service systemd.

Pour Caddy, adaptez le `Caddyfile` fourni au même endroit.

```caddyfile
litecloud.example.com {
    reverse_proxy 127.0.0.1:8081 {
        transport http {
            response_header_timeout 1h
        }
    }
}
```

Validez la configuration avant de recharger le proxy. Évitez de mettre les
réponses privées en cache et de stocker un envoi complet avant de le
transmettre. Par défaut, un fichier peut atteindre 1 Gio dans la limite du quota
disponible. Un envoi peut durer une heure, avec au plus 30 secondes sans
réception. [Installation de Caddy](https://caddyserver.com/docs/install) ·
[Configuration du proxy inverse](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy).

## Administration et sauvegardes

Les personnes autorisées à administrer l’instance peuvent modifier les quotas
depuis l’interface web avec la double authentification. Le service reste actif.
Voir le [guide d’administration](administration.md).

Arrêtez le service avant d’exécuter une commande qui prend le verrou de
l’instance. `litecloud-admin` utilise le compte et la configuration du service.

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users list
sudo litecloud-admin users password alice
sudo litecloud-admin users export --output /var/lib/litecloud/accounts.json
sudo systemctl start litecloud
```

Conservez des [sauvegardes complètes et vérifiées](backups.md) et gardez une
copie de l’export des identités à part. Cet export ne contient aucun mot de
passe ni jeton. Si vous disposez seulement des fichiers et de cet export,
préservez d’abord l’état endommagé. Utilisez ensuite `users import`,
`reindex alice --dry-run`, `reindex alice` et `users password alice` pour
rétablir le compte.

## Clients et validation avant bascule

Ouvrez l’adresse HTTPS et essayez d’abord des fichiers de test. Dans une
application Nextcloud, ajoutez l’origine HTTPS et autorisez chaque appareil dans
le navigateur. Un client WebDAV générique utilise un mot de passe d’application
et l’adresse `https://litecloud.example.com/remote.php/dav/files/alice/`.

Vérifiez l’envoi, le téléchargement, la modification, le déplacement, la
suppression et la reprise avec les versions des clients que vous utilisez. Pour
une première synchronisation, choisissez un dossier local de test plutôt qu’un
dossier déjà relié à Nextcloud.
[Vérifications côté client](nextcloud-compatibility.md#essai-densemble-attendu).

## Mise à jour et désinstallation

La version du paquet figure dans `debian/changelog`. Dans `0.12.1-1`, `0.12.1`
est la version de LiteCloud utilisée par Rust et npm, et `-1` indique la
première révision Debian de cette version. Les révisions suivantes permettent de
corriger le paquet sans changer la version de l’application. La construction
vérifie que le binaire et le paquet annoncent la même version de LiteCloud.

1. Vérifiez votre [sauvegarde](backups.md). Si elle nécessite un arrêt, remettez
   ensuite le service dans l’état souhaité après la mise à jour.
2. Installez le nouveau paquet avec
   `sudo apt install ./litecloud_<version>_amd64.deb` en utilisant le nom du
   fichier.
3. Examinez les choix de configuration proposés par dpkg, puis vérifiez l’état
   du service, les journaux et les opérations courantes sur les fichiers.

Après configuration, le paquet redémarre le service s’il tournait déjà. Un
service arrêté le reste. Le réglage de démarrage automatique est conservé. Le
paquet respecte les règles locales `policy-rc.d` et saute le redémarrage en
l’absence d’un gestionnaire systemd actif. Si systemd signale une erreur au
redémarrage, la configuration du paquet échoue. Pour que le paquet redémarre
LiteCloud, laissez le service actif avant l’installation.
[Configuration de dh_installsystemd](https://manpages.ubuntu.com/manpages/jammy/man1/dh_installsystemd.1.html).

SQLite met le schéma à jour à l’ouverture de la base.
[Versions du schéma et procédure de restauration](administration.md#mettre-à-jour-une-instance-existante).
Avant la mise à jour, sauvegardez ensemble la base, sa clé `.mfa-key` et les
fichiers de l’instance.

`sudo apt remove litecloud` conserve la configuration.
`sudo apt purge litecloud` retire les fichiers de configuration fournis avec le
paquet. Les deux commandes conservent le compte système et les données.

## Installation manuelle

L’archive CI `litecloud-linux.tar.gz` contient le binaire, `dist/`, des exemples
de service et de proxy, la documentation et la licence. Si votre système ne
dispose pas de dpkg, créez un compte système dédié et adaptez
`litecloud.service`. Cet exemple utilise `/opt/litecloud` pour l’application et
`/var/lib/litecloud` pour les données. Avec le paquet Debian, les données
résident dans `/var/lib/litecloud/data`. Avant d’utiliser l’archive, vérifiez
que la glibc de votre serveur est compatible avec le binaire compilé en CI.
