# Déploiement Linux

LiteCloud s'exécute avec un compte système dédié, derrière un reverse proxy
HTTPS. Le serveur n'a besoin ni de Rust, ni de Node, ni de Redis/MySQL. Le
binaire embarque SQLite ; le frontend est compilé une fois sur le PC de
construction. La validation avec les applications Nextcloud réelles reste à
faire avant de leur confier les seules copies de fichiers personnels.

## Construire le paquet Debian

Sur le PC de développement, avec Node et un moteur Docker Linux démarré :

```sh
npm run package:deb
```

Le script utilise Docker directement, ou le Docker de la distribution WSL par
défaut sous Windows. Il télécharge les images officielles Node/Rust et les
dépendances verrouillées, compile le web, exécute les tests Rust sous Linux et
vérifie l'installation, la connexion HTTP et la conservation des données lors
d'une réinstallation, mise à jour et désinstallation avant d'exporter
`target/packages/litecloud_0.10.0-1_amd64.deb`. Le contexte Docker contient une
liste explicite de sources ; ni `data/`, ni `.env`, ni `.git`, ni les exports
personnels ne sont envoyés au constructeur.

La base de compilation est Debian 12 (image officielle `rust:bookworm`), avec
Rust stable et glibc. Le compilateur fourni par l'image est utilisé directement,
sans seconde toolchain ni numéro de version Rust fixé dans le Dockerfile. Le
paquet déclare les dépendances réellement nécessaires grâce à `dh_shlibdeps`. Le
parcours d'installation et le proxy nginx sont vérifiés dans Ubuntu 22.04 amd64,
avec glibc 2.35 et systemd 249. Le paquet demande glibc 2.34 au minimum ; ce
n'est pas un binaire universel. Pour ARM64, la commande accepte
`npm run package:deb -- linux/arm64` ; Docker doit pouvoir construire pour cette
architecture, qui nécessite sa propre validation.

Le paquet est privé, sans publication automatique. Aucune licence de
redistribution n'est déclarée dans le projet. La CI fournit aussi l'archive
manuelle `litecloud-linux.tar.gz`, distincte du `.deb`.

## Installer et paramétrer

Sur le serveur Debian/Ubuntu compatible, après transfert du paquet :

```sh
sudo apt install ./litecloud_0.10.0-1_amd64.deb
sudoedit /etc/litecloud/litecloud.env
```

L'installation crée le compte système `litecloud`, le dossier privé
`/var/lib/litecloud` en mode 700 et les fichiers suivants :

| Chemin                                  | Usage                                           |
| --------------------------------------- | ----------------------------------------------- |
| `/usr/bin/litecloud-server`             | Serveur et commandes hors ligne                 |
| `/usr/sbin/litecloud-admin`             | Administration avec la configuration du service |
| `/usr/sbin/litecloud-nextcloud-prepare` | Préparation automatique depuis le snap          |
| `/usr/share/litecloud/web/`             | Interface compilée, accessible en lecture seule |
| `/etc/litecloud/litecloud.env`          | Configuration root en mode 600                  |
| `/var/lib/litecloud/data/`              | Stockage natif créé à la première utilisation   |
| `/var/lib/litecloud-migrations/`        | Journaux de déplacement privés pour root        |

À la première installation, le service n'est ni activé, ni démarré
automatiquement. Aucun compte applicatif n'est créé. Le dossier `data/` n'est
pas créé par l'installateur, ce qui permet un import vers cette destination
encore inexistante.

Renseigner au minimum l'origine HTTPS exacte, sans chemin :

```sh
LITECLOUD_DATA_DIR=/var/lib/litecloud/data
LITECLOUD_LISTEN=127.0.0.1:8081
LITECLOUD_MAX_UPLOAD_BYTES=1073741824
LITECLOUD_PUBLIC_URL=https://cloud.exemple.fr
LITECLOUD_WEB_DIR=/usr/share/litecloud/web
```

Conserver des affectations littérales compatibles avec le shell et
`EnvironmentFile` : pas de commande, d'expansion de variable ou de `export`. Les
chemins doivent être absolus ; entourer de guillemets un chemin contenant des
espaces. Le binaire seul ne charge pas ce fichier : systemd et `litecloud-admin`
le chargent explicitement. La configuration reste conservée par dpkg lors des
mises à jour, selon les règles des
[conffiles Debian](https://www.debian.org/doc/debian-policy/ch-files.html#configuration-files).

Le port du paquet est 8081 pour laisser 8080 au snap Nextcloud. Vérifier
qu'aucun autre service ne l'utilise avec `sudo ss -ltnp '( sport = :8081 )'`.
Une configuration locale conservée lors d'une mise à jour doit être vérifiée
explicitement si elle utilisait 8080. Le développement Vite et `npm run preview`
continuent d'utiliser 8080.

Pour une nouvelle installation sans migration :

```sh
sudo litecloud-admin users add alice
```

Le mot de passe est saisi masqué, avec 8 caractères minimum. Le quota initial
est de 10 Gio ; ajouter `--quota-gib 20` pour le modifier. Pour reprendre
Nextcloud, suivre plutôt le [guide d'import](migration.md) **avant** cette
commande, car l'import exige une destination neuve.

Configurer HTTPS, puis démarrer volontairement :

```sh
sudo systemctl enable --now litecloud
sudo systemctl status litecloud
sudo journalctl -u litecloud -n 50
```

Le service écoute uniquement sur loopback. Il ne peut écrire que dans
`/var/lib/litecloud`, avec `UMask=0077`, sans privilèges ni accès aux dossiers
personnels. `MemoryMax=256M` est un garde-fou : mesurer la consommation sur le
serveur cible. Une limite atteinte peut provoquer un redémarrage.

Pour déplacer le stockage, utiliser de préférence un volume monté dans
`/var/lib/litecloud`, avec les mêmes permissions. Un lien symbolique du dossier
de données est refusé. Si `LITECLOUD_DATA_DIR` pointe ailleurs, adapter aussi
`ReadWritePaths` via `sudo systemctl edit litecloud`, puis
`sudo systemctl daemon-reload`. systemd ne substitue pas cette variable dans les
chemins de sa protection. Ne pas modifier récursivement les droits d'un ancien
stockage Nextcloud pour le rendre accessible au service.

## Configurer nginx et la coexistence avec le snap

Ne pas installer automatiquement un second serveur sur les ports 80/443 : le
snap Nextcloud peut déjà les utiliser. Prévoir un reverse proxy commun, ou
adapter le proxy existant et les ports internes. Un domaine distinct pour
LiteCloud pendant l'essai évite de rediriger accidentellement les anciens
clients. DNS, certificats et pare-feu restent des réglages d'hébergement.

Le fichier [nginx-litecloud.conf](../deploy/nginx-litecloud.conf), également
installé dans `/usr/share/litecloud/examples/`, fournit un virtual host complet
pour `litecloud.example.com`. Adapter le nom, les certificats et les adresses
d'écoute à nginx existant. Si le domaine possède déjà un bloc TLS, reprendre son
bloc `location /` plutôt que déclarer le même domaine deux fois. Le paquet
n'installe ni n'active nginx ou ses sites sur le serveur.

L'exemple utilise HTTP/1.1 vers `127.0.0.1:8081`, désactive le tamponnement
complet des requêtes et réponses, le cache et les tentatives implicites vers un
autre backend. Les gros fichiers passent en flux, y compris les uploads HTTP
chunked, sans seconde copie complète dans les temporaires de nginx. Les délais
autorisent les transferts lents, avec une limite d'inactivité.

Le journal d'accès contient seulement date, méthode, statut, taille et durée.
Les erreurs nginx peuvent contenir l'URI : réserver ces journaux à
l'administration (par exemple `root:adm`, mode 640), sans journalisation debug.
Après intégration et préparation du certificat :

```sh
sudo nginx -t
sudo systemctl reload nginx
```

La validation du paquet teste ce fichier sous Ubuntu 22.04 : connexion HTTPS,
cookie Secure, upload chunked transmis avant sa fin, téléchargement avec reprise
et refus d'une origine étrangère. Elle ne remplace pas la vérification des
certificats, du routage et du service systemd sur le serveur réel.

Sources :
[tamponnement des requêtes](https://nginx.org/en/docs/http/ngx_http_proxy_module.html#proxy_request_buffering)
et
[des réponses](https://nginx.org/en/docs/http/ngx_http_proxy_module.html#proxy_buffering).

Pour une installation utilisant déjà Caddy, l'autre exemple reste disponible :

```caddyfile
cloud.exemple.fr {
    reverse_proxy 127.0.0.1:8081 {
        transport http {
            response_header_timeout 1h
        }
    }
}
```

Valider avant de recharger le proxy. Ne pas mettre les réponses privées en
cache, ni tamponner entièrement les uploads. La limite initiale par fichier est
de 1 Gio ; le quota du compte s'applique aussi. Les lectures de transfert
peuvent durer une heure avec 30 secondes maximum d'inactivité.

Sources : [installation Caddy](https://caddyserver.com/docs/install) et
[reverse proxy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy).

## Administration et sauvegardes

L'[interface d'administration et le 2FA](administration.md) permettent de
modifier les quotas sans arrêt du service. Le rôle administrateur reste réservé
à la CLI et exige un second facteur validé pour accéder à cette interface.

Arrêter le service avant d'administrer le stockage ; un verrou refuse un
deuxième processus. Le wrapper exécute les commandes avec le compte système et
la même configuration que le service :

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users list
sudo litecloud-admin users password alice
sudo litecloud-admin users export --output /var/lib/litecloud/accounts.json
sudo systemctl start litecloud
```

Le manifeste d'identités ne contient ni mot de passe ni jeton. Le conserver hors
du serveur avec une sauvegarde complète. Les commandes `backup create`,
`backup verify` et `backup restore` sont également disponibles via le wrapper.
Les destinations sont explicites et ne sont jamais écrasées. Voir les
[sauvegardes vérifiées](backups.md), notamment les droits du dossier parent de
destination pour le compte `litecloud`.

Les fichiers et sauvegardes restent en clair sur disque : les protéger au niveau
du système. La restauration native révoque les anciens accès. Une perte de
SQLite nécessite les fichiers et le manifeste d'identités : `users import`,
`reindex alice --dry-run`, `reindex alice`, puis `users password alice`
permettent de reconstruire un compte inactif avec un nouveau mot de passe.
Sauvegarder l'état endommagé avant intervention.

## Clients et validation avant bascule

Ouvrir l'URL HTTPS et essayer d'abord des fichiers jetables. Dans l'application
Nextcloud, saisir cette adresse puis autoriser l'appareil dans le navigateur.
Les anciens jetons Nextcloud ne sont pas importés. Le client obtient un jeton
LiteCloud révocable ; le mot de passe principal ne fonctionne pas en Basic Auth.
Un client WebDAV générique utilise un mot de passe d'application et
`https://cloud.exemple.fr/remote.php/dav/files/alice/`.

Valider connexion, envoi, téléchargement, modification, déplacement, suppression
et reprise des transferts avec les versions réellement utilisées. Éviter de
relier immédiatement un dossier de synchronisation personnel rempli à une
nouvelle identité serveur : certaines applications peuvent propager des
suppressions ou recopier les fichiers. Le
[périmètre compatible](nextcloud-compatibility.md) reste plus réduit que
Nextcloud.

## Mise à jour et désinstallation

Les versions du paquet sont déclarées dans `debian/changelog` ; incrémenter la
version avant de distribuer une nouvelle construction. Même nom/version ne
constituent pas une politique de mise à jour.

La version `0.10.0-1` correspond à LiteCloud `0.10.0`, première révision Debian.
La version applicative est alignée dans les manifestes Cargo et npm et leurs
fichiers de verrouillage. Les révisions `-2`, `-3`, etc. servent aux corrections
du paquet sans nouvelle version applicative. La construction vérifie que le
binaire annonce la même version applicative que le paquet.

1. Préparer une sauvegarde vérifiée. Si elle exige un arrêt, remettre ensuite le
   service dans l'état souhaité avant l'installation du paquet.
2. Installer le nouveau `.deb` avec `apt install ./nouveau-paquet.deb`.
3. Vérifier les éventuelles différences de configuration proposées par dpkg.
4. Contrôler l'état du service, les journaux et les opérations courantes.

À partir de 0.4.0, le service reste actif pendant le remplacement du paquet,
puis `deb-systemd-invoke try-restart` effectue son arrêt propre et son
redémarrage après configuration. Un service volontairement arrêté reste arrêté,
même s'il est activé au démarrage. Un service actif mais désactivé au démarrage
est redémarré ; son activation ne change pas. Une première installation reste
sans démarrage automatique.

Les politiques locales `policy-rc.d` sont respectées. Sans gestionnaire systemd
actif, aucun démarrage n'est tenté. Un échec du script de configuration empêche
d'atteindre le redémarrage ; une erreur renvoyée par systemd fait échouer la
configuration du paquet avec un message explicite. Contrôler ensuite le statut
et les journaux pour vérifier le bon démarrage de l'application.

Depuis 0.6.0, le schéma SQLite a changé. Pour une instance encore en 0.5.x,
préserver la base avant migration en suivant la
[procédure de sauvegarde des métadonnées](administration.md#mettre-à-jour-une-instance-existante).
L'installation du paquet demande ensuite :

```sh
sudo apt install ./litecloud_0.10.0-1_amd64.deb
```

Ne pas arrêter manuellement un service que l'on souhaite retrouver actif après
la mise à jour. Ce comportement s'appuie sur
[dh_installsystemd](https://manpages.ubuntu.com/manpages/jammy/man1/dh_installsystemd.1.html)
avec `--no-start --no-stop-on-upgrade`, un redémarrage conditionnel explicite
dans `postinst` et un arrêt à la désinstallation dans `prerm`. Les contrôles du
paquet simulent les échanges avec systemd dans le conteneur Ubuntu ; ils
exécutent les vrais scripts dpkg et `deb-systemd-invoke`, y compris une
transition depuis une ancienne politique d'arrêt dans `preinst`. Les migrations
SQLite s'appliquent à l'ouverture. Un retour à un ancien binaire après migration
demande la sauvegarde de base correspondante.

En 0.7.0, le schéma passe à 4 et le service calcule progressivement les
[tailles des dossiers](folder-sizes.md) en arrière-plan. Préserver la base et sa
clé MFA avant cette mise à jour, y compris en venant de 0.6.x. Les anciens
binaires 0.6.x ne prennent pas en charge le schéma 4.

En 0.8.0, les [réglages d'aperçu](previews.md) ajoutent le schéma 5 et les
[totaux de stockage persistants](storage-usage.md) le schéma 6. Les tailles de
dossiers déjà mesurées sont conservées. Préserver la base et sa clé MFA avant
installation ; un binaire 0.7.x ne peut pas ouvrir le schéma 6.

En 0.9.0, les [invitations et récupérations par lien](account-links.md) ajoutent
le schéma 7. Préserver la base et la clé MFA avant installation ; un binaire
0.8.x ne peut pas ouvrir ce schéma. Aucun service d'email n'est requis. Les
liens utilisent l'origine configurée dans `LITECLOUD_PUBLIC_URL`.

En 0.10.0, les [partages publics](public-shares.md) ajoutent le schéma 8. Un
binaire 0.9.x ne peut pas ouvrir cette base. Conserver SQLite et `.mfa-key`
ensemble avant la mise à jour ; cette clé chiffre aussi les secrets des liens.
Les routes publiques restent servies par le même reverse proxy.

`apt remove litecloud` conserve la configuration ; `apt purge litecloud` retire
les conffiles. Aucun script ne supprime le stockage ou le compte système, ni ne
change récursivement les propriétaires de fichiers existants. Sauvegarder
également la configuration avant une purge.

## Installation manuelle alternative

Pour un système sans dpkg, l'archive CI contient le binaire, `dist/`,
`Caddyfile`, `litecloud.service` et les guides. L'exemple de service manuel
utilise `/opt/litecloud` et `/var/lib/litecloud` comme stockage direct ; adapter
ses variables dans l'unité et créer un compte système privé. Ne pas mélanger ce
service manuel avec celui du paquet. Vérifier aussi la glibc de cette archive,
construite sur le runner CI et non dans l'image Debian du `.deb`.
