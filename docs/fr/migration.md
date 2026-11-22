# Migrer les fichiers locaux depuis Nextcloud

[English](../migration.md)

La commande `migration import` du binaire existant copie les comptes choisis
vers un **nouveau stockage LiteCloud**, avec une nouvelle base SQLite et un
index déjà rempli. Elle ne modifie pas Nextcloud et ne requiert ni PHP, ni
MySQL, ni Redis. `migration inspect` reste un inventaire en lecture seule.

Si le serveur n'a pas de place pour cette copie, utiliser le
[déplacement journalisé sans copie](migration-without-copy.md), réservé à Linux
et à un seul système de fichiers. Il dispose d'une reprise après interruption et
d'un retour des fichiers actuels à Nextcloud arrêté. Les étapes suivantes
décrivent le parcours **par copie**, qui reste disponible.

## Transition : un seul système écrit

Ne pas donner le même dossier à deux instances actives. Nextcloud conserve un
index, des identifiants, versions et métadonnées en base ; une écriture externe
n'est pas coordonnée avec son fonctionnement. Sa commande
[`files:scan`](https://docs.nextcloud.com/server/stable/admin_manual/occ_files.html)
permet une nouvelle analyse, pas une gestion des écritures concurrentes.
LiteCloud utilise aussi une arborescence propre `users/<id>/files` ; le dossier
Nextcloud ne constitue pas un stockage LiteCloud prêt à ouvrir.

Le chemin recommandé :

1. Terminer et vérifier une sauvegarde indépendante de Nextcloud, comprenant
   fichiers, base et configuration nécessaires à son retour.
2. Pour un essai, importer une copie cohérente hors ligne dans LiteCloud et
   utiliser des fichiers ou comptes d'essai ; Nextcloud peut rester actif sur
   **son propre stockage**. Les écritures d'essai ne se fusionnent pas.
3. Pour la bascule réelle, arrêter les écritures Nextcloud et les anciens
   clients, figer une dernière source cohérente, puis refaire l'import vers un
   dossier neuf. La maintenance doit couvrir toute la lecture/copie ; l'outil ne
   peut pas la garantir à la place de Nextcloud.
4. Activer les comptes vérifiés et démarrer LiteCloud. Conserver Nextcloud
   arrêté avec sa base et ses fichiers figés, en plus de la sauvegarde.

Nextcloud reste redémarrable, mais sa copie devient ancienne dès les premières
écritures LiteCloud. Un retour demande de conserver et réconcilier les ajouts,
modifications et suppressions intervenus depuis la bascule. Ne pas simplement
relancer d'anciens clients sur un état différent.

Déplacer le dossier du snap et mettre un lien symbolique n'est pas nécessaire
pour cette procédure. Les droits et restrictions du snap peuvent aussi rendre un
chemin externe inaccessible ; suivre son
[guide de déplacement](https://github.com/nextcloud-snap/nextcloud-snap/wiki/Wiki-Change-data-directory)
si un déplacement indépendant est souhaité. L'import refuse les liens et les
fichiers spéciaux, ainsi que toute destination incluse dans la source.

`migration import` copie les fichiers et nécessite une seconde copie de travail.
`migration move` utilise le déplacement journalisé décrit séparément quand cette
place n'est pas disponible. La sauvegarde de sécurité reste indépendante du
stockage de travail dans les deux cas.

## Préparer automatiquement depuis le snap

À partir de LiteCloud 0.3.0, le paquet fournit une commande de préparation :

```sh
sudo litecloud-nextcloud-prepare /root/litecloud-preparation \
  --fallback-quota-gib 1024
```

Nextcloud doit encore fonctionner : le script lit son dossier de données, le nom
de sa base et son préfixe via `occ`, puis ses comptes locaux et quotas via le
client MySQL du snap. Aucune dépendance supplémentaire n'est installée. Le
parcours des métadonnées s'effectue à priorité CPU/disque réduite. Aucun contenu
de fichier n'est lu, déplacé ou copié ; aucun compte n'est activé.

Le répertoire de sortie doit être neuf, extérieur aux données Nextcloud, et son
parent doit exister. Il est créé en mode 700 avec trois fichiers en 600 :

- `mapping.json` : même identifiant Nextcloud et LiteCloud, quotas en octets ;
- `users.jsonl` : empreintes compatibles des seuls comptes sélectionnés ;
- `report.json` : inventaire et écarts, sans empreintes ni noms de fichiers.

Les comptes ayant un dossier `files` ordinaire sont sélectionnés, même s'il est
vide. Les comptes sans ce dossier et les dossiers `files` sans compte exporté
sont **signalés dans le rapport**. Les dossiers techniques `appdata_*` ne sont
pas assimilés à des utilisateurs. Relire ces écarts avant de décider du
périmètre réel de migration ; la préparation ne migre rien.

Les quotas finis sont conservés, y compris le quota par défaut de l'application
`files`. Le script lit les préférences standard en base, pas les événements de
quotas surchargés par d'autres applications. Un quota fini insuffisant n'est pas
augmenté : le rapport le signale et le déplacement le refusera.

L'option `--fallback-quota-gib 1024` choisit explicitement un plafond de 1 Tio
pour les comptes illimités ou sans quota. Elle ne réserve pas d'espace et ne
remplace pas les quotas finis. Sans cette option, un quota illimité demande une
décision explicite. Les identifiants incompatibles, empreintes invalides, liens,
chiffrement détecté et inventaires hors limites arrêtent la préparation. Aucun
nom n'est normalisé ou changé silencieusement.

Un chemin refusé affiche sur la sortie d'erreur du CLI le compte, le chemin
relatif au dossier `files` et la règle concernée. Les caractères de contrôle
sont échappés pour protéger le terminal. Les réponses HTTP restent génériques et
les empreintes ne sont jamais affichées.

Depuis 0.5.0, les règles suivent le système du **serveur**. Sous Linux/Unix, les
noms imprimables contenant `*`, `?`, `:`, `"`, `<`, `>`, `|` ou `\`, les noms
comme `CON` et les points/espaces finaux sont conservés littéralement. Ils ne
sont ni des jokers ni des commandes. Les restrictions de noms Windows ne
s'appliquent que lorsque le serveur fonctionne sous Windows.

Les chemins absolus, composants `.`/`..`, caractères de contrôle, liens et
limites de ressources restent contrôlés. Les antislashs dans les URL WebDAV
doivent être encodés en `%5C` ; les antislashs bruts sont refusés avant toute
normalisation d'URL. Un client Windows peut refuser de synchroniser des noms que
son propre système ne peut pas stocker. LiteCloud ne renomme aucun fichier sur
le serveur ; le client peut appliquer ses propres règles à la copie locale.

Le script affiche ensuite une commande `migration move --dry-run` avec les
chemins détectés. Elle utilise directement le binaire avec root, car les exports
sont privés et les fichiers appartiennent encore à Nextcloud. Ne pas utiliser
`litecloud-admin` pour accéder à cette préparation privée de root. Ne jamais
partager `users.jsonl` dans une conversation ou un journal.

La source restant active, cet inventaire n'est pas un snapshot. Pour la bascule
finale, refaire une préparation dans un **nouveau dossier**, après passage en
maintenance et avant arrêt des services Nextcloud. Cela reprend les changements
récents de comptes, quotas et mots de passe. Le déplacement fait ses propres
contrôles définitifs avec les deux applications arrêtées.

L'intégration du script est testée avec des commandes snap simulées dans le
conteneur de validation ; elle reste à vérifier sur l'instance Nextcloud réelle.
Le
[client du snap](https://github.com/nextcloud-snap/nextcloud-snap/blob/master/src/mysql/bin/run-mysql)
charge ses identifiants MySQL, sans mot de passe à saisir. La résolution du
[quota utilisateur](https://github.com/nextcloud/server/blob/stable34/lib/private/User/User.php)
suit les préférences `files/quota` et `files/default_quota`.

## Choisir manuellement les comptes et leurs quotas

Créer `mapping.json` en UTF-8 :

```json
{
  "users": [
    {
      "quota": 10737418240,
      "source_user": "ancien-identifiant",
      "username": "alice"
    }
  ],
  "version": 1
}
```

`source_user` est le dossier du compte Nextcloud et son `uid` exporté.
`username` est le nom LiteCloud, volontairement choisi ; les noms d'affichage ne
sont pas repris. Les quotas sont en octets. Doublons, noms invalides, champs
inconnus, quotas nuls et versions inconnues sont refusés. Une simulation signale
les quotas insuffisants ; l'import les refuse avant de créer sa cible.

Seuls les répertoires `<source_user>/files` choisis sont parcourus. L'outil
n'infère pas des comptes depuis `appdata_*` et les autres dossiers racine.

## Préparer les empreintes de mots de passe

L'export `users.jsonl` est un objet JSON par ligne avec `uid`, `password_hash`
et éventuellement `display_name`. Conserver les préfixes et les empreintes
**complets**, sans copier ces secrets dans une conversation ou les journaux. Le
fichier doit être privé :

```sh
chmod 600 /chemin/prive/users.jsonl
```

L'outil accepte au maximum 1 Mio et 1000 comptes exportés. Chaque compte choisi
doit avoir exactement une entrée. Les seuls formats repris sont :

- `1|$2y$...` : bcrypt, coût 10 à 14.
- `3|$argon2id$v=19$...` : Argon2id, 19 à 64 Mio, 2 à 4 passes, parallélisme 1,
  empreinte de 32 octets.

Cela couvre les empreintes bcrypt coût 10 et Argon2id 64 Mio/4 passes déjà
identifiées. Les formats anciens, Argon2i, annuaires externes et paramètres hors
limites demandent une autre procédure ; ils sont refusés sans essayer d'allouer
une mémoire arbitraire. La dépendance Rust `bcrypt` sert uniquement à vérifier
ces anciens mots de passe. Les nouveaux utilisent Argon2id.

Ces versions Nextcloud utilisent `password_hash` sur le mot de passe sans le
`passwordsalt` historique ; `config.php` n'est ni lu ni exécuté. Voir le
[code du hasher Nextcloud](https://github.com/nextcloud/server/blob/master/lib/private/Security/Hasher.php).

Les comptes importés restent **inactifs** : l'export ne prouve ni leur état
actif, ni l'absence de double authentification. LiteCloud ne reprend pas le MFA,
les restrictions de connexion, sessions et mots de passe d'application
Nextcloud. Vérifier les personnes autorisées avant `users enable`; pour un
compte nécessitant le MFA, attendre un mécanisme équivalent ou appliquer une
protection adaptée avant de l'ouvrir.

À la première connexion web réussie, une empreinte compatible est remplacée
atomiquement par Argon2id LiteCloud (19 Mio, 2 passes), en conservant le mot de
passe. Les vérifications sont sérialisées ; les 64 Mio ne sont utilisés que pour
une vérification héritée. Un ancien mot de passe inférieur au minimum actuel, ou
bcrypt avec une saisie de 72 octets ou plus, reste dans son format d'origine
jusqu'à un changement explicite. Ce dernier cas préserve la troncature
historique de bcrypt au lieu de fixer silencieusement un suffixe.

## Simulation et import

La source doit contenir `.ncdata` ou `.ocdata`. Utiliser une copie figée, ou une
instance effectivement arrêtée. Les contrôles de taille/date détectent certaines
modifications concurrentes mais ne créent pas de snapshot.

Exemple avec le paquet Debian et des fichiers de migration déjà lisibles par le
compte système `litecloud` :

```sh
sudo systemctl stop litecloud
sudo litecloud-admin migration inspect /migration/nextcloud /migration/mapping.json
sudo litecloud-admin migration import /migration/nextcloud /migration/mapping.json /migration/users.jsonl /var/lib/litecloud/data --dry-run
sudo litecloud-admin migration import /migration/nextcloud /migration/mapping.json /migration/users.jsonl /var/lib/litecloud/data
sudo litecloud-admin users list
sudo litecloud-admin users enable alice
sudo systemctl start litecloud
```

Adapter tous les chemins ; la destination doit être **inexistante** et son
parent doit exister, être accessible en écriture et être extérieur à la source.
Le paquet prépare `/var/lib/litecloud`, pas son sous-dossier `data`. Ne pas
changer globalement les droits des données Nextcloud pour cet import. Préparer
plutôt une copie de migration privée lisible par `litecloud`, avec `users.jsonl`
en mode 600 appartenant à ce compte. Le wrapper utilise ce compte, pas root, et
conserve le répertoire courant pour les chemins relatifs.

Sans paquet, remplacer `sudo litecloud-admin` par le binaire `litecloud-server`,
avec l'utilisateur et l'environnement adéquats. En développement, utiliser
`npm run cargo -- run --locked -p litecloud-server --`. Ces commandes prennent
des destinations explicites et n'ouvrent pas le stockage courant. `--json`
produit un rapport de totaux par compte, sans empreintes ni liste de fichiers.

La simulation parcourt les métadonnées, valide les comptes/empreintes, quotas et
chemins, mais ne lit pas les contenus et ne réserve pas l'espace disque. Elle ne
crée rien dans la source ou la destination. Un import réussi copie les octets en
flux avec un tampon de 64 Kio, conserve les dates des fichiers, crée les
identifiants LiteCloud et remplit l'index dans une transaction. La base n'est
jamais copiée depuis Nextcloud. Tout échec normal annule l'opération et enlève
uniquement la destination neuve créée par l'outil. Un arrêt brutal laisse un
marqueur empêchant de servir un stockage partiel ; recommencer dans une autre
destination neuve après diagnostic.

Une fois l'import terminé, ne pas lancer `users import` ou `reindex` pour la
même reprise : comptes et index sont déjà présents. `users password alice`
permet de choisir un nouveau mot de passe et d'activer le compte à la place de
`users enable alice`. Créer ensuite une [sauvegarde LiteCloud](backups.md) et
exporter le manifeste d'identités.

## Limites et chiffrement

L'import reprend les fichiers locaux ordinaires, pas les identifiants de
fichiers Nextcloud, partages, favoris, stockages externes, dossiers d'équipe,
corbeille, versions, calendriers et contacts. Reconnecter les applications avec
de nouveaux jetons LiteCloud. Tester d'abord un client et des fichiers jetables
pour observer sa réaction aux nouvelles identités.

Les limites sont de 2000 objets par dossier, 100000 par compte, 32 niveaux et
1024 octets par chemin. Nom incompatible, lien, fichier spécial, erreur de
lecture ou date de fichier antérieure à 1970 arrête l'import. Aucun résultat
n'est tronqué. Prévoir assez d'espace libre pour la copie et SQLite.

La présence de `files_encryption` à la racine ou dans un compte sélectionné
arrête l'opération. Un export déchiffré depuis Nextcloud est nécessaire pour ses
données chiffrées : voir sa
[documentation](https://docs.nextcloud.com/server/stable/admin_manual/configuration_files/encryption_configuration.html).
L'absence de marqueurs ne prouve pas l'absence de chiffrement : clés déplacées
et chiffrement de bout en bout nécessitent un examen distinct. L'outil ne
déchiffre rien et ne valide pas le format des contenus.
