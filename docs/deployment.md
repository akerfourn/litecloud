# Déploiement Linux

Cette version vise un petit serveur Linux, avec un reverse proxy HTTPS et un
seul processus LiteCloud. Node, Cargo, Redis et MySQL ne sont pas nécessaires
sur le serveur. Le premier essai doit utiliser un compte et des fichiers
jetables : la validation avec les applications Nextcloud réelles reste à faire.

## Préparer le paquet

La CI GitHub Actions fournit l'artefact `litecloud-linux`, contenant une archive
`litecloud-linux.tar.gz` : binaire, `dist/`, exemples Caddy/systemd et `docs/`.
Elle ne déploie rien automatiquement. Attendre que les contrôles soient verts.

Le binaire est compilé sur Ubuntu pour Linux x86_64 avec glibc. Vérifier la
compatibilité du système cible ; une distribution ancienne peut nécessiter une
compilation sur une distribution compatible. L'âge du processeur ne détermine
pas la version de glibc. Le paquet n'est pas destiné à ARM.

Pour compiler sur un autre PC Linux adapté, depuis le dépôt :

```sh
npm ci
npm run build
```

Le binaire est `target/release/litecloud-server` et le web `frontend/dist/`.
Éviter de compiler sur le serveur de 1 Go. Les étapes suivantes décrivent une
installation manuelle ; adapter les chemins et le domaine à son hébergement.

## Installer le service

Créer un utilisateur système dédié sans connexion interactive, puis préparer les
répertoires. Exemple Debian/Ubuntu, à exécuter avec les droits adaptés :

```sh
sudo useradd --system --user-group --home-dir /var/lib/litecloud --shell /usr/sbin/nologin litecloud
sudo install -d -o root -g root -m 755 /opt/litecloud
sudo install -d -o litecloud -g litecloud -m 700 /var/lib/litecloud
```

Extraire le paquet dans un répertoire de travail, puis copier le binaire et le
frontend dans `/opt/litecloud`. Ils doivent être lisibles par le service et
rester modifiables seulement par l'administrateur :

```sh
tar -xzf litecloud-linux.tar.gz
sudo install -o root -g root -m 755 litecloud-server /opt/litecloud/litecloud-server
sudo cp -R dist /opt/litecloud/dist
```

Le dossier privé ne doit jamais être servi par Caddy ou placé dans `dist/`.
LiteCloud refuse un dossier de données accessible au groupe ou aux autres sous
Unix. Les fichiers restent en clair sur le disque : utiliser les protections du
système et chiffrer les sauvegardes selon ses besoins.

Avant de démarrer le service, créer le premier compte :

```sh
sudo -u litecloud env LITECLOUD_DATA_DIR=/var/lib/litecloud /opt/litecloud/litecloud-server users add alice
```

Le mot de passe demande au moins 15 caractères ; aucun secret n'est fourni par
défaut. Le quota initial est de 10 Gio, modifiable avec `--quota-gib 20` lors de
la création. Ne pas transmettre le mot de passe dans les arguments du shell.

Dans `litecloud.service`, remplacer `cloud.example.com` par le domaine choisi.
Installer ensuite l'unité :

```sh
sudo install -o root -g root -m 644 litecloud.service /etc/systemd/system/litecloud.service
sudo systemctl daemon-reload
sudo systemctl enable --now litecloud
sudo systemctl status litecloud
```

Le service écoute sur `127.0.0.1:8080`. Les adresses d'écoute publiques sont
refusées. `LITECLOUD_PUBLIC_URL` doit être l'origine HTTPS exacte, sans chemin,
par exemple `https://cloud.exemple.fr`. Aucun fichier `.env` n'est chargé.
L'unité limite la mémoire à 256 Mio : c'est un garde-fou, pas une mesure de la
consommation réelle. Vérifier cette consommation avec les fichiers et clients du
serveur cible. Une limite atteinte peut entraîner un redémarrage du service.

## Configurer HTTPS

Installer Caddy selon sa documentation officielle, diriger le DNS vers le
serveur et autoriser les ports nécessaires à HTTPS et aux certificats. L'exemple
fourni est à intégrer à la configuration Caddy existante :

```caddyfile
cloud.exemple.fr {
    reverse_proxy 127.0.0.1:8080 {
        transport http {
            response_header_timeout 1h
        }
    }
}
```

Valider la configuration avant de recharger Caddy. Ne pas activer de cache des
réponses privées ni de mise en mémoire complète des uploads. Configurer
également les éventuels autres proxies pour permettre la durée et la taille des
transferts. LiteCloud limite par défaut chaque fichier à 1 Gio, le quota du
compte s'appliquant aussi. La lecture d'un transfert peut durer une heure, avec
au maximum 30 secondes d'inactivité entre deux fragments reçus.

Sources : [installation Caddy](https://caddyserver.com/docs/install) et
[reverse proxy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy).

## Premier accès et clients Nextcloud

Ouvrir l'adresse HTTPS, se connecter et essayer un dossier sans données utiles.
Dans l'application Nextcloud, saisir cette même adresse. Le Login Flow v2 ouvre
le navigateur et demande une autorisation explicite pour le compte affiché.
L'application reçoit ensuite son propre jeton révocable.

Pour un client WebDAV générique, créer un mot de passe d'application dans «
Sécurité », puis utiliser le nom du compte et ce secret avec
`https://cloud.exemple.fr/remote.php/dav/files/alice/`. Le mot de passe
principal est réservé au formulaire web.

Vérifier connexion, création, téléchargement, modification, déplacement et
suppression avec les versions de clients utilisées. Une synchronisation peut
propager des suppressions : ne pas pointer le premier essai vers une copie
unique de données personnelles. Cette version ne fournit pas tous les services
Nextcloud et ne migre pas encore une installation Nextcloud existante. Conserver
l'ancienne instance et ses sauvegardes jusqu'à validation.

## Administration et sauvegardes

Arrêter le service avant une commande d'administration ou une sauvegarde
cohérente. Utiliser le même répertoire de données et le même utilisateur. Par
exemple, pour modifier un mot de passe :

```sh
sudo systemctl stop litecloud
sudo -u litecloud env LITECLOUD_DATA_DIR=/var/lib/litecloud /opt/litecloud/litecloud-server users password alice
sudo systemctl start litecloud
```

Utiliser `backup create`, puis `backup verify` pour copier **tout le stockage à
l'arrêt**, y compris SQLite et ses éventuels fichiers WAL/SHM, les identités,
fichiers, archives et fragments. Ces commandes traitent les contenus en flux,
sans charger les fichiers en RAM. Le [guide des sauvegardes](backups.md) décrit
les permissions, destinations et commandes. Garder une copie indépendante du
serveur ; les sauvegardes sont en clair.

Un manifeste séparé permet de retrouver le lien entre comptes et répertoires :

```sh
sudo -u litecloud env LITECLOUD_DATA_DIR=/var/lib/litecloud /opt/litecloud/litecloud-server users export --output /var/lib/litecloud/accounts.json
```

Cette commande refuse d'écraser un fichier existant. Le manifeste contient
identifiants, noms et quotas ; aucun mot de passe ni jeton. Le conserver aussi
hors du serveur avec la sauvegarde. Ne pas utiliser une redirection de sortie
npm/PowerShell pour produire ce JSON : `--output` écrit directement en UTF-8.

`backup restore` vérifie la sauvegarde et restaure vers un nouveau répertoire,
sans écraser l'instance. Il révoque automatiquement les anciens accès dans la
copie restaurée, tout en conservant les comptes et mots de passe LiteCloud.
Après restauration par **copie manuelle**, révoquer les accès avant le
redémarrage, pour éviter de réactiver d'anciens jetons :

```sh
sudo -u litecloud env LITECLOUD_DATA_DIR=/var/lib/litecloud /opt/litecloud/litecloud-server users revoke-all
```

Si SQLite est perdu mais que les dossiers `users/<identifiant>/` et le manifeste
sont intacts, conserver une copie de l'état endommagé, recréer une base vide
puis utiliser `users import /chemin/accounts.json`. Les comptes importés restent
inactifs pendant la reconstruction. Vérifier que le dossier et les volumes de
données attendus sont présents, puis examiner `reindex alice --dry-run` et
appliquer `reindex alice`. La reconstruction conserve les identifiants déjà
indexés et retire les chemins absents ; une erreur annule toute la transaction.
Elle renouvelle les ETag, ce qui provoque une revérification des clients.

`users password alice` définit ensuite un nouveau mot de passe et active le
compte. Les jetons perdus doivent être recréés ; les clients peuvent devoir
resynchroniser les fichiers après perte de la base. Ne jamais supprimer une base
endommagée avant d'en avoir sauvegardé une copie avec les fichiers associés.

## Mise à jour

Sauvegarder l'instance à l'arrêt avant de remplacer le binaire et `dist/`. Les
migrations SQLite sont exécutées au démarrage. Pour revenir à une version
antérieure après migration, restaurer ensemble le binaire et la sauvegarde
compatible ; ne pas ouvrir une base plus récente avec un ancien binaire.
Consulter `journalctl -u litecloud` pour les erreurs et `systemctl status` pour
les ressources. Les journaux applicatifs ne contiennent pas les secrets.
