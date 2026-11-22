# Sauvegarde et restauration

[English](../backups.md)

Une sauvegarde complète, faite à l’arrêt, contient les fichiers, la base SQLite
et la clé privée. Un export des identités ne contient que les métadonnées des
comptes. Il sert à reconstruire l’index si vous avez encore les fichiers.

## Créer et vérifier une sauvegarde

Arrêtez LiteCloud, puis utilisez le dossier de données et le compte système du
service. Le verrou exclusif empêche la sauvegarde si le dossier de données est
encore utilisé. Le binaire lit `LITECLOUD_DATA_DIR` ou utilise `data/` dans le
dossier courant. Depuis le dépôt, préfixez les commandes par
`npm run cargo -- run --locked -p litecloud-server --`.

```sh
litecloud-server backup create /sauvegardes/copie-litecloud
litecloud-server backup verify /sauvegardes/copie-litecloud
```

Choisissez une destination qui n’existe pas encore, en dehors du dossier source.
Le dossier parent doit exister et être accessible en écriture au compte du
service. Vous pouvez redémarrer après la création. La vérification lit la copie
indépendamment de l’instance.

Avec le paquet Debian, `litecloud-admin` reprend la configuration et le compte
du service.

```sh
sudo systemctl stop litecloud
sudo litecloud-admin backup create /sauvegardes/copie-litecloud
sudo systemctl start litecloud
sudo litecloud-admin backup verify /sauvegardes/copie-litecloud
```

Vérifiez le résultat de chaque étape. La fréquence et la durée de conservation
des sauvegardes sont à votre charge. Gardez une copie vérifiée sur un support
indépendant du serveur.

## Contenu et garanties

```text
copie-litecloud/
  snapshot.json       version, compteurs et empreinte du manifeste
  manifest.sqlite3    chemins, tailles, dates et empreintes SHA-256
  data/               copie complète des données LiteCloud
```

La copie contient SQLite et ses éventuels fichiers WAL/SHM, la clé `.mfa-key`,
les fichiers des comptes, la corbeille et les fragments d’envoi. Le verrou
`.instance.lock` à la racine est exclu. La création laisse la base source et les
fichiers temporaires en place.

LiteCloud copie et calcule les empreintes par blocs de 64 Kio. Le manifeste
utilise un cache SQLite de 1 Mio. Une sauvegarde peut contenir au maximum deux
millions d’objets sur 40 niveaux, avec des chemins de 2 048 octets et un
manifeste de 512 Mio. Les liens, fichiers spéciaux et noms non portables sont
refusés. La précision des dates dépend du système de fichiers de destination.

LiteCloud écrit `snapshot.json` à la fin. Une erreur ordinaire entraîne le
nettoyage de la destination créée. Un arrêt brutal peut laisser une copie
incomplète. `backup verify` lit les fichiers et compare les entrées, les types,
les tailles et les empreintes au manifeste. Les empreintes détectent une
corruption. Une personne capable de réécrire toute la sauvegarde pourrait aussi
recalculer les empreintes.

La sauvegarde est en clair et sans compression. Protégez le support et
chiffrez-le à part si nécessaire. Sous Unix, LiteCloud crée les dossiers en mode
0700 et les fichiers en mode 0600. Sous Windows, ils héritent des droits du
dossier parent. Conservez les copies hors du dossier web.

## Restaurer

Choisissez une destination inexistante dont le dossier parent existe.

```sh
litecloud-server backup restore /sauvegardes/copie-litecloud /donnees/litecloud-restaure
```

LiteCloud vérifie la sauvegarde avant de créer la destination, contrôle à
nouveau les fichiers pendant la copie, puis vérifie l’intégrité, les références
et le schéma de la base restaurée. En cas d’erreur ordinaire, il retire la
nouvelle destination.

La restauration conserve les fichiers, identifiants, quotas, mots de passe,
rôles, seconds facteurs configurés et codes de secours encore valides. Elle
vérifie la clé des secrets chiffrés et révoque les sessions, appareils, demandes
de connexion et configurations 2FA en attente, ainsi que les liens d’invitation,
de récupération et de partage public et leurs accès temporaires.
Reconnectez-vous, autorisez à nouveau les appareils et recréez les liens
nécessaires. Gardez SQLite et `.mfa-key` ensemble, même sans TOTP.
[Secrets et sauvegardes](administration.md#secrets-et-sauvegardes).

Sous Linux, restaurez avec le compte du service. Renseignez le nouveau dossier
dans `LITECLOUD_DATA_DIR` avant le démarrage et gardez l’ancienne copie à part
le temps des vérifications. Si vous remettez en place une copie à la main,
exécutez `users revoke-all` à l’arrêt avant un redémarrage. `backup restore`
effectue cette révocation automatiquement.

## Rapports pour les scripts

Avec `--json`, les commandes écrivent une ligne JSON avec les champs `files`,
`directories`, `bytes` et `revoked_accesses`. Les compteurs décrivent la copie
avant révocation. Un échec produit un code de sortie non nul. Utilisez
directement le binaire pour lire sa sortie depuis un script.

Si vous n’avez que les fichiers et un export des identités, suivez la
[reconstruction depuis les fichiers](architecture.md#sauvegarde-et-reconstruction).
