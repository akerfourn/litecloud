# Environnement de développement

## État constaté sur ce PC

Lors de l'initialisation du projet :

- Git est installé.
- Volta 2.0.2 fournit Node 24.15.0 et npm 11.12.1.
- Visual Studio 2022 Build Tools contient les outils C++ x64/x86.
- Le Windows SDK 10.0.26100.0 est présent.
- Rust n'était pas installé dans le profil utilisateur.

Il n'est donc pas nécessaire de réinstaller Node ou les Build Tools. `winget`
n'était pas disponible ; les instructions ci-dessous n'en dépendent pas.

## Rust sous Windows : installation habituelle

1. Télécharger l'installateur **rustup-init.exe x64** depuis la
   [page officielle Rust](https://rust-lang.org/tools/install/).
2. Lancer l'installateur et conserver la toolchain MSVC proposée par défaut.
3. Fermer puis rouvrir le terminal pour récupérer le nouveau PATH.
4. À la racine du dépôt, exécuter :

   ```powershell
   rustup show
   rustc --version
   cargo --version
   ```

`rust-toolchain.toml` sélectionne Rust 1.99.1 et les composants rustfmt/Clippy.
Rustup télécharge cette version si elle manque. Il n'est pas nécessaire
d'installer une toolchain nightly, WSL ou Visual Studio complet.

Sur un autre PC Windows, installer d'abord les prérequis C++ si nécessaire :
[instructions Microsoft](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup).
Sélectionner « Développement Desktop en C++ » avec MSVC x64/x86 et un Windows
SDK. L'absence de `cl.exe` dans un terminal PowerShell ordinaire ne signifie pas
que les Build Tools sont absents ; Rust sait détecter leur installation.

## Rust isolé déjà disponible sur ce PC

La validation initiale a installé Rust dans `.tools/cargo` et `.tools/rustup`,
sans modifier le PATH persistant ni le profil utilisateur. Ce répertoire est
ignoré par Git et n'existe pas dans un nouveau clone.

Pour l'utiliser immédiatement dans un terminal PowerShell, depuis la racine :

```powershell
$env:CARGO_HOME = "$PWD\.tools\cargo"
$env:RUSTUP_HOME = "$PWD\.tools\rustup"
$env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
cargo --version
```

Ces variables configurent **ce terminal uniquement**. Répéter cette activation
dans chaque terminal qui lance des commandes Cargo ou `npm run check` /
`npm run build`. Aucun script PowerShell ni changement de politique d'exécution
n'est nécessaire.

L'installation habituelle via rustup reste préférable pour travailler sur
plusieurs projets. Une fois installée, ouvrir un nouveau terminal sans activer
le Rust local. Le dossier `.tools` peut alors être supprimé manuellement.

## Node et npm

Vérifier les versions :

```powershell
node --version
npm --version
```

Le projet utilise Node 24 LTS et npm 11. Volta est déjà installé sur ce PC ; le
champ `volta` de `package.json` fixe les versions utilisées dans ce projet. Sur
un autre PC, utiliser soit [Volta](https://docs.volta.sh/guide/getting-started),
soit l'[installateur Node 24](https://nodejs.org/en/download) avec npm 11. Il
n'est pas nécessaire d'installer Vite, TypeScript ou Preact globalement.

Le frontend reste en TypeScript 6.0 : cette version est compatible avec la plage
supportée par `typescript-eslint` retenue pour ce socle.

Le champ `overrides` impose temporairement `minimatch` 11.0.1 aux outils de lint
pour corriger
[GHSA-g3hv-75wg-m249](https://github.com/advisories/GHSA-g3hv-75wg-m249). Leurs
dépendances demandaient encore la branche 10 lors de l'initialisation. Les
contrôles ESLint/TypeScript sont vérifiés avec cette résolution ; retirer cet
override quand les dépendances amont intègrent le correctif. Cette bibliothèque
n'est pas utilisée dans l'application livrée au navigateur.

Installer les dépendances verrouillées depuis la racine :

```powershell
npm ci
```

Cette commande et le premier build Rust téléchargent des dépendances. Les tests,
une fois les dépendances installées, n'utilisent pas de service externe.

## Lancer et vérifier

Terminal 1, backend :

```powershell
npm run dev:server
```

Terminal 2, frontend :

```powershell
npm run dev
```

Ouvrir <http://127.0.0.1:5173>. Si le backend n'est pas disponible, l'interface
affiche une erreur de connexion ; elle n'affiche pas de données de
démonstration. Relancer le backend après une modification Rust et recharger la
page pour revérifier la connexion.

La cible du proxy Vite se trouve dans `frontend/vite.config.ts`. La modifier si
le backend écoute sur un autre port que 8080.

Contrôler l'ensemble avant de proposer un commit :

```powershell
npm run check
npm run build
```

Contrôles séparés :

```powershell
npm run format:check
npm run lint
npm run typecheck
npm test
npm run check:server
```

Pour appliquer le formatage :

```powershell
npm run format
```

Pour vérifier l'API manuellement :

```powershell
Invoke-RestMethod http://127.0.0.1:8080/healthz
Invoke-RestMethod http://127.0.0.1:8080/api/v1/server
```

## Linux et macOS

Installer Node 24/npm 11 et Rust avec rustup, puis suivre les mêmes commandes
`npm ci`, `npm run dev:server` et `npm run dev`. Rust nécessite un linker C :
les outils de compilation de la distribution sous Linux, ou les outils en ligne
de commande Xcode sous macOS. Aucun service de base de données n'est nécessaire.

Compiler le binaire destiné au serveur sur Linux, ou préparer une toolchain de
cross-compilation séparément. Un exécutable Windows ne fonctionne pas sous
Linux. La compilation release n'a pas vocation à être effectuée sur le serveur
de 1 Go.

## Éditeur et CI

Avec VS Code, les extensions utiles sont rust-analyzer, ESLint et Prettier.
Elles sont facultatives ; les commandes du dépôt restent la référence.

La CI GitHub Actions vérifie Rust sous Linux et Windows. Elle vérifie aussi le
formatage, ESLint, les types, les tests et le build du frontend sous Linux. Elle
ne publie ni ne déploie rien.

## Dépannage

- **`cargo` introuvable :** rouvrir le terminal après rustup, ou activer le Rust
  local décrit plus haut.
- **Erreur `link.exe` / `kernel32.lib` :** vérifier les composants MSVC et
  Windows SDK dans Visual Studio Installer.
- **PowerShell refuse `npm.ps1` :** utiliser `npm.cmd` à la place de `npm`, sans
  modifier globalement la politique d'exécution.
- **Port occupé :** arrêter l'ancien processus ou choisir un autre port. Vite
  utilise `strictPort` pour éviter de changer d'adresse silencieusement.
- **`LITECLOUD_WEB_DIR` invalide :** exécuter `npm run build:web` puis vérifier
  le chemin. Pour revenir au mode API seule :
  `Remove-Item Env:LITECLOUD_WEB_DIR -ErrorAction SilentlyContinue`.
