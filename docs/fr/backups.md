# Sauvegarde et restauration

[English](../backups.md)

Les commandes travaillent hors ligne, sans service supplémentaire. Une
sauvegarde complète conserve les fichiers ordinaires et la base SQLite ; un
export de comptes seul ne la remplace pas.

## Créer et vérifier une sauvegarde

Arrêter LiteCloud, puis utiliser le même répertoire de données et le même
utilisateur système que le service. Le verrou exclusif refuse la sauvegarde si
une instance utilise encore ce stockage. Les exemples utilisent le binaire
compilé ; en développement, le préfixe équivalent est
`npm run cargo -- run --locked -p litecloud-server --`.

```sh
litecloud-server backup create /sauvegardes/instance-2026-11-04
litecloud-server backup verify /sauvegardes/instance-2026-11-04
```

`backup create` lit `LITECLOUD_DATA_DIR`, ou `data/` depuis le répertoire
courant. Le parent `/sauvegardes` doit déjà exister et être accessible. La
destination doit être nouvelle et extérieure au stockage source. Aucun dossier
existant n'est écrasé. Le serveur peut redémarrer après la création ; vérifier
la copie ne nécessite pas d'ouvrir l'instance.

Sous Linux, avec le paquet Debian et un dossier de sauvegardes déjà réservé au
compte `litecloud` :

```sh
sudo systemctl stop litecloud
sudo litecloud-admin backup create /sauvegardes/instance-2026-11-04
sudo systemctl start litecloud
sudo litecloud-admin backup verify /sauvegardes/instance-2026-11-04
```

Contrôler le succès de chaque commande avant de poursuivre. Aucune planification
ni politique de rétention n'est installée automatiquement. Conserver une copie
indépendante du serveur.

## Contenu et garanties

```text
instance-2026-11-04/
  snapshot.json       version, compteurs et empreinte du manifeste
  manifest.sqlite3    chemins, tailles, dates et empreintes SHA-256
  data/               copie complète du stockage LiteCloud
```

La copie contient SQLite, ses éventuels fichiers WAL/SHM, les fichiers des
comptes, la corbeille et les fragments d'envois. Seul `.instance.lock` à la
racine est exclu. Aucune migration SQL, réindexation ou suppression de
temporaires n'est déclenchée dans la source par cette commande.

Les fichiers sont copiés et hachés avec un tampon de 64 Kio. L'inventaire
utilise SQLite avec un cache de 1 Mio ; l'arbre complet et les contenus ne sont
pas chargés en RAM. Le format accepte au maximum deux millions d'objets, 40
niveaux, des chemins de 2048 octets et un manifeste de 512 Mio. Les liens,
fichiers spéciaux et noms non portables sont refusés. Les dates des fichiers
sont conservées à la précision permise par le système de fichiers cible.

Le marqueur `snapshot.json` est écrit en dernier. Un échec nettoie la
destination réservée à cette opération. Une interruption brutale du processus
peut toutefois laisser une copie incomplète : `backup verify` doit réussir avant
qu'elle soit considérée comme une sauvegarde valide.

`backup verify` relit tous les contenus et contrôle les empreintes, les tailles,
les types et la présence exacte des objets du manifeste. Il ne modifie pas la
sauvegarde. Les empreintes détectent la corruption ; elles n'authentifient pas
une sauvegarde dont un attaquant peut réécrire tous les fichiers.

La sauvegarde est **en clair**, sans compression. Elle contient des données
personnelles et des vérificateurs de mots de passe. Les nouvelles destinations
sont privées sous Unix (`0700`, fichiers `0600`) ; sous Windows, elles héritent
des ACL du parent. Protéger le support et utiliser un chiffrement indépendant si
nécessaire. Ne pas publier ce dossier dans le frontend.

## Restaurer

La restauration exige une nouvelle destination. Son répertoire parent doit
exister ; une instance ou un dossier existant n'est jamais remplacé.

```sh
litecloud-server backup restore /sauvegardes/instance-2026-11-04 /donnees/litecloud-restaure
```

Toute la sauvegarde est vérifiée avant la création de la destination. Les
contenus sont contrôlés à nouveau pendant la copie, puis la base restaurée passe
un contrôle d'intégrité et de références. Une base d'une version de schéma non
prise en charge est refusée. Un échec retire la nouvelle destination ; la source
reste inchangée.

Les comptes, leurs mots de passe LiteCloud, quotas et identifiants de fichiers
sont conservés. Les anciennes sessions, jetons d'appareils et demandes de
connexion sont **révoqués automatiquement** dans la copie restaurée. Il faut se
reconnecter et autoriser à nouveau les clients Nextcloud.

À partir de 0.9.0, les invitations et liens de récupération de compte en attente
sont également révoqués dans la copie restaurée. Les liens transmis avant la
restauration doivent être régénérés ; les comptes déjà créés restent conservés.

Depuis 0.10.0, la restauration révoque également les partages publics et leurs
accès temporaires, afin de ne pas réactiver d'anciens liens. Les fichiers
partagés restent conservés. La clé `.mfa-key` est aussi nécessaire pour vérifier
les jetons chiffrés, même si aucun compte n'utilise le 2FA.

Depuis 0.6.0, la sauvegarde inclut aussi la clé privée `.mfa-key`, les rôles et
les secrets TOTP chiffrés. La restauration vérifie que la clé peut déchiffrer
les seconds facteurs actifs, puis supprime les connexions et configurations 2FA
en attente. Les codes de secours non utilisés restent valides. Une copie
manuelle de SQLite doit impérativement conserver la clé correspondante ; voir
l'[administration et le 2FA](administration.md#secrets-et-sauvegardes).

Avant le redémarrage, sélectionner explicitement le nouveau stockage avec
`LITECLOUD_DATA_DIR`. Sous Linux, exécuter la restauration avec le compte du
service pour conserver le bon propriétaire, puis adapter la configuration
systemd. Garder l'ancien stockage séparément pendant la vérification.

Si la restauration consiste en une copie manuelle ancienne, utiliser encore
`users revoke-all` avant de redémarrer. La révocation automatique ne s'applique
qu'à `backup restore`.

## Rapports pour les scripts

Chaque commande accepte `--json`. Le binaire écrit un objet JSON sur une ligne :
`files`, `directories`, `bytes` et `revoked_accesses`. Les compteurs décrivent
le contenu de la sauvegarde, avant révocation des accès restaurés. Le code de
sortie est non nul en cas d'échec. Utiliser directement le binaire pour analyser
sa sortie, sans les messages supplémentaires de npm/Cargo.

La
[reconstruction depuis les fichiers](architecture.md#sauvegarde-et-reconstruction)
reste possible lorsque seule une partie du stockage est récupérable.
