# LiteCloud

[English](README.md)

LiteCloud est un serveur de fichiers à héberger soi-même. Il est conçu pour une
dizaine de comptes sur un serveur Linux disposant de peu de mémoire. Un seul
processus Rust sert l’interface web Preact/TypeScript. Les métadonnées sont dans
SQLite et les fichiers restent sur disque, dans leur format d’origine.

**État du projet** — LiteCloud fonctionne et reste en cours de validation sur
des installations réelles. Les tests automatisés couvrent les principales
opérations. Il reste à mesurer la consommation sur des machines disposant de peu
de mémoire et à essayer les applications Nextcloud de bureau et mobiles.

## Fonctions

- Parcourez, recherchez, envoyez, téléchargez, déplacez ou copiez des fichiers
  et dossiers depuis le navigateur. Les gros envois utilisent des
  [fragments avec reprise](docs/fr/architecture.md#envois-depuis-le-navigateur)
  tant que la page reste ouverte.
- Restaurez ou supprimez définitivement des éléments de la corbeille, y compris
  les anciennes versions des fichiers remplacés. Consultez le calcul des
  [tailles de dossiers](docs/fr/folder-sizes.md) et de
  [l’espace utilisé](docs/fr/storage-usage.md).
- Ouvrez des images, textes, fichiers de code et PDF, ou lancez la lecture d’un
  fichier audio ou vidéo. [Formats et limites des aperçus](docs/fr/previews.md).
- Créez des [liens publics en lecture seule](docs/fr/public-shares.md) avec un
  mot de passe ou une période de validité facultatifs. Gérez-les sur le web ou
  via les opérations prises en charge de l’API de partage OCS.
- Gérez les comptes locaux, les quotas, les mots de passe d’application, la
  [double authentification](docs/fr/administration.md) et les
  [liens d’invitation et de récupération](docs/fr/account-links.md).
- Utilisez WebDAV et le parcours de connexion Nextcloud Login Flow v2. Consultez
  les opérations disponibles et les essais à faire avec vos applications.
  [Compatibilité Nextcloud](docs/fr/nextcloud-compatibility.md).
- Créez et vérifiez des [sauvegardes à l’arrêt](docs/fr/backups.md),
  reconstruisez l’index sur disque ou
  [migrez vos fichiers Nextcloud](docs/fr/migration.md). Sous Linux, vous pouvez
  aussi
  [déplacer les fichiers sur le même volume](docs/fr/migration-without-copy.md).

## Langue

Le sélecteur dans l’en-tête permet de choisir l’anglais ou le français. Une fois
connecté, votre choix est enregistré sur votre compte et vous suit d’un
navigateur à l’autre. Choisissez **Défaut instance** pour reprendre le réglage
du serveur. Avant la connexion, le choix reste propre au navigateur.

Une nouvelle instance utilise l’anglais. Les administrateurs peuvent modifier ce
réglage dans
[Administration](docs/fr/administration.md#modifier-la-langue-de-linstance).
Pour les commandes, ajoutez par exemple `--lang fr` dans
`litecloud-server --lang fr users list`.

## Premier démarrage local

Installez Rust stable avec rustfmt et Clippy, Node 24.15 ou plus récent dans la
branche 24.x, et npm 11.x. Sous Windows, le
[guide de développement](docs/fr/development.md) décrit l’installation des
outils MSVC.

Depuis la racine du dépôt, créez un compte avant de démarrer le serveur.

```sh
npm ci
npm run user:add -- alice
npm run build
npm run preview
```

Choisissez un mot de passe d’au moins huit caractères. Le quota initial est de
10 Gio. Pour le fixer à la création, utilisez
`npm run user:add -- alice --quota-gib 20`. LiteCloud crée des comptes sur
demande.

Ouvrez <http://127.0.0.1:8080> et connectez-vous. L’instance locale utilise
`data/`, un dossier ignoré par Git. Arrêtez-la avec Ctrl+C avant de lancer une
commande d’administration à l’arrêt.

Pour développer, lancez `npm run dev:server` et `npm run dev` dans deux
terminaux, puis ouvrez <http://127.0.0.1:5173>. Vite transmet les requêtes d’API
et Nextcloud au serveur sur le port 8080. Redémarrez le serveur après une
modification du code Rust.

## Déployer et administrer

Suivez le [guide de déploiement Linux](docs/fr/deployment.md) pour construire et
installer le paquet Debian, configurer HTTPS et démarrer le service systemd. Le
serveur HTTP écoute sur l’interface de boucle locale. Pour un accès distant,
placez un proxy inverse HTTPS devant LiteCloud et renseignez son origine exacte
dans `LITECLOUD_PUBLIC_URL`.

Les [commandes d’administration à l’arrêt](docs/fr/administration.md) prennent
le verrou de l’instance. Sur une installation Debian, `sudo litecloud-admin` lit
la configuration du service et utilise son compte système. Pour l’export des
identités ou la reconstruction de l’index, consultez le
[guide d’architecture](docs/fr/architecture.md#sauvegarde-et-reconstruction).
Pour restaurer toute l’instance, utilisez le
[guide de sauvegarde](docs/fr/backups.md).

| Variable                     | Rôle                                                   |
| ---------------------------- | ------------------------------------------------------ |
| `LITECLOUD_DATA_DIR`         | Dossier de données privé, `data` par défaut            |
| `LITECLOUD_LISTEN`           | Adresse HTTP, `127.0.0.1:8080` par défaut              |
| `LITECLOUD_WEB_DIR`          | Dossier contenant l’interface web compilée             |
| `LITECLOUD_PUBLIC_URL`       | Origine exacte utilisée par les navigateurs et clients |
| `LITECLOUD_MAX_UPLOAD_BYTES` | Taille maximale par fichier, `1073741824` par défaut   |
| `RUST_LOG`                   | Filtre de journaux, `litecloud_server=info` par défaut |

Les chemins relatifs partent du dossier courant. Renseignez les variables
explicitement. Les dossiers web et de données doivent être distincts et ne
peuvent pas être imbriqués. Sans URL publique explicite, LiteCloud utilise
`http://127.0.0.1:5173` en développement Vite ou l’adresse d’écoute s’il sert
lui-même l’interface. Le paquet Debian utilise le port 8081 et lit
`/etc/litecloud/litecloud.env`.

## Architecture et limites

Le guide d’[architecture et de sécurité](docs/fr/architecture.md) décrit le
modèle de stockage et les limites de ressources. Le web et WebDAV exécutent les
mêmes opérations sur les fichiers et isolent les comptes de la même manière.

LiteCloud se concentre sur le stockage personnel. CalDAV, CardDAV, la
fédération, les fournisseurs d’identité externes, les miniatures générées par le
serveur et le chiffrement des fichiers par l’application sont hors périmètre.
WebDAV limite les listes à 2 000 entrées et les réponses XML à 4 Mio. Un chemin
peut comporter au plus 32 niveaux. La corbeille et les envois en cours comptent
dans le quota. Un envoi découpé demande de la place pour les fragments et le
fichier assemblé.

## Développement

Lancez `npm run check` et `npm run build`. Le
[guide de développement](docs/fr/development.md) décrit les prérequis par
système, les contrôles à lancer séparément et le test facultatif dans Chrome.
GitHub Actions teste Rust sous Linux et Windows, vérifie l’interface sous Linux
et construit les distributions Linux.

## Licence

LiteCloud est distribué sous [licence MIT](LICENSE). Les composants tiers
conservent leurs licences et notices.
