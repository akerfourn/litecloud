# Environnement de développement

[English](../development.md)

Installez Rust stable avec rustfmt et Clippy, Node 24.15 ou plus récent dans la
branche 24.x et npm 11.x. `rust-toolchain.toml` sélectionne la chaîne d’outils
Rust. `package.json` indique les versions pour Volta. Depuis la racine, lancez
`npm ci` pour installer les dépendances verrouillées.

`package.json` force une version corrigée de `minimatch` pour les outils de
vérification du code. Il impose aussi au plugin de prérendu une version de
`node-html-parser` compatible avec une version corrigée de `css-what`. Revoyez
ces réglages lorsque les dépendances amont incluront les correctifs.
[Avis sur minimatch](https://github.com/advisories/GHSA-3924-r96c-gp9w) ·
[Avis sur css-what](https://github.com/advisories/GHSA-4x64-245j-54h4).

## Windows

Dans Visual Studio Build Tools, sélectionnez le développement de bureau en C++,
avec MSVC x64/x86 et un SDK Windows. Installez ensuite Rust avec
[l’installateur rustup x64](https://rust-lang.org/tools/install/) et gardez la
chaîne MSVC proposée. Ouvrez un nouveau terminal et vérifiez les outils.

```powershell
rustup show
rustc --version
cargo --version
node --version
npm --version
```

Rust peut trouver les Build Tools même si `cl.exe` est absent du `PATH` de
PowerShell. Si `link.exe` ou `kernel32.lib` manque à la compilation, vérifiez
les composants MSVC et le SDK dans Visual Studio Installer. Si PowerShell bloque
`npm.ps1`, utilisez `npm.cmd`.

## Linux et macOS

Installez Rust avec rustup et les outils de compilation C de votre distribution
sous Linux, ou les outils en ligne de commande de Xcode sous macOS. Les
commandes npm sont les mêmes. Pour les binaires Linux, compilez sous Linux ou
configurez une chaîne de compilation croisée. Construisez le paquet Debian sur
une machine de développement équipée de Docker.
[Déploiement Linux](deployment.md).

## Chaîne d’outils Rust

Les commandes npm cherchent Cargo dans le `PATH`, puis dans `$CARGO_HOME/bin` si
la variable est définie, ou dans le dossier utilisateur standard `.cargo/bin`.
Le script ajoute ce chemin au processus enfant si nécessaire et utilise votre
configuration Rust.

`rust-version` indique la version minimale du compilateur. La version stable
peut évoluer indépendamment des dépendances de `Cargo.lock`. Lancez
`rustup update stable` pour mettre à jour le compilateur.

```sh
npm run cargo -- --version
npm run cargo -- test --workspace --locked
```

## Lancer et vérifier

Le `README.fr.md` décrit le démarrage avec les deux serveurs de développement et
l’essai d’une version compilée. La cible du proxy Vite se règle dans
`frontend/vite.config.ts`. Si le port est occupé, Vite signale l’erreur sans
changer d’adresse. Si `LITECLOUD_WEB_DIR` ne pointe pas vers un dossier valide,
lancez `npm run build:web` et vérifiez le chemin. Pour servir l’API seule,
retirez la variable.

```sh
npm run check
npm run build
```

Vous pouvez lancer séparément `npm run format:check`, `npm run lint`,
`npm run typecheck`, `npm test` et `npm run check:server`. Appliquez le
formatage avec `npm run format`. Pour vérifier le serveur lancé, ouvrez
<http://127.0.0.1:8080/healthz> ou <http://127.0.0.1:8080/api/v1/server>. Une
fois les dépendances installées, les tests utilisent des données locales et
fictives.

Sous Windows, retirez le réglage du dossier web pour la session PowerShell en
cours avec `Remove-Item Env:LITECLOUD_WEB_DIR -ErrorAction SilentlyContinue`.
Sous Linux ou macOS, utilisez `unset LITECLOUD_WEB_DIR`. Redémarrez le serveur
local après avoir changé ce réglage ou modifié le code Rust, puis rechargez la
page.

## Vérification facultative dans le navigateur

```sh
npm run build:web
npm run check:ui
```

Le test démarre Chrome ou Chromium sans fenêtre, avec un profil temporaire. Il
utilise un serveur local et des données fictives. Vous pouvez spécifier le
chemin du navigateur avec `LITECLOUD_CHROME`. Les captures restent dans
`.cache/ui-check/`. Le test retire son profil temporaire à la fin.

Utilisez `npm run check:ui -- --dev` pour servir le code source avec Vite. Les
deux modes couvrent l’interface sur ordinateur et mobile, les aperçus, le
profil, l’administration, les invitations, la corbeille et les partages publics.
Les liens et le presse-papiers utilisent des valeurs fictives. Les tests HTTP
exécutent le vrai serveur. Pour vérifier les clients, suivez les
[essais Nextcloud](nextcloud-compatibility.md#essai-densemble-attendu).

## Intégration continue

GitHub Actions vérifie le serveur sous Linux et Windows. Pour l’interface, il
contrôle le formatage, le lint, les types, les tests et la compilation sous
Linux. Il produit des fichiers téléchargeables pour Linux.
[Installer sur un serveur](deployment.md).
