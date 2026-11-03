# LiteCloud

Un stockage de fichiers personnel pour un petit serveur et une dizaine
d'utilisateurs, avec une compatibilité ciblée avec les clients Nextcloud.

**État : socle de développement.** L'interface communique avec le backend.
L'authentification, le stockage et WebDAV ne sont pas encore implémentés. Cette
version ne peut pas remplacer une instance Nextcloud.

## Choix de départ

- **Backend : Rust + Axum/Tokio**, un seul processus, une boucle asynchrone et
  quatre threads de travail bloquant au maximum.
- **Frontend : TypeScript + Vite + Preact**, CSS natif, sans bibliothèque de
  composants pour l'instant. Pas de rendu côté serveur.
- **Stockage prévu : fichiers sur disque et SQLite pour les métadonnées.**
  Aucune dépendance à MySQL, Redis ou Docker. SQLite sera ajouté avec le
  stockage.
- **Production : binaire Rust et frontend statique.** Node sert uniquement au
  développement et à la compilation du frontend.

Rust facilite le contrôle des allocations, mais ne garantit pas une faible
consommation mémoire à lui seul. Les transferts en streaming, la concurrence
bornée et les mesures sur le serveur cible guideront la suite.

## Démarrage

Prérequis : Rust **1.99.1** avec rustfmt et Clippy, Node **24.15+ (24.x)** et
npm **11.x**. Les versions Rust et Volta sont déclarées dans le dépôt ; les
dépendances sont verrouillées par `Cargo.lock` et `package-lock.json`.

Sur Windows, suivre d'abord le [guide d'installation](docs/development.md).

À la racine du dépôt :

```sh
npm ci
```

Les commandes npm utilisent automatiquement le Rust local de `.tools` s'il est
présent, sinon celui du `PATH`. Aucune variable d'environnement à préparer.

Dans un premier terminal :

```sh
npm run dev:server
```

Dans un second terminal :

```sh
npm run dev
```

Ouvrir <http://127.0.0.1:5173>. Le serveur écoute sur <http://127.0.0.1:8080>.
Vite relaie `/api` et `/healthz` vers le backend ; aucun CORS n'est nécessaire.
Après une modification Rust, relancer le backend.

```sh
npm run check
npm run build
```

`check` vérifie le formatage, ESLint, TypeScript, les tests des scripts et du
frontend, Clippy et les tests Rust. `build` produit le frontend et le binaire
optimisé.

## Structure

```text
server/               backend Rust, configuration et routes HTTP
server/tests/         tests HTTP sans serveur réseau
frontend/             application Preact/TypeScript et configuration Vite
docs/                 installation, architecture et compatibilité visée
scripts/              lancement de Cargo avec l'environnement Rust adapté
.github/workflows/    contrôles de qualité
```

## API disponible

| Requête              | Réponse                                  |
| -------------------- | ---------------------------------------- |
| `GET /healthz`       | `{"status":"ok"}`                        |
| `GET /api/v1/server` | `{"name":"LiteCloud","version":"0.1.0"}` |

`/healthz` indique seulement que le processus répond. Il ne vérifie pas encore
de stockage. Les routes Nextcloud et WebDAV renvoient actuellement `404`.

## Exécution sans Vite

Après `npm run build`, dans PowerShell :

```powershell
$env:LITECLOUD_WEB_DIR = 'frontend/dist'
.\target\release\litecloud-server.exe
```

Sous Linux, avec un binaire **compilé pour Linux** :

```sh
LITECLOUD_WEB_DIR=frontend/dist ./target/release/litecloud-server
```

Le backend sert alors l'interface sur <http://127.0.0.1:8080>. Node n'est pas
requis sur le serveur. Les chemins inconnus restent des `404` ; aucun routeur
SPA n'est encore configuré.

## Configuration

| Variable            | Valeur par défaut       | Rôle                           |
| ------------------- | ----------------------- | ------------------------------ |
| `LITECLOUD_LISTEN`  | `127.0.0.1:8080`        | Adresse IP et port HTTP        |
| `LITECLOUD_WEB_DIR` | non définie             | Répertoire du frontend compilé |
| `RUST_LOG`          | `litecloud_server=info` | Filtre des journaux `tracing`  |

Les chemins relatifs partent du répertoire courant. Si `LITECLOUD_WEB_DIR` est
défini, `index.html` doit exister, sinon le démarrage échoue avec une erreur
explicite. Le serveur ne charge pas automatiquement de fichier `.env`.

L'écoute reste locale par défaut. L'accès distant, HTTPS et l'authentification
seront traités avant une utilisation avec de vrais fichiers.

## Suite du projet

1. Comptes locaux, authentification et isolation du stockage par utilisateur.
2. Fichiers sur disque, SQLite, transferts en streaming et limites de
   concurrence.
3. WebDAV de base, puis découverte et authentification des clients Nextcloud.
4. Validation avec les clients réels et mesures RAM sur le petit serveur.

Voir les [choix d'architecture](docs/architecture.md) et le
[périmètre de compatibilité](docs/nextcloud-compatibility.md).
