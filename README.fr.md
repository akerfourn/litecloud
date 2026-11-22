# LiteCloud

[English](README.md)

Un stockage personnel pour un petit serveur de 1 Go de RAM et une dizaine
d'utilisateurs. Rust, SQLite et des fichiers ordinaires sur disque ; frontend
statique en Preact/TypeScript. Aucun Redis, MySQL ou processus Node en
production.

**État : fonctionnel, encore en cours de validation sur des installations
réelles.** Les tests automatisés couvrent les opérations principales. La
consommation mémoire sur le matériel cible et la compatibilité avec les clients
Nextcloud réels restent à valider.

## Fonctions disponibles

- Comptes locaux créés par l'administrateur en ligne de commande, mots de passe
  Argon2id, connexion web et sessions révocables de 24 heures.
- [Double authentification TOTP et administration](docs/fr/administration.md) :
  configuration volontaire par QR code, codes de secours, rôle attribué en CLI,
  gestion des quotas réservée aux sessions administrateur validées avec 2FA.
- Dossiers, liste, upload, téléchargement avec reprise HTTP, renommage,
  déplacement et copie de fichiers ou dossiers.
- Envois web par fragments dès 32 Mio, avec reprises bornées et adaptation aux
  refus de taille du proxy ; voir le
  [parcours d'envoi](docs/fr/architecture.md#envois-depuis-le-navigateur).
- [Tailles récursives des dossiers](docs/fr/folder-sizes.md), calculées par
  petits lots en arrière-plan et conservées dans SQLite, pour le web et WebDAV.
- [Totaux de stockage par utilisateur](docs/fr/storage-usage.md), persistants et
  affichés sans parcours du disque, avec une barre distinguant la corbeille.
- Corbeille avec sélection multiple, restauration et suppression définitive
  confirmée, à l'unité ou par lot dans le web. Les versions remplacées sont
  également conservées dans la corbeille.
- [Partage public de fichiers par lien](docs/fr/public-shares.md), en lecture
  seule, avec mot de passe et dates facultatifs, badge sur les fichiers et page
  **Mes partages**. Création et gestion aussi exposées via l'API OCS Nextcloud.
- Interface adaptative, thèmes clair/sombre, vues liste/grille, recherche et
  filtres locaux et version du serveur visible.
- Page **Mon profil** chargée à la demande : informations du compte en lecture
  seule, second facteur, appareils connectés et changement de mot de passe.
- [Invitations et réinitialisations par lien](docs/fr/account-links.md),
  générées par l'admin avec 2FA, à transmettre manuellement sans service
  d'email.
- [Aperçus avec navigation et actions](docs/fr/previews.md), seuils automatiques
  configurables par les admins, lecteur PDF.js et coloration du code en worker.
- Lecture audio et vidéo à la demande avec Video.js et accès HTTP par portions,
  sans réencodage serveur.
- Déplacement par glisser-déposer sur un dossier ou le fil d'Ariane, avec
  poignée dédiée au survol ou au focus clavier en vue liste, confirmation et
  choix de destination dans une arborescence chargée à la demande. Sélecteur de
  tri adapté aux thèmes et utilisable au clavier.
- Jetons d'application indépendants et révocables, Login Flow v2 Nextcloud,
  découverte `/status.php`, capacités OCS et informations utilisateur.
- WebDAV et téléversements découpés v2, y compris la liste et la suppression de
  fragments pour reprendre un envoi.
- SQLite avec migrations, index reconstructible depuis les fichiers et
  export/import des identités LiteCloud.
- Sauvegarde complète hors ligne, vérification SHA-256 et restauration vers un
  stockage neuf avec révocation automatique des anciens accès.
- Import hors ligne des fichiers locaux Nextcloud vers un stockage neuf, avec
  simulation et conservation des empreintes bcrypt/Argon2id compatibles.
- Préparation automatique depuis le snap Nextcloud : mapping, quotas, empreintes
  et inventaire privé, avec rapport des comptes et dossiers non liés.
- Déplacement sans copie des contenus sur Linux, journal de reprise privé et
  retour contrôlé des fichiers actuels vers Nextcloud arrêté.
- Construction d'un paquet Debian avec frontend, service systemd et
  configuration persistante ; premier démarrage explicite et redémarrage
  conditionnel lors des mises à jour.

## Langue

Le sélecteur d’en-tête permet de basculer entre l’anglais et le français. Une
fois connecté, le choix est enregistré sur le compte et retrouvé sur les autres
navigateurs. **Défaut instance** reprend le réglage du serveur. Avant la
connexion, le choix reste propre au navigateur.

Les administrateurs peuvent définir ce réglage dans
[Administration](docs/fr/administration.md#modifier-la-langue-de-linstance). Une
nouvelle instance utilise l’anglais par défaut. Pour les messages de la CLI,
utiliser par exemple `litecloud-server --lang fr users list`.

## Premier démarrage local

Prérequis : Rust stable avec rustfmt/Clippy, Node 24.15+ (24.x), npm 11.x. Les
dépendances sont verrouillées. Les commandes npm utilisent l'installation Rust
du `PATH`, ou celle du profil utilisateur. Voir le
[guide Windows](docs/fr/development.md) si nécessaire.

Depuis la racine, **avant de démarrer le backend** :

```sh
npm ci
npm run user:add -- alice
```

Choisir un mot de passe de 8 caractères minimum, saisi sans affichage. Aucun
compte ni mot de passe par défaut n'est créé. Le quota initial est de 10 Gio ;
`npm run user:add -- bob --quota-gib 20` permet de le choisir.

Pour essayer le frontend compilé et le backend ensemble :

```sh
npm run build
npm run preview
```

Ouvrir <http://127.0.0.1:8080> et se connecter. Les données restent dans
`data/`, ignoré par Git. Aucun réglage d'environnement n'est nécessaire pour cet
essai.

Pour développer avec rechargement du frontend, dans deux terminaux :

```sh
npm run dev:server
```

```sh
npm run dev
```

Ouvrir <http://127.0.0.1:5173>. Relancer le backend après une modification Rust.
Vite relaie aussi les routes Nextcloud vers le backend. Arrêter `preview` avant
de lancer le backend de développement pour libérer le port 8080.

## Administration

Les commandes d'administration utilisent le même stockage et exigent que
l'instance soit arrêtée. Le verrou évite les écritures concurrentes non
coordonnées.

```sh
npm run user:password -- alice
npm run cargo -- run --locked -p litecloud-server -- users list
npm run cargo -- run --locked -p litecloud-server -- users disable alice
npm run cargo -- run --locked -p litecloud-server -- reindex alice --dry-run
npm run cargo -- run --locked -p litecloud-server -- reindex alice
```

Le remplacement d'un mot de passe révoque les sessions et les appareils du
compte. En production, utiliser directement le binaire, par exemple
`litecloud-server users add alice`. Node et Cargo ne sont pas nécessaires.

Pour les données complètes : voir les
[sauvegardes vérifiées](docs/fr/backups.md) et
l'[import Nextcloud](docs/fr/migration.md). Les commandes `backup verify`,
`backup restore` et `migration inspect/import` n'ouvrent pas l'instance courante
et ne créent pas son répertoire par défaut.

La réindexation analyse les fichiers sans charger leur contenu en mémoire.
`--dry-run` simule la reconstruction de l'index et affiche le nombre d'entrées
présentes et obsolètes. Sans cette option, une transaction unique conserve les
identifiants existants, ajoute les nouveaux chemins et retire les entrées
absentes du disque. Un chemin invalide ou illisible annule toute la
reconstruction. Les comptes inactifs peuvent aussi être réindexés.

Les ETag sont renouvelés pour provoquer une revérification par les clients, y
compris après une modification hors ligne de taille et de date identiques.
Vérifier le dossier et les volumes de données avant l'opération. Le binaire
accepte `reindex alice --dry-run --json` pour produire un rapport exploitable
par un script. La simulation concerne l'index ; l'ouverture de l'instance
conserve son initialisation et son nettoyage habituels des temporaires.

## Vérifications

```sh
npm run check
npm run build
```

Les scénarios d'intégration couvrent les parcours fichiers, l'isolation entre
comptes, CSRF, les chemins, les limites, les sessions, le Login Flow v2 et
WebDAV. La CI contrôle Linux et Windows et prépare un paquet Linux avec le
frontend. Une validation avec les versions réelles des applications Nextcloud
reste requise.

`npm run check:ui`, après le build web, vérifie les vues dans un Chrome déjà
installé avec un profil temporaire et des données fictives. Il produit des
captures dans `.cache/ui-check/`, sans utiliser de compte personnel. Voir le
[guide de développement](docs/fr/development.md) pour ce contrôle facultatif.

## Configuration

| Variable                     | Rôle                                                   |
| ---------------------------- | ------------------------------------------------------ |
| `LITECLOUD_DATA_DIR`         | Stockage privé, `data` par défaut                      |
| `LITECLOUD_LISTEN`           | HTTP sur loopback, `127.0.0.1:8080` par défaut         |
| `LITECLOUD_WEB_DIR`          | Frontend compilé ; non défini en développement Vite    |
| `LITECLOUD_PUBLIC_URL`       | Origine exacte du navigateur et des clients            |
| `LITECLOUD_MAX_UPLOAD_BYTES` | Limite par fichier, 1073741824 par défaut              |
| `RUST_LOG`                   | Filtre de journaux, `litecloud_server=info` par défaut |

Sans URL explicite, l'origine est `http://127.0.0.1:5173` en développement Vite,
ou l'adresse d'écoute si le backend sert le frontend. `preview` configure le
répertoire du frontend pour son processus uniquement.

Les chemins relatifs partent du répertoire courant. Aucun fichier `.env` n'est
chargé automatiquement. Les répertoires des fichiers privés et du frontend
doivent être séparés ; leurs imbrications sont refusées.

Avec le paquet Debian, systemd et `sudo litecloud-admin` utilisent
`/etc/litecloud/litecloud.env`. `npm run package:deb` construit le paquet dans
Docker sur le PC de développement. Le paquet écoute sur 8081 ; `preview`
conserve 8080 pour les essais locaux. Voir le
[guide Linux](docs/fr/deployment.md) pour l'installation, le domaine HTTPS et
les mises à jour.

## Client Nextcloud et hébergement

Le serveur HTTP écoute exclusivement en local. L'accès distant passe par un
reverse proxy HTTPS et exige `LITECLOUD_PUBLIC_URL=https://votre-domaine`.
L'application Nextcloud reçoit un jeton d'appareil après connexion et
autorisation dans le navigateur. Le mot de passe principal n'est pas accepté en
Basic Auth.

Voir le [déploiement Linux](docs/fr/deployment.md), le
[périmètre Nextcloud](docs/fr/nextcloud-compatibility.md) et les
[choix d'architecture et de sécurité](docs/fr/architecture.md).

## Limites de cette version

- Pas de CalDAV/CardDAV, fédération, chiffrement applicatif, prévisualisations
  serveur, Login Flow v1 ou intégration d'un annuaire externe.
- Les propriétés WebDAV personnalisées sont en lecture seule. Pas de verrous DAV
  ni de protocole de synchronisation différentiel `REPORT`.
- Réponses limitées à 2000 entrées par dossier/corbeille, profondeur de 32
  niveaux, et réponse XML de 4 Mio maximum. Les limites sont signalées, jamais
  tronquées.
- Les fichiers, archives et fragments temporaires comptent dans le quota. Un
  assemblage découpé requiert de la marge pour les fragments et le fichier
  final.
- L'index se reconstruit ; les comptes et leurs accès exigent une sauvegarde ou
  un export. Une perte des identifiants de fichiers peut entraîner une
  resynchronisation.
- La RAM doit encore être mesurée sur le serveur Linux cible et avec son volume
  de fichiers. Le bon fonctionnement du protocole ne vaut pas validation de
  chaque version d'application Nextcloud.

## Licence

LiteCloud est distribué sous [licence MIT](LICENSE). Les composants tiers
conservent leurs licences et leurs notices.
