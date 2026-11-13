# Environnement de développement

## État constaté sur ce PC

Sur ce PC :

- Git est installé.
- Volta 2.0.2 fournit Node 24.15.0 et npm 11.12.1.
- Visual Studio 2022 Build Tools contient les outils C++ x64/x86.
- Le Windows SDK 10.0.26100.0 est présent.
- Rust est installé avec rustup dans le profil utilisateur, hors du dépôt.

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

`rust-toolchain.toml` sélectionne le canal `stable` et les composants
rustfmt/Clippy. Rustup utilise la version stable installée et télécharge les
composants manquants. Il n'est pas nécessaire d'installer une toolchain nightly,
WSL ou Visual Studio complet.

Pour actualiser le compilateur partagé :

```powershell
rustup update stable
```

Le champ `rust-version` de Cargo indique une version minimale, sans imposer
cette version exacte. Les dépendances restent verrouillées par `Cargo.lock` ; le
compilateur peut évoluer après une mise à jour de `stable`.

Sur un autre PC Windows, installer d'abord les prérequis C++ si nécessaire :
[instructions Microsoft](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup).
Sélectionner « Développement Desktop en C++ » avec MSVC x64/x86 et un Windows
SDK. L'absence de `cl.exe` dans un terminal PowerShell ordinaire ne signifie pas
que les Build Tools sont absents ; Rust sait détecter leur installation.

## Installation Rust partagée

Les commandes npm utilisent l'installation Rust disponible dans le `PATH`. Si
Cargo n'y apparaît pas encore, elles cherchent aussi son emplacement utilisateur
habituel : `%USERPROFILE%\.cargo\bin` sous Windows, `~/.cargo/bin` sous
Linux/macOS, ou `$CARGO_HOME/bin` si cette variable est définie. L'ancienne
installation dans `.tools` n'est plus sélectionnée.

Le script `scripts/cargo.mjs` conserve `CARGO_HOME`, `RUSTUP_HOME` et la
configuration Rust de l'utilisateur. Il ne modifie ni le PATH persistant, ni le
profil utilisateur, ni la politique PowerShell. Si nécessaire, il ajoute le
dossier `bin` utilisateur au PATH de son seul processus enfant, pour les
sous-commandes et outils Rust. `npm run dev:server`, `build`, `check`, `preview`
et `format` utilisent tous ce script.

Pour une autre commande Cargo :

```powershell
npm run cargo -- --version
npm run cargo -- test --workspace --locked
```

Le lancement direct de `cargo` utilise toujours l'environnement du terminal ;
rouvrir celui-ci après une installation de Rust pour récupérer le nouveau PATH.
Les scripts ne téléchargent pas d'installateur. Rustup peut télécharger la
toolchain déclarée dans `rust-toolchain.toml` si elle manque, comme lors d'un
lancement direct. Elle est conservée dans l'installation partagée, sans changer
la toolchain par défaut utilisée par les autres projets. Une commande Cargo qui
échoue conserve son code de sortie.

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

Avant le premier démarrage, créer un compte local :

```powershell
npm run user:add -- alice
```

Le mot de passe demande au moins 8 caractères et n'est pas affiché. Les
commandes d'administration exigent que le backend soit arrêté.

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

Pour essayer le frontend compilé avec un seul serveur, arrêter les processus de
développement puis lancer :

```powershell
npm run build
npm run preview
```

Ouvrir <http://127.0.0.1:8080>. Le script configure le frontend pour son seul
processus ; aucune variable n'est à définir dans le terminal. Les deux modes
utilisent `data/` par défaut. Pour changer un mot de passe, backend arrêté :
`npm run user:password -- alice`.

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

## Vérification visuelle facultative

Après `npm run build:web`, exécuter :

```powershell
npm run check:ui
```

Ce contrôle utilise un Chrome/Chromium déjà installé, lancé sans fenêtre avec un
profil temporaire dans `.cache/`. Il ne télécharge pas de navigateur et
n'utilise aucun profil, compte ni fichier personnel. Pour un chemin différent,
définir `LITECLOUD_CHROME` vers l'exécutable du navigateur. Le contrôle
nécessite Node 24 comme le reste du projet.

Un serveur local éphémère fournit uniquement des données fictives et le frontend
compilé, avec la CSP de production. Le scénario vérifie liste/grille, menus,
aperçu texte sans exécution de HTML, création de dossier, thème et absence de
débordement horizontal sur mobile. Il conserve les captures dans
`.cache/ui-check/` et supprime son profil de navigateur après fermeture.

Pour vérifier les modifications sans build du frontend, utiliser :

```sh
npm run check:ui -- --dev
```

Ce mode sert les sources avec Vite dans le même environnement de données
fictives, sans connexion au backend personnel. Les styles de développement
utilisent un nonce CSP de test. Il vérifie aussi la liste admin compacte, la
modale de quota, le retour du focus et le chargement séquentiel des mesures, y
compris après une erreur. Aucun paquet de production n'est construit.

Le scénario vérifie aussi l'animation d'actualisation pour une réponse immédiate
ou retenue, l'absence de requêtes répétées pendant ce chargement et le respect
de la préférence de mouvements réduits. La page **Mon profil** est contrôlée en
chargement différé, après rechargement de `/profile` et pendant la configuration
du second facteur.

Les parcours d'invitation et de récupération sont vérifiés avec des liens
fictifs : génération et révocation avec 2FA, choix du mot de passe, maintien du
second facteur du compte, ouverture de plusieurs fragments dans le même onglet
et absence de jeton dans les URL des requêtes HTTP. Ces tests ne modifient pas
le presse-papiers du PC.

Ce scénario complète les tests de l'API réelle ; il ne remplace pas les tests
d'intégration du backend ni les essais des applications Nextcloud. Il reste
séparé de `npm run check` pour ne pas imposer un navigateur aux contributeurs.

La corbeille est aussi vérifiée sur ordinateur et mobile : sélection partielle
et complète, restauration par lot avec conflit, confirmation ou annulation de la
suppression, progression et maintien des éléments en échec sélectionnés. Les
requêtes d'un lot restent séquentielles, sans répétition automatique. La liste
et le quota ne sont actualisés qu'une fois à la fin du traitement.

Les partages publics sont vérifiés avec un fichier fictif : création d'un lien
protégé, badges en liste et grille, gestion depuis **Mes partages**, refus d'une
période inversée, maintien du lien après modification et révocation. Les
parcours anonymes vérifient qu'aucun octet ou nom n'est exposé avant le mot de
passe, que texte et PDF utilisent les routes du partage et que le secret reste
absent des URL HTTP. Le presse-papiers réel n'est pas modifié.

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
prépare un artefact Linux téléchargeable, sans déploiement automatique. Voir le
[guide de déploiement](deployment.md) pour le serveur.

## Dépannage

- **`cargo` introuvable :** installer Rust avec rustup et rouvrir le terminal.
  `npm run cargo -- ...` reconnaît aussi l'installation utilisateur standard
  lorsque le PATH du terminal n'a pas encore été actualisé.
- **Erreur `link.exe` / `kernel32.lib` :** vérifier les composants MSVC et
  Windows SDK dans Visual Studio Installer.
- **PowerShell refuse `npm.ps1` :** utiliser `npm.cmd` à la place de `npm`, sans
  modifier globalement la politique d'exécution.
- **Port occupé :** arrêter l'ancien processus ou choisir un autre port. Vite
  utilise `strictPort` pour éviter de changer d'adresse silencieusement.
- **`LITECLOUD_WEB_DIR` invalide :** exécuter `npm run build:web` puis vérifier
  le chemin. Pour revenir au mode API seule :
  `Remove-Item Env:LITECLOUD_WEB_DIR -ErrorAction SilentlyContinue`.
