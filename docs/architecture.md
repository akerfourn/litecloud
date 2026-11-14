# Architecture et sécurité

## Objectif

Un cloud personnel pour une dizaine de comptes sur un serveur ancien avec 1 Go
de RAM. Un processus Rust, un fichier SQLite et des fichiers ordinaires sur
disque. Le schéma SQL est propre à LiteCloud ; seules les API sont adaptées à
Nextcloud.

## Organisation

```text
Interface Preact ── API native ────┐
                                 ├── files : opérations et index
Client Nextcloud ── WebDAV/OCS ────┘      ├── cap-std : contenu confiné
                                        └── SQLite : comptes et métadonnées
```

`auth` gère sessions et appareils ; `files` porte les mêmes opérations pour le
web et WebDAV ; `storage` encapsule les accès aux répertoires. Les adaptateurs
HTTP n'utilisent jamais un identifiant utilisateur fourni par le client comme
autorité.

L'interface est statique. Le navigateur trie, filtre et prépare les envois ; une
file séquentielle limite les pointes de charge. Aucun polling continu, rendu
Node, préchargement récursif, cache Redis ou génération serveur de miniatures.
Les tailles, quotas, chemins et droits sont toujours vérifiés côté serveur.

Le web affiche les entrées par lots de 100, avec recherche, tri et catégories
calculés sur le dossier courant dans le navigateur. Les vues liste/grille et le
thème sont les seules préférences enregistrées dans `localStorage`. Les polices
système, icônes et illustrations SVG sont locales.

Un aperçu ne télécharge que le fichier sélectionné. Les textes UTF-8 sont
affichés comme du texte, y compris HTML, SVG et Markdown, sans injection de
HTML. Les images raster et textes ont des limites réelles de téléchargement ;
les ETag sont vérifiés, une fermeture annule les requêtes et les URL de blobs
sont libérées. PDF.js lit les PDF par portions, sans gestionnaire de scripts PDF
ni liens externes actifs. Les médias attendent une action explicite avant
lecture. Voir les [lecteurs et seuils](previews.md). Le quota est demandé après
un court délai, puis après les mutations, sans polling continu.

## Persistance

```text
data/
  litecloud.sqlite3           comptes, vérificateurs, sessions, appareils, index
  .mfa-key                   clé privée des secrets TOTP et des liens publics
  .instance.lock             verrou exclusif du processus
  users/<identifiant-stable>/
    files/                   fichiers accessibles à cet utilisateur
    trash/                   objets archivés et manifestes de restauration
    temporary/               écritures non publiées
    chunks/                  envois WebDAV découpés, conservés pour reprise
```

L'identifiant du répertoire est aléatoire et indépendant du nom de connexion.
Les fichiers restent lisibles sans SQLite. Les données privées ne sont jamais
servies par le serveur de frontend statique.

SQLite est embarqué, avec migrations versionnées, clés étrangères, WAL,
`synchronous=FULL` et requêtes paramétrées. Une connexion protégée par mutex est
utilisée hors de la boucle HTTP. Les lectures de métadonnées inchangées ne
réécrivent pas l'index.

Les lectures de métadonnées partagent le verrou des mutations, de l'inventaire
sur disque jusqu'à l'enregistrement en base. Les propriétés d'un dossier DAV et
de ses enfants proviennent du même instantané. Le verrou reste détenu par le
travail bloquant si la requête est annulée, ce qui évite de réinsérer des
métadonnées périmées après un déplacement. Il est libéré avant de transmettre le
contenu d'un téléchargement. Cette sérialisation courte privilégie la cohérence
pour le petit nombre de comptes visé.

Les écritures sont d'abord reçues dans un fichier temporaire, avec vérification
du nombre d'octets, synchronisation disque, puis renommage sur le même système
de fichiers. Les remplacements conservent l'ancien contenu dans la corbeille.
Les copies sont préparées avant publication ; les suppressions courantes sont
des déplacements en corbeille. La restauration refuse d'écraser un fichier
existant.

Les copies et archives de remplacement sont préparées dans un répertoire
temporaire réservé, nettoyé dès qu'une opération échoue. Une archive devient
restaurable après publication de son contenu complet. Un déplacement refusé
retire son manifeste inachevé ; un manifeste déjà associé à du contenu publié
est conservé même si une synchronisation disque ultérieure échoue.

Les ETag sont invalidés durablement avant les mutations : une interruption peut
forcer une nouvelle lecture, mais ne doit pas masquer une modification publiée.
Les répertoires sont synchronisés sous Unix. Les écritures disque et SQLite ne
constituent pas une transaction distribuée : l'index est réconcilié depuis le
disque et peut nécessiter une resynchronisation après récupération. Les
opérations de mutation engagées conservent leur verrou même si le client se
déconnecte.

Au redémarrage, les fichiers temporaires non publiés sont nettoyés. Les
fragments WebDAV restent disponibles jusqu'à expiration ; les collections
expirées sont nettoyées lors de l'ouverture d'un nouvel envoi.

## Envois depuis le navigateur

Le web garde une file séquentielle : un fichier et une requête d'envoi à la
fois. Les fichiers de moins de 32 Mio utilisent un PUT direct. À partir de 32
Mio, le navigateur utilise les envois découpés WebDAV existants, avec des
fragments de 8 Mio obtenus par `File.slice`, sans charger le fichier complet en
mémoire. La session web et les protections d'origine restent nécessaires.

`GET /api/v1/upload-limits`, réservé à une session navigateur, annonce la limite
du fichier complet et le nombre maximal de fragments. Le web vérifie la taille
avant le premier envoi. La limite totale reste celle de
`LITECLOUD_MAX_UPLOAD_BYTES`, indépendamment du découpage.

nginx ne fournit pas automatiquement sa limite de requête au navigateur. Si le
proxy refuse un envoi direct avec HTTP 413, le web essaie les fragments. Si un
fragment est refusé avec 413, sa taille est divisée par deux, jusqu'à un minimum
de 256 Kio, en respectant les 10 000 fragments maximum du serveur. Les erreurs
réseau temporaires relancent uniquement le fragment courant, au plus deux fois,
après une puis deux secondes. Une erreur de droit, de quota ou de conflit n'est
pas relancée. Aucun polling de progression n'est ajouté.

Après les fragments, le panneau affiche la finalisation pendant l'assemblage. La
publication conserve `If-None-Match: *` : un fichier apparu entre-temps ne doit
pas être écrasé. Cette publication n'est jamais relancée automatiquement si sa
réponse est perdue ; vérifier le dossier avant un nouvel envoi. Une annulation
pendant cette phase peut arriver après la publication du fichier.

Les fragments et le temporaire assemblé coexistent pendant la finalisation, soit
environ deux fois la taille du nouveau fichier, comptées dans le quota. En cas
d'échec ou d'annulation, le navigateur tente de supprimer les fragments avec un
délai de cinq secondes. Si le serveur reste inaccessible, leur nettoyage
ultérieur suit l'expiration WebDAV existante. La reprise n'est pas persistée
après fermeture ou rechargement de la page.

## Authentification et isolation

- Comptes créés depuis une commande locale ou une invitation émise par un
  administrateur avec 2FA, sans inscription publique ni mot de passe par défaut.
  Mots de passe de 8 caractères minimum, maximum 1024 octets. Une phrase de
  passe longue et unique reste conseillée pour un accès distant.
- Argon2id avec les paramètres natifs de la bibliothèque retenue : 19 Mio, deux
  passes, un degré de parallélisme. Un seul calcul de mot de passe à la fois et
  une limite globale de 30 tentatives de connexion par minute.
- Aléa cryptographique du système, sans secours prévisible. Sessions et jetons
  d'application aléatoires de 256 bits ; seule leur empreinte SHA-256 est en
  base.
- Cookies HttpOnly, SameSite=Lax et Secure sous HTTPS, préfixe `__Host-` sous
  HTTPS, expiration fixe à 24 heures. Pas de jeton dans le stockage web du
  navigateur. Plusieurs en-têtes `Cookie` sont lus ensemble ; un cookie de
  session répété ou plusieurs en-têtes `Authorization` font refuser l'accès.
- Mutations web protégées par origine exacte et en-tête personnalisé, y compris
  la connexion et l'autorisation d'un appareil. Aucun CORS permissif.
- Login Flow v2 : demande valable 20 minutes, autorisation explicite, remise du
  jeton une seule fois pendant cinq minutes. Jetons d'appareil indépendants,
  révocables et limités à 20 par compte. Mot de passe principal refusé en
  WebDAV. La session, son expiration, l'état du compte et le second facteur sont
  revérifiés dans la transaction qui crée le jeton ou approuve la demande
  Nextcloud. Une requête en attente ne peut recréer un accès après révocation.
- Le rôle administrateur exige une session navigateur validée avec 2FA. Chaque
  modification d'administration vérifie et consomme un code TOTP frais dans la
  même transaction que la modification. Les échecs de vérification sont
  conservés et les codes déjà employés refusés.
- Changer un mot de passe révoque sessions, appareils et liens publics. Les
  écritures de fichiers revérifient l'accès avant publication ; les
  téléchargements déjà ouverts ne peuvent pas être rappelés.
- Chemins relatifs validés, composants `.`/`..` et caractères de contrôle
  refusés. Les contraintes de noms Windows s'appliquent aux hôtes Windows ;
  Linux conserve les caractères imprimables littéraux, dont `*`, `:` et `\`. Les
  URL WebDAV encodent chaque composant et refusent les antislashs bruts avant
  normalisation. Liens symboliques et fichiers spéciaux refusés. Les capacités
  de répertoire `cap-std` confinent les opérations au répertoire de
  l'utilisateur, y compris pendant la résolution des chemins.
- Téléchargements en pièce jointe, type générique et `nosniff`. La page web
  utilise une CSP restrictive, une interdiction d'iframe et aucune ressource
  externe.
- Sous Unix, le répertoire de données doit être privé (`0700`). Windows reste
  adapté aux essais ; les ACL du répertoire doivent être gérées par l'opérateur.

Le modèle suppose un stockage local géré exclusivement par LiteCloud, un compte
système dédié et un administrateur de confiance. Ne pas partager ce répertoire
en écriture avec Nextcloud ou un autre service pendant l'exécution. Le contenu
n'est pas chiffré par l'application au repos.

## Budget de ressources

- Une boucle asynchrone, quatre threads bloquants maximum.
- Huit travaux de stockage et huit mutations en attente maximum. Les budgets
  restent réservés tant que le travail ou son nettoyage continue, même après
  l'annulation de la requête HTTP.
- Seize requêtes actives, deux envois et huit téléchargements simultanés
  maximum. Les téléchargements publics utilisent au plus quatre de ces huit
  places, conservées jusqu'à la fin du flux ou sa fermeture.
- Deux réponses `PROPFIND` simultanées, XML entrant limité à 64 Kio, sortant à 4
  Mio, entités DTD interdites et nombre de nœuds/propriétés borné.
- JSON/formulaires limités à 16 Kio. Lecture des petites requêtes bornée dans le
  temps ; uploads limités à une heure, avec 30 secondes maximum sans réception.
- Taille de fichier par défaut : 1 Gio. Les quotas prennent en compte contenu,
  corbeille, fragments et fichiers en préparation. Contrôle réel sur disque
  avant publication ; le cache de quota d'affichage n'est pas une autorité
  d'écriture.
- Inventaires bornés, profondeur de 32 niveaux, 2000 entrées par réponse et
  100000 objets par inventaire utilisateur. Les noms sont limités à 255 octets,
  les chemins à 1024 octets. Pas de cache global de contenu.

Le calcul réel des quotas parcourt les métadonnées du disque : ce choix évite un
sous-comptage lors de la reconstruction mais peut coûter cher sur de grands
arbres. Une comptabilité incrémentale reconstructible sera une optimisation
ultérieure, après mesure, sans déplacer cette autorité vers le navigateur.

Cibles provisoires, à confirmer sur Linux : RSS inférieur à 64 Mio au repos et
128 Mio avec deux transferts. Ne pas confondre RSS, cache disque du système et
consommation du reverse proxy. Le binaire doit cibler une architecture
générique, sans `target-cpu=native` pour un autre CPU.

## Sauvegarde et reconstruction

`backup create` copie le répertoire entier à l'arrêt, SQLite et ses fichiers
associés compris, sans ouvrir ni migrer la base source. Un manifeste SQLite
évite de charger tout l'inventaire en RAM ; les contenus sont hachés en flux.
`backup verify` détecte les fichiers absents, inattendus ou altérés. La copie
refuse les liens et les imbrications avec la source. Voir le
[format et les commandes](backups.md).

`backup restore` exige une destination neuve, vérifie les contenus, contrôle la
base restaurée et révoque automatiquement sessions, appareils et demandes de
connexion. Les comptes et les vérificateurs de mots de passe natifs sont
conservés. Ces commandes n'ouvrent pas l'instance courante. Les exports
d'identités ne remplacent pas une sauvegarde complète.

`users export` produit un manifeste versionné des identifiants, noms et quotas,
sans mots de passe ni jetons. `users import` réassocie des répertoires existants
et crée des comptes inactifs. `users password` leur attribue de nouveaux accès.
`reindex` reconstruit les métadonnées à partir des fichiers, y compris pour un
compte inactif. Le parcours est borné et ne charge pas l'arbre complet en RAM.
Une transaction unique conserve les identifiants des chemins existants,
renouvelle les ETag et retire les lignes obsolètes. Les chemins rencontrés sont
suivis dans une table SQLite temporaire, sans schéma persistant ajouté. Un échec
annule toute la reconstruction. `--dry-run` annule la transaction après calcul
du rapport ; `--json` expose les champs `dry_run`, `entries` (hors racine) et
`removed`. Le format des commandes reste indépendant du schéma SQLite.

Une base complète permet de retrouver les vérificateurs natifs. Les fichiers
seuls ne permettent pas de reconstruire les mots de passe, les droits
historiques ou tous les identifiants de synchronisation. Une récupération
partielle peut imposer une nouvelle synchronisation des clients.
`migration inspect` inventorie les comptes Nextcloud explicitement choisis.
`migration import` valide les empreintes compatibles, copie les fichiers en flux
vers une destination neuve et indexe les comptes inactifs dans une transaction.
Un marqueur persistant interdit de servir un import interrompu. Les helpers de
copie, permissions et destination neuve sont partagés avec les sauvegardes pour
garder les mêmes garanties de nettoyage et de confinement. Les empreintes
héritées sont bornées en coût et converties à la première connexion compatible
réussie. Les marqueurs usuels de chiffrement sont refusés ; leur absence ne
garantit pas des contenus en clair. Voir les
[formats et limites de l'import](migration.md).

Sur Linux, `migration move` prépare l'index et un journal SQLite privé hors du
stockage servi avant de renommer les dossiers sur le même volume. La reprise se
fonde sur les identités physiques ; aucun nettoyage récursif n'efface une
destination après le début des déplacements. Les anciens droits sont conservés
dans ce journal, protégé du compte de service. Un retour remet les fichiers
actuels dans Nextcloud arrêté et garde LiteCloud bloqué pour éviter de servir
des dossiers vides.

## Dépendances ajoutées

- `rusqlite` avec SQLite embarqué : pas d'installation ou de daemon de base
  séparé.
- `cap-std` : confinement par des handles de répertoires plutôt qu'une simple
  comparaison de chaînes de chemins, vulnérable aux courses de résolution.
- `same-file` : détection des alias désignant un même objet, notamment sur les
  systèmes de fichiers Windows insensibles à la casse, avant déplacement ou
  copie.
- `rustix`, directement sur Linux : renommages sans remplacement et changements
  de propriétaires par descripteur, pour le déplacement journalisé. Cette
  bibliothèque était déjà transitive via `cap-std` ; les fonctions privilégiées
  ne sont utilisées que par l'administration hors ligne.
- `argon2`, `getrandom`, `sha2`, `zeroize` : primitives éprouvées pour les mots
  de passe, les secrets et leurs empreintes, sans cryptographie maison.
- `bcrypt` : vérification des empreintes Nextcloud `1|$2y$` lors d'une connexion
  après import ; aucun nouveau mot de passe n'utilise bcrypt.
- `totp-rs` : codes TOTP et URI de configuration compatibles avec les
  authentificateurs, sans implémentation locale de l'algorithme.
- `chacha20poly1305` : chiffrement authentifié XChaCha20-Poly1305 des secrets
  TOTP, adapté aux processeurs sans accélération AES. Clé privée séparée de
  SQLite ; voir les [sauvegardes du second facteur](administration.md).
- `qrcode` côté web : QR code dessiné localement sur canvas ; dépendance chargée
  uniquement pendant la configuration du second facteur.
- `roxmltree` : analyse XML bornée pour WebDAV, avec DTD désactivées.
- `url`, `percent-encoding`, `base64`, `httpdate`, `mime_guess` : traitement
  explicite des formats nécessaires aux protocoles, sans parseur HTTP bricolé.
- `clap` et `rpassword` : administration locale et saisie masquée des mots de
  passe.

Références :
[OWASP, stockage des mots de passe](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html),
[confinement cap-std](https://docs.rs/cap-std/latest/cap_std/fs/struct.Dir.html).

## Revue de sécurité du 11 novembre 2026

La revue du code 0.10.0 couvre l'authentification, TOTP, l'administration, les
invitations et réinitialisations, WebDAV/OCS, les partages publics, les accès au
stockage, les prévisualisations et les exemples nginx/systemd. Les contrôles
d'accès doivent rester côté serveur, conformément au principe de
[vérification systématique des autorisations OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html#validate-the-permissions-on-every-request).

### Corrections

- **Révocation et délégation concurrentes** : une session validée au début d'une
  requête pouvait encore créer un jeton d'appareil ou approuver une demande
  Nextcloud après sa révocation. Le nouveau jeton aurait alors survécu à cette
  révocation. La vérification du compte, de la session, de son expiration et du
  second facteur est désormais atomique avec la délégation. Les partages
  utilisent le même contrôle centralisé. Les tests conservent une identité
  initialement valide, révoquent l'accès puis vérifient que ni jeton ni demande
  approuvée ne sont créés.
- **En-têtes ambigus** : la lecture des cookies prend maintenant en compte
  toutes les lignes `Cookie`, refuse un cookie de session répété et accepte les
  autres cookies sur des lignes séparées. Plusieurs en-têtes `Authorization`
  sont refusés. Il s'agit d'un durcissement du traitement des identifiants ;
  aucun contournement d'accès n'a été démontré par ce seul cas.

### Vérifications effectuées

- 121 tests Rust réussis sous Windows, dont 54 scénarios HTTP, avec données
  fictives et horloge contrôlée. Les tests propres à Unix restent à exécuter
  sous Linux ; la CI prévoit les deux systèmes.
- 38 tests frontend et six tests de scripts réussis ; TypeScript, ESLint, Clippy
  et les contrôles de formatage passent.
- `npm audit` : aucune vulnérabilité connue signalée pour les dépendances
  verrouillées, y compris celles de développement.
- `cargo-audit` 0.23.0 : aucune vulnérabilité ni alerte signalée pour les 223
  dépendances du verrouillage. Base
  [RustSec](https://github.com/RustSec/advisory-db) au commit
  `901cf64f2d04dc7f9f26bbbd50a3010378de034d`, 1 453 avis consultés.

### Limites et points restant à traiter

Les quotas de requêtes et de calculs bornent les ressources, mais les limites de
tentatives de connexion et d'ouverture publique restent globales. Un attaquant
peut consommer ces budgets et gêner temporairement les utilisateurs. Une
limitation par source au reverse proxy constituerait une protection
complémentaire ; les budgets globaux restent utiles pour la RAM du serveur.

Les fichiers et sauvegardes restent lisibles par un opérateur ayant accès au
disque. Le chiffrement des secrets protège notamment une fuite de SQLite sans sa
clé ; il ne protège pas contre la compromission du compte système LiteCloud ou
de root. Les fichiers déjà transmis à un destinataire ne sont pas révocables.

Cette revue n'inclut pas de test d'intrusion du serveur distant, de mesure de
résistance à une saturation réseau, ni de contrôle de la configuration
effectivement installée. Aucun paquet n'a été produit ou déployé pendant la
revue. Les résultats des scanners sont datés et ne garantissent pas l'absence de
vulnérabilités inconnues.
